//! O índice derivado (SQLite + FTS5) sobre vaults, memória do Claude Code e CLAUDE.md. Porte de `scripts/xmem.py`,
//! com o MESMO esquema: o banco é lido pelos dois enquanto a troca não termina.

use crate::nota::{self, Frontmatter, Valor};
use crate::texto;
use crate::vault::{self, Manifesto};
use chrono::{Local, TimeZone};
use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Result};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, UNIX_EPOCH};

pub const ESQUEMA: &str = "6";
pub const VERSAO_ARESTAS: &str = "3";
const AUTO_K: usize = 10;
const AUTO_MIN: f64 = 0.16;
const AUTO_REL: f64 = 0.44;
const CONHECIMENTO: &[&str] = &["decisao", "feature", "rfc", "nota", "analise", "padrao", "aprendizado", "postmortem", "release", "memory", "visao-geral"];
const FM_CICLO: &[&str] = &["substitui", "substituida-por", "revisar-em", "valido-desde", "valido-ate"];
const ARESTAS: &[(&str, &str)] = &[("origem", "references"), ("substitui", "supersedes"), ("contradiz", "contradicts"),
    ("estende", "extends"), ("implementa", "implements"), ("referencia", "references"), ("relacionado", "related_to")];
const PAPEL_TIPO: &[(&str, &str)] = &[("devtrack", "devtrack"), ("decisoes", "decisao"), ("features", "feature"), ("rfcs", "rfc"),
    ("postmortems", "postmortem"), ("releases", "release"), ("commits", "commit"), ("prioridade", "prioridade"),
    ("estado", "estado"), ("analise", "analise")];
const INATIVO: &[&str] = &["obsolet", "substitu", "rejeitad", "arquivad", "descartad", "superseded", "deprecated", "cancelad", "encerrad"];

/// Onde as coisas ficam. `CEMV_*` tem prioridade; `SECONDBRAIN_*` é a reserva.
#[derive(Clone)]
pub struct Ambiente {
    pub home: PathBuf,
    pub banco: PathBuf,
}

pub fn env(nome: &str) -> Option<String> {
    ["CEMV_", "SECONDBRAIN_"].iter().find_map(|p| std::env::var(format!("{p}{nome}")).ok().filter(|v| !v.is_empty()))
}

impl Ambiente {
    pub fn do_sistema() -> Self {
        let home = PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()));
        let banco = env("XMEM_DB").map(PathBuf::from).unwrap_or_else(|| dado(&home, "xmem.db"));
        Ambiente { home, banco }
    }

    pub fn dado(&self, nome: &str) -> PathBuf {
        dado(&self.home, nome)
    }
}

/// Caminho de um dado local: o novo, a menos que só o antigo exista.
pub fn dado(home: &Path, nome: &str) -> PathBuf {
    if let Some(base) = env("DADOS") {
        return Path::new(&base).join(nome);
    }
    let novo = home.join(".local/share/cemv").join(nome);
    let antigo = home.join(".local/share/secondbrain").join(nome);
    if !novo.exists() && antigo.exists() { antigo } else { novo }
}

pub(crate) fn ignorar_extra(a: &Ambiente) -> HashSet<String> {
    std::fs::read_to_string(a.dado("prune.txt"))
        .map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect())
        .unwrap_or_default()
}

pub fn vaults(a: &Ambiente) -> Vec<PathBuf> {
    vault::achar_vaults(&a.home, 6, &ignorar_extra(a))
}

pub fn ler_manifesto(v: &Path) -> std::io::Result<Manifesto> {
    nota::ler_arquivo(&v.join("_secondbrain.md")).map(|t| vault::manifesto(&t))
}

/// Papéis declarados no manifesto, mais pastas reconhecidas nos vaults com perfil.
pub fn papeis(v: &Path) -> IndexMap<String, String> {
    static FM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---").unwrap());
    static SEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(papeis|extras):").unwrap());
    static PAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s+([a-z]+):\s*([^#\s][^#]*?)\s*(#.*)?$").unwrap());
    let mut out = IndexMap::new();
    let Ok(t) = nota::ler_arquivo(&v.join("_secondbrain.md")) else { return out };
    let Some(fm) = FM.captures(&t) else { return out };
    if fm[1].lines().any(|l| l.starts_with("perfil:")) && vault::manifesto(&t).perfil.is_some() {
        if let Ok(mapa) = crate::perfil::mapeados(v, &fm[1]) {
            return mapa;
        }
    }
    let mut sec = String::new();
    for ln in texto::linhas(&fm[1]) {
        if let Some(c) = SEC.captures(ln) {
            sec = c[1].into();
            continue;
        }
        if !ln.is_empty() && !ln.starts_with([' ', '\t']) {
            sec.clear();
        }
        if sec == "papeis" {
            if let Some(c) = PAR.captures(ln) {
                out.insert(c[1].into(), c[2].trim().into());
            }
        }
    }
    out
}

pub fn tipo_por_caminho(rel: &str, papeis: &IndexMap<String, String>) -> String {
    if rel == "quadro.md" {
        return "quadro".into();
    }
    match rel.split('/').next().unwrap_or("") {
        "padroes" => return "padrao".into(),
        "licoes" => return "aprendizado".into(),
        "projetos" => return "projeto".into(),
        _ => {}
    }
    let (mut melhor, mut tam) = (None, 0usize);
    for (papel, caminho) in papeis {
        let base = if caminho.ends_with('/') { caminho.clone() } else { caminho.rsplit_once('/').map(|x| format!("{}/", x.0)).unwrap_or_default() };
        if !base.is_empty() && rel.starts_with(&base) && (melhor.is_none() || base.len() > tam) {
            (melhor, tam) = (Some(papel.as_str()), base.len());
        }
    }
    if let Some((_, t)) = PAPEL_TIPO.iter().find(|(p, _)| Some(*p) == melhor) {
        return (*t).into();
    }
    let baixo = rel.rsplit('/').next().unwrap_or(rel).to_lowercase();
    if baixo.contains("visão geral") || baixo.contains("visao geral") {
        "visao-geral".into()
    } else if baixo.starts_with("checklist") {
        "checklist".into()
    } else {
        "nota".into()
    }
}

/// Link simbólico que resolve para fora de `base` (ou quebrado).
fn fora_de(p: &Path, base: &Path) -> bool {
    let real = std::fs::canonicalize(p);
    let eh_link = p.symlink_metadata().is_ok_and(|m| m.is_symlink());
    if !eh_link && real.as_ref().is_ok_and(|r| r == p) {
        return false;
    }
    match (real, std::fs::canonicalize(base)) {
        (Ok(r), Ok(b)) => !r.starts_with(b),
        _ => true,
    }
}

pub struct Fonte {
    pub path: String,
    pub project: String,
    pub vault: String,
    pub rel: String,
    pub kind: String,
    pub sens: String,
    pub policy: &'static str,
}

fn nome(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn pasta_mae(p: &Path) -> &Path {
    p.parent().unwrap_or(p)
}

/// Nome do projeto = pasta ao lado do vault; colisão vira `nome@pasta-avó`.
pub(crate) fn nome_do_projeto(v: &Path, usados: &mut HashMap<String, PathBuf>, colisoes: &mut Vec<(PathBuf, String)>) -> String {
    let base = nome(pasta_mae(v));
    if usados.entry(base.clone()).or_insert_with(|| v.into()) == v {
        return base;
    }
    let avo = nome(pasta_mae(pasta_mae(v)));
    let mut n = format!("{base}@{}", if avo.is_empty() { "raiz".into() } else { avo });
    let mut i = 2;
    while usados.entry(n.clone()).or_insert_with(|| v.into()) != v {
        n = format!("{base}@{i}");
        i += 1;
    }
    colisoes.push((v.into(), n.clone()));
    n
}

pub fn pasta_memoria(a: &Ambiente, projeto: &Path) -> PathBuf {
    let chave: String = projeto.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    a.home.join(".claude/projects").join(chave).join("memory")
}

fn andar(dir: &Path, out: &mut Vec<PathBuf>) {
    let (mut dirs, mut arqs) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() {
            if e.file_type().is_ok_and(|t| !t.is_symlink()) {
                dirs.push(e.path());
            }
        } else {
            arqs.push(e.path());
        }
    }
    out.extend(arqs);
    for d in dirs {
        let n = nome(&d);
        if !n.starts_with('.') && !["node_modules", "imports"].contains(&n.as_str()) {
            andar(&d, out);
        }
    }
}

pub fn coletar(a: &Ambiente) -> (Vec<Fonte>, Vec<(PathBuf, String)>) {
    let mut out = Vec::new();
    let (mut usados, mut colisoes) = (HashMap::new(), Vec::new());
    for v in vaults(a) {
        let Ok(ms) = ler_manifesto(&v) else { continue };
        let proj = if ms.global { "global".to_string() } else { nome_do_projeto(&v, &mut usados, &mut colisoes) };
        if ms.crossmem == "nenhum" {
            continue;
        }
        let pol = vault::politica(&ms.sens, &ms.crossmem);
        let papeis = papeis(&v);
        let fonte = |path: &Path, rel: String, kind: String| Fonte {
            path: path.to_string_lossy().into_owned(), project: proj.clone(), vault: v.to_string_lossy().into_owned(),
            rel, kind, sens: ms.sens.clone(), policy: pol,
        };
        let mut arquivos = Vec::new();
        andar(&v, &mut arquivos);
        for p in arquivos {
            let f = nome(&p);
            if !f.ends_with(".md") || ["INDEX.md", "_secondbrain.md", "README.md"].contains(&f.as_str()) {
                continue;
            }
            if p.is_symlink() || fora_de(&p, &v) || std::fs::metadata(&p).map_or(true, |m| m.len() > 600_000) {
                continue;
            }
            let rel = p.strip_prefix(&v).unwrap().to_string_lossy().into_owned();
            let kind = tipo_por_caminho(&rel, &papeis);
            out.push(fonte(&p, rel, kind));
        }
        let md = pasta_memoria(a, pasta_mae(&v));
        if md.is_dir() && !ms.global {
            let mut fs: Vec<PathBuf> = std::fs::read_dir(&md).into_iter().flatten().flatten().map(|e| e.path()).collect();
            fs.sort();
            for p in fs {
                let f = nome(&p);
                if f.ends_with(".md") && f != "MEMORY.md" && !p.is_symlink() && !fora_de(&p, &md) {
                    out.push(fonte(&p, format!("memory/{f}"), "memory".into()));
                }
            }
        }
        let cm = pasta_mae(&v).join("CLAUDE.md");
        if cm.is_file() && !ms.global && !cm.is_symlink() {
            out.push(fonte(&cm, "CLAUDE.md".into(), "claude-md".into()));
        }
    }
    (out, colisoes)
}

const TABELAS: &str = "
create table if not exists meta(k text primary key, v text);
create table if not exists notes(id integer primary key, project text, vault text, path text unique, rel text,
    kind text, title text, tipo text, data text, status text, tags text, sens text, policy text,
    mtime real, hash text, inactive integer default 0, size integer);
create table if not exists chunks(id integer primary key, note_id integer, ord integer, heading text, text text, tf text);
create virtual table if not exists chunks_fts using fts5(text, heading, ctx, tokenize='unicode61 remove_diacritics 2');
create virtual table if not exists chunks_fts_r using fts5(text, heading, ctx, tokenize='unicode61 remove_diacritics 2');
create table if not exists post(term text, chunk_id integer, w real);
create index if not exists post_term on post(term);
create table if not exists idf(term text primary key, v real);
create table if not exists edges(src integer, dst integer, type text, score real, origin text);
create index if not exists edges_src on edges(src); create index if not exists edges_dst on edges(dst);
create table if not exists todos(note_id integer, text text, norm text, checked integer, line integer);
create table if not exists vetores(chunk_id integer primary key, modelo text, dim integer, v blob);
-- vale para qualquer binário que abra o banco: id de trecho é reaproveitado e não pode herdar vetor alheio
create trigger if not exists vetores_saem after delete on chunks begin delete from vetores where chunk_id=old.id; end;
";

fn so_dono(p: &Path, modo: u32) {
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(modo));
}

fn com_sufixo(p: &Path, s: &str) -> PathBuf {
    let mut o = p.as_os_str().to_owned();
    o.push(s);
    o.into()
}

/// Só para leitura (hook de sessão): `None` se o banco não existe ou é de outro esquema.
pub fn conectar_leitura(a: &Ambiente) -> Option<Connection> {
    let c = Connection::open_with_flags(&a.banco, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    c.busy_timeout(Duration::from_millis(300)).ok()?;
    let v: String = c.query_row("select v from meta where k='schema'", [], |r| r.get(0)).ok()?;
    (v == ESQUEMA).then_some(c)
}

/// Versão das regras de isolamento dos derivados: ao mudar, eles são refeitos a partir das notas.
const ISOLAMENTO: &str = "1";

/// Abre o índice e tira dele o que foi apagado ou teve o acesso revogado desde a última vez.
pub fn conectar(a: &Ambiente) -> Result<Connection> {
    let c = abrir(a)?;
    purgar(a, &c)?;
    Ok(c)
}

fn abrir(a: &Ambiente) -> Result<Connection> {
    if let Some(pai) = a.banco.parent() {
        let _ = std::fs::create_dir_all(pai);
        so_dono(pai, 0o700); // o índice guarda o texto de todos os vaults
    }
    let c = Connection::open(&a.banco)?;
    c.query_row("pragma journal_mode=wal", [], |_| Ok(()))?;
    c.busy_timeout(Duration::from_secs(20))?;
    c.execute_batch(TABELAS)?;
    let v: Option<String> = c.query_row("select v from meta where k='schema'", [], |r| r.get(0)).optional()?;
    if v.is_some_and(|v| v != ESQUEMA) {
        drop(c);
        // o índice é derivado, mas o banco antigo fica de reserva em vez de ser apagado
        let _ = std::fs::rename(&a.banco, com_sufixo(&a.banco, ".bak"));
        for s in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(com_sufixo(&a.banco, s));
        }
        return abrir(a);
    }
    // apagado é apagado: o SQLite zera as páginas liberadas
    c.query_row("pragma secure_delete=on", [], |_| Ok(()))?;
    c.execute("insert or replace into meta values('schema',?)", [ESQUEMA])?;
    c.execute_batch("begin immediate")?;
    let mudou = sincronizar_politicas(&c)?;
    let regras: Option<String> = c.query_row("select v from meta where k='isolamento'", [], |r| r.get(0)).optional()?;
    if mudou || regras.as_deref() != Some(ISOLAMENTO) {
        refazer_vetores(&c)?;
        refazer_arestas(&c)?;
        c.execute("insert or replace into meta values('isolamento',?)", [ISOLAMENTO])?;
    }
    c.execute_batch("commit")?;
    for s in ["", ".bak", "-wal", "-shm"] {
        let p = com_sufixo(&a.banco, s);
        if p.exists() {
            so_dono(&p, 0o600);
        }
    }
    Ok(c)
}

/// Exclusão feita fora de uma indexação (arquivo ou manifesto que sumiu) sai de todos os derivados.
fn purgar(a: &Ambiente, c: &Connection) -> Result<()> {
    let sumidas: Vec<i64> = c.prepare("select id,path,vault from notes")?
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?)))?
        .filter_map(|r| match r {
            Ok((id, Some(p), Some(v))) if !Path::new(&p).is_file() || Path::new(&p).is_symlink() || !Path::new(&v).join("_secondbrain.md").is_file() => Some(Ok(id)),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_>>()?;
    if !sumidas.is_empty() {
        c.execute_batch("begin immediate")?;
        for id in &sumidas {
            soltar_nota(c, *id)?;
        }
        refazer_vetores(c)?;
        refazer_arestas(c)?;
        c.execute_batch("commit")?;
        c.query_row("pragma wal_checkpoint(truncate)", [], |_| Ok(()))?;
    }
    // o mapa em disco guarda títulos: refaz se já existia
    let mapa = a.dado("mapa");
    if !sumidas.is_empty() && mapa.join(".cemv-mapa").is_file() {
        let _ = crate::mapa::exportar(c, &mapa);
    }
    Ok(())
}

/// A política que vale agora, direto do manifesto. `None`: nada deste vault pode sair.
pub fn politica_viva(vault: &str) -> Option<&'static str> {
    let ms = ler_manifesto(Path::new(vault)).ok()?;
    (ms.crossmem != "nenhum").then(|| vault::politica(&ms.sens, &ms.crossmem))
}

fn soltar_nota(c: &Connection, id: i64) -> Result<()> {
    c.execute("delete from chunks_fts where rowid in (select id from chunks where note_id=?)", [id])?;
    c.execute("delete from chunks_fts_r where rowid in (select id from chunks where note_id=?)", [id])?;
    c.execute("delete from meta where k=?", [format!("fm:{id}")])?;
    c.execute("delete from post where chunk_id in (select id from chunks where note_id=?)", [id])?;
    c.execute("delete from chunks where note_id=?", [id])?;
    c.execute("delete from todos where note_id=?", [id])?;
    c.execute("delete from edges where src=?1 or dst=?1", [id])?;
    c.execute("delete from notes where id=?", [id])?;
    Ok(())
}

fn coluna<T: rusqlite::types::FromSql>(c: &Connection, sql: &str, p: impl rusqlite::Params) -> Result<Vec<T>> {
    c.prepare(sql)?.query_map(p, |r| r.get(0))?.collect()
}

/// A política vem do manifesto VIVO: vale na hora, sem reindexar.
fn sincronizar_politicas(c: &Connection) -> Result<bool> {
    let mut mudou = false;
    for v in coluna::<String>(c, "select distinct vault from notes", [])? {
        let Ok(ms) = ler_manifesto(Path::new(&v)) else {
            // manifesto ilegível falha fechada; ausente é tratado por `purgar`
            mudou |= c.execute("update notes set policy='titulos' where vault=?1 and policy='completo'", [&v])? > 0;
            continue;
        };
        if ms.crossmem == "nenhum" {
            for id in coluna::<i64>(c, "select id from notes where vault=?", [&v])? {
                soltar_nota(c, id)?;
                mudou = true;
            }
            continue;
        }
        let pol = vault::politica(&ms.sens, &ms.crossmem);
        mudou |= c.execute("update notes set sens=?1,policy=?2 where vault=?3 and (sens is not ?1 or policy is not ?2)", params![ms.sens, pol, v])? > 0;
    }
    Ok(mudou)
}

#[derive(Default)]
pub struct Relatorio {
    pub notas: i64,
    pub trechos: i64,
    pub projetos: i64,
    pub reindexadas: usize,
    pub removidas: usize,
    pub ignorados: usize,
    pub colisoes: Vec<(PathBuf, String)>,
}

fn mtime(m: &std::fs::Metadata) -> f64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0.0, |d| d.as_secs() as f64 + d.subsec_nanos() as f64 * 1e-9)
}

fn campo(fm: &Frontmatter, nomes: &[&str]) -> String {
    nomes.iter().filter_map(|n| fm.get(*n)).find(|v| !v.vazio()).map(Valor::plano).unwrap_or_default()
}

pub fn indexar(a: &Ambiente, completo: bool) -> Result<(Connection, Relatorio)> {
    static DATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}-\d{2}-\d{2})").unwrap());
    static CAIXA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[-*]\s*\[( |x|X|-)\]\s*(.+)$").unwrap());
    static NAO_PALAVRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W+").unwrap());
    let c = abrir(a)?;
    c.execute_batch("begin immediate")?; // pega a escrita já: dois index juntos não dão `database is locked`
    let ev: Option<String> = c.query_row("select v from meta where k='edges-version'", [], |r| r.get(0)).optional()?;
    let arestas_velhas = ev.as_deref() != Some(VERSAO_ARESTAS);
    if completo {
        for t in ["notes", "chunks", "chunks_fts", "chunks_fts_r", "vetores", "post", "idf", "edges", "todos"] {
            c.execute(&format!("delete from {t}"), [])?;
        }
    }
    let mut rel = Relatorio::default();
    let (fontes, colisoes) = coletar(a);
    rel.colisoes = colisoes;
    let mut conhecidas: IndexMap<String, (f64, i64, String, i64)> = IndexMap::new();
    {
        let mut st = c.prepare("select path,mtime,size,hash,id from notes")?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            conhecidas.insert(r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
        }
    }
    let mut vivos = HashSet::new();
    for s in &fontes {
        let p = Path::new(&s.path);
        let Ok(meta) = std::fs::metadata(p) else {
            rel.ignorados += 1;
            continue;
        };
        vivos.insert(s.path.clone());
        let (mt, tam) = (mtime(&meta), meta.len() as i64);
        let velha = conhecidas.get(&s.path);
        if velha.is_some_and(|v| (v.0 - mt).abs() < 1e-6 && v.1 == tam) {
            continue;
        }
        let Ok(txt) = nota::ler_arquivo(p) else {
            rel.ignorados += 1;
            vivos.remove(&s.path);
            continue;
        };
        let hash: String = Sha1::digest(txt.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        if velha.is_some_and(|v| v.2 == hash) {
            c.execute("update notes set mtime=?,size=? where path=?", params![mt, tam, s.path])?;
            continue;
        }
        let (fm, corpo) = nota::ler(&txt);
        // a linha da caixa é a do ARQUIVO, não a do corpo
        let mut desloc = txt[..txt.len() - corpo.len()].matches('\n').count() as i64;
        let arquivo = nome(p);
        let titulo = nota::primeiro_h1(corpo).filter(|t| !t.is_empty()).unwrap_or_else(|| {
            let n = campo(&fm, &["name"]);
            if n.is_empty() { arquivo.trim_end_matches(".md").to_string() } else { n }
        });
        let desc = campo(&fm, &["description", "resumo"]).trim().to_string();
        let mut corpo = corpo.to_string();
        if !desc.is_empty() {
            corpo = format!("{desc}\n\n{corpo}");
            desloc -= desc.matches('\n').count() as i64 + 2;
        }
        let mut tipo = campo(&fm, &["tipo"]);
        if tipo.is_empty() {
            if let Some(Valor::Mapa(m)) = fm.get("metadata") {
                tipo = m.get("type").filter(|v| !v.vazio()).map(Valor::plano).unwrap_or_default();
            }
        }
        if tipo.is_empty() {
            tipo = s.kind.clone();
        }
        let status = fm.get("status").map(Valor::plano).unwrap_or_default();
        let substituida = fm.get("substituida-por").map(Valor::plano).unwrap_or_default();
        let baixo = status.to_lowercase();
        let inativa = (INATIVO.iter().any(|x| baixo.starts_with(x)) || !substituida.trim().is_empty()) as i64;
        let mut data = campo(&fm, &["data", "atualizado"]);
        if data.is_empty() {
            data = DATA.captures(&arquivo).map(|c| c[1].to_string()).unwrap_or_else(|| {
                Local.timestamp_opt(mt as i64, 0).single().map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default()
            });
        }
        let tags = fm.get("tags").map(Valor::plano).unwrap_or_default();
        let id = match velha {
            Some(v) => {
                let id = v.3;
                c.execute("delete from chunks where note_id=?", [id])?;
                c.execute("delete from todos where note_id=?", [id])?;
                c.execute("delete from edges where src=? and origin!='auto'", [id])?;
                c.execute("update notes set project=?,vault=?,rel=?,kind=?,title=?,tipo=?,data=?,status=?,tags=?,sens=?,policy=?,mtime=?,hash=?,inactive=?,size=? where id=?",
                    params![s.project, s.vault, s.rel, s.kind, titulo, tipo, data, status, tags, s.sens, s.policy, mt, hash, inativa, tam, id])?;
                id
            }
            None => {
                c.execute("insert into notes(project,vault,path,rel,kind,title,tipo,data,status,tags,sens,policy,mtime,hash,inactive,size) values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                    params![s.project, s.vault, s.path, s.rel, s.kind, titulo, tipo, data, status, tags, s.sens, s.policy, mt, hash, inativa, tam])?;
                c.last_insert_rowid()
            }
        };
        for (i, (cab, t)) in texto::partir_corpo(&titulo, &corpo).iter().enumerate() {
            let tf = serde_json::to_string(&texto::tf(&format!("{cab}\n{t}"))).unwrap();
            c.execute("insert into chunks(note_id,ord,heading,text,tf) values(?,?,?,?,?)", params![id, i as i64, cab, t, tf])?;
        }
        if ["devtrack", "estado", "prioridade", "feature", "checklist", "analise"].contains(&s.kind.as_str()) {
            for (n, ln) in texto::linhas(&corpo).iter().enumerate() {
                if let Some(m) = CAIXA.captures(ln) {
                    let t = m[2].trim();
                    let norm = NAO_PALAVRA.replace_all(&texto::sem_acento(&t.to_lowercase()), " ").trim().chars().take(120).collect::<String>();
                    let corte: String = t.chars().take(300).collect();
                    c.execute("insert into todos values(?,?,?,?,?)", params![id, corte, norm, (&m[1] != " ") as i64, n as i64 + 1 + desloc])?;
                }
            }
        }
        let ciclo: IndexMap<&str, String> = fm.iter()
            .filter(|(k, _)| FM_CICLO.contains(&k.as_str()) || ARESTAS.iter().any(|(e, _)| e == k))
            .map(|(k, v)| (k.as_str(), v.plano())).collect();
        c.execute("insert or replace into meta values(?,?)", params![format!("fm:{id}"), serde_json::to_string(&ciclo).unwrap()])?;
        rel.reindexadas += 1;
    }
    let sumidas: Vec<i64> = conhecidas.iter().filter(|(p, _)| !vivos.contains(*p)).map(|(_, v)| v.3).collect();
    for id in &sumidas {
        soltar_nota(&c, *id)?;
    }
    rel.removidas = sumidas.len();
    let mudou = rel.reindexadas > 0 || !sumidas.is_empty() || completo;
    if mudou {
        refazer_vetores(&c)?;
    }
    if mudou || arestas_velhas {
        refazer_arestas(&c)?;
        c.execute("insert or replace into meta values('edges-version',?)", [VERSAO_ARESTAS])?;
    }
    c.execute_batch("commit")?;
    rel.notas = c.query_row("select count(*) from notes", [], |r| r.get(0))?;
    rel.trechos = c.query_row("select count(*) from chunks", [], |r| r.get(0))?;
    rel.projetos = c.query_row("select count(distinct project) from notes", [], |r| r.get(0))?;
    Ok((c, rel))
}

/// Os `n` maiores pesos (empate: ordem de inserção), normalizados.
fn topo(w: IndexMap<String, f64>, n: usize) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = w.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(n);
    let mut norma = v.iter().map(|x| x.1 * x.1).sum::<f64>().sqrt();
    if norma == 0.0 {
        norma = 1.0;
    }
    v.iter_mut().for_each(|x| x.1 /= norma);
    v
}

/// Refaz o texto buscável e os pesos. As estatísticas vêm só do conteúdo aberto, para que o restrito não
/// desloque a ordem do que outro projeto vê. Termo exclusivo do restrito leva o peso de termo raro.
fn refazer_vetores(c: &Connection) -> Result<()> {
    const ABERTO: &str = "coalesce(n.policy,'completo') in ('','completo')";
    for (tabela, onde) in [("chunks_fts", ABERTO.to_string()), ("chunks_fts_r", format!("not ({ABERTO})"))] {
        c.execute(&format!("delete from {tabela}"), [])?;
        c.execute(&format!("insert into {tabela}(rowid,text,heading,ctx) select ch.id, ch.text, ch.heading, \
            case when n.project is null then '' else trim(coalesce(n.title,'')||' '||n.project||' '||coalesce(n.tipo,'')) end \
            from chunks ch join notes n on n.id=ch.note_id where {onde}"), [])?;
    }
    let linhas: Vec<(i64, String, bool)> = c.prepare(&format!("select ch.id, ch.tf, {ABERTO} from chunks ch join notes n on n.id=ch.note_id order by ch.id"))?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_>>()?;
    let n = linhas.iter().filter(|x| x.2).count() as f64;
    let mut df: IndexMap<String, u32> = IndexMap::new();
    let tfs: Vec<(i64, IndexMap<String, u32>)> = linhas.into_iter().map(|(id, j, aberto)| {
        let d: IndexMap<String, u32> = serde_json::from_str(&j).unwrap_or_default();
        for t in d.keys() {
            *df.entry(t.clone()).or_insert(0) += aberto as u32;
        }
        (id, d)
    }).collect();
    let idf: IndexMap<&str, f64> = df.iter().map(|(t, v)| (t.as_str(), ((n + 1.0) / (*v as f64 + 1.0)).ln() + 1.0)).collect();
    c.execute("delete from idf", [])?;
    let mut ins = c.prepare("insert into idf values(?,?)")?;
    for (t, v) in &idf {
        ins.execute(params![t, v])?;
    }
    c.execute("delete from post", [])?;
    let mut ins = c.prepare("insert into post values(?,?,?)")?;
    for (id, d) in tfs {
        let w = d.iter().map(|(t, q)| (t.clone(), (1.0 + (*q as f64).ln()) * idf[t.as_str()])).collect();
        for (t, v) in topo(w, 80) {
            ins.execute(params![t, id, v])?;
        }
    }
    Ok(())
}

/// Centróide por nota.
pub fn vetores_das_notas(c: &Connection) -> Result<IndexMap<i64, IndexMap<String, f64>>> {
    let mut acc: IndexMap<i64, IndexMap<String, f64>> = IndexMap::new();
    let mut st = c.prepare("select p.term, p.w, ch.note_id from post p join chunks ch on ch.id=p.chunk_id")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        *acc.entry(r.get(2)?).or_default().entry(r.get(0)?).or_insert(0.0) += r.get::<_, f64>(1)?;
    }
    Ok(acc.into_iter().map(|(id, d)| (id, topo(d, 120).into_iter().collect())).collect())
}

type IndiceVault = (HashMap<String, i64>, HashMap<String, Vec<(i64, String)>>);

fn sem_md(s: &str) -> &str {
    s.strip_suffix(".md").unwrap_or(s)
}

fn resolver_link(alvo: &str, (rels, bases): &IndiceVault) -> Option<i64> {
    let t = alvo.split('|').next()?.split('#').next()?.trim().to_lowercase().replace('\\', "");
    if t.is_empty() {
        return None;
    }
    if let Some(id) = rels.get(&t).or_else(|| rels.get(&format!("{t}.md"))) {
        return Some(*id);
    }
    let base = sem_md(t.rsplit('/').next().unwrap_or(&t));
    let achados = bases.get(base)?;
    achados.iter()
        .find(|h| !t.contains('/') || h.1.ends_with(&format!("/{t}.md")) || h.1 == format!("{t}.md"))
        .map(|h| h.0)
}

struct Nota {
    id: i64,
    vault: String,
    rel: String,
    path: String,
    project: String,
    kind: String,
    status: String,
    aberta: bool,
}

fn refazer_arestas(c: &Connection) -> Result<()> {
    static WIKI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!?\[\[([^\]\n]+?)\]\]").unwrap());
    static CERCA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)\]\]").unwrap());
    static LINKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]*\]\]").unwrap());
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[,;]\s*").unwrap());
    static SUBST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)substitu[ií]da por\s+(\d{3,4})").unwrap());
    c.execute("delete from edges", [])?;
    let notas: Vec<Nota> = c.prepare("select id,vault,rel,path,project,kind,status,coalesce(policy,'') in ('','completo') from notes")?
        .query_map([], |r| Ok(Nota { id: r.get(0)?, vault: r.get(1)?, rel: r.get(2)?, path: r.get(3)?, project: r.get(4)?, kind: r.get(5)?, status: r.get::<_, Option<String>>(6)?.unwrap_or_default(), aberta: r.get(7)? }))?
        .collect::<Result<_>>()?;
    let mut por_vault: HashMap<&str, IndiceVault> = HashMap::new();
    let mut por_ref: HashMap<(String, String), i64> = HashMap::new();
    for n in &notas {
        let (rels, bases) = por_vault.entry(&n.vault).or_default();
        let baixo = n.rel.to_lowercase();
        rels.insert(baixo.clone(), n.id);
        rels.insert(sem_md(&baixo).to_string(), n.id);
        let base = sem_md(baixo.rsplit('/').next().unwrap_or(&baixo)).to_string();
        bases.entry(base).or_default().push((n.id, baixo));
        por_ref.insert((n.project.to_lowercase(), sem_md(&n.rel).to_lowercase()), n.id);
    }
    let mut ins = c.prepare("insert into edges values(?,?,?,?,?)")?;
    let mut add = |s: i64, d: i64, tipo: &str, origem: &str, nota: f64| ins.execute(params![s, d, tipo, nota, origem]).map(|_| ());
    for n in &notas {
        let Ok(txt) = nota::ler_arquivo(Path::new(&n.path)) else { continue };
        let (fm, corpo) = nota::ler(&txt);
        let vi = &por_vault[n.vault.as_str()];
        let mut vistos = HashSet::new();
        for m in WIKI.captures_iter(&CERCA.replace_all(corpo, "")) {
            if let Some(d) = resolver_link(&m[1], vi).filter(|d| *d != n.id) {
                if vistos.insert(d) {
                    add(n.id, d, "links_to", "link", 1.0)?;
                }
            }
        }
        let decisoes = |num: u64| notas.iter().filter(move |o| o.vault == n.vault && o.kind == "decisao" && nota::numero_da_nota(&o.rel) == Some(num) && o.id != n.id);
        for (chave, tipo) in ARESTAS {
            let Some(val) = fm.get(*chave).filter(|v| !v.vazio()) else { continue };
            let val = val.plano();
            for m in LINK.captures_iter(&val) {
                if let Some(d) = resolver_link(&m[1], vi).filter(|d| *d != n.id) {
                    add(n.id, d, tipo, "manual", 1.0)?;
                }
            }
            for item in SEP.split(&LINKS.replace_all(&val, "")) {
                let item = item.trim().trim_matches(['"', '\'']);
                let Some((proj, rel)) = item.split_once(':') else { continue };
                let chave = (proj.trim().to_lowercase(), sem_md(rel.trim()).to_lowercase());
                if let Some(d) = por_ref.get(&chave).filter(|d| **d != n.id) {
                    add(n.id, *d, tipo, "manual", 1.0)?;
                }
            }
            if *chave == "substitui" {
                for num in nota::numeros_citados(&val) {
                    for o in decisoes(num) {
                        add(n.id, o.id, "supersedes", "manual", 1.0)?;
                    }
                }
            }
        }
        let sp = fm.get("substituida-por").filter(|v| !v.vazio()).map(Valor::plano).unwrap_or_default();
        if !sp.is_empty() {
            for m in LINK.captures_iter(&sp) {
                if let Some(d) = resolver_link(&m[1], vi).filter(|d| *d != n.id) {
                    add(d, n.id, "supersedes", "manual", 1.0)?;
                }
            }
            for num in nota::numeros_citados(&sp) {
                for o in decisoes(num) {
                    add(o.id, n.id, "supersedes", "manual", 1.0)?;
                }
            }
        }
        if let Some(m) = SUBST.captures(&n.status) {
            for o in notas.iter().filter(|o| o.vault == n.vault && o.kind == "decisao" && o.rel.rsplit('/').next().unwrap_or("").starts_with(&m[1])) {
                add(o.id, n.id, "supersedes", "manual", 1.0)?;
            }
        }
    }
    // relacionados automáticos: kNN adaptativo, só entre notas de conhecimento, sem repetir aresta declarada
    let nv = vetores_das_notas(c)?;
    let tipos: HashMap<i64, &str> = notas.iter().map(|n| (n.id, n.kind.as_str())).collect();
    let declaradas: HashSet<(i64, i64)> = c.prepare("select src,dst from edges")?
        .query_map([], |r| { let (a, b): (i64, i64) = (r.get(0)?, r.get(1)?); Ok((a.min(b), a.max(b))) })?
        .collect::<Result<_>>()?;
    let ids: IndexSet<i64> = nv.keys().filter(|i| tipos.get(i).is_some_and(|k| CONHECIMENTO.contains(k))).copied().collect();
    let total = ids.len().max(1) as f64;
    let alcance: HashMap<i64, (&str, bool)> = notas.iter().map(|n| (n.id, (n.project.as_str(), n.aberta))).collect();
    let pode = |a: i64, b: i64| alcance[&a].0 == alcance[&b].0 || (alcance[&a].1 && alcance[&b].1);
    let mut post: HashMap<&str, Vec<(i64, f64)>> = HashMap::new();
    for id in &ids {
        for (t, w) in &nv[id] {
            post.entry(t).or_default().push((*id, *w));
        }
    }
    let mut melhor: IndexMap<(i64, i64), f64> = IndexMap::new();
    for id in &ids {
        let mut acc: IndexMap<i64, f64> = IndexMap::new();
        for (t, w) in &nv[id] {
            let lista = &post[t.as_str()];
            if lista.len() as f64 > 0.35 * total {
                continue;
            }
            for (o, ow) in lista {
                if o != id && pode(*id, *o) {
                    *acc.entry(*o).or_insert(0.0) += w * ow;
                }
            }
        }
        let mut ord: Vec<(i64, f64)> = acc.into_iter().collect();
        ord.sort_by(|a, b| b.1.total_cmp(&a.1));
        ord.truncate(AUTO_K);
        let Some(primeiro) = ord.first() else { continue };
        let corte = AUTO_MIN.max(AUTO_REL * primeiro.1);
        for (o, s) in ord {
            let par = (*id.min(&o), *id.max(&o));
            if s >= corte && !declaradas.contains(&par) && s > melhor.get(&par).copied().unwrap_or(0.0) {
                melhor.insert(par, s);
            }
        }
    }
    for ((a, b), s) in melhor {
        add(a, b, "related_to", "auto", format!("{s:.4}").parse().unwrap_or(s))?;
    }
    c.execute("update notes set inactive=1 where id in (select dst from edges where type='supersedes')", [])?;
    Ok(())
}

/// Índice efêmero para uma coleção já filtrada por autorização. Nenhum trecho
/// desta coleção entra em xmem.db ou nos cálculos de relações entre notas.
pub(crate) fn indice_de_solucoes(itens: &[serde_json::Value]) -> Result<Connection> {
    let c = Connection::open_in_memory()?;
    c.execute_batch(TABELAS)?;
    for item in itens {
        let titulo = item["titulo"].as_str().unwrap_or_default();
        let texto = ["resumo", "sintoma", "causa", "correcao", "stack", "restricoes", "descartada", "motivo"]
            .iter().filter_map(|k| item[*k].as_str()).collect::<Vec<_>>().join("\n");
        c.execute("insert into notes(title,tipo,kind) values(?,'solucao','solucao')", [titulo])?;
        let id = c.last_insert_rowid();
        let tf = serde_json::to_string(&texto::tf(&format!("{titulo}\n{texto}"))).unwrap();
        c.execute("insert into chunks(note_id,ord,heading,text,tf) values(?,0,?,?,?)", params![id, titulo, texto, tf])?;
    }
    refazer_vetores(&c)?;
    Ok(c)
}
