//! Integridade de um vault, só leitura. Porte de `scripts/check_vault.py`. Diferente do Python, as listas saem em ordem de nome.

use crate::indice::{self, Ambiente};
use crate::nota::{self, Frontmatter, Valor};
use crate::painel::estado_rascunho;
use crate::semana::parse_data;
use crate::texto::linhas;
use crate::vault::segredos;
use chrono::Local;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const SKIP: &[&str] = &[".obsidian", ".git", ".trash", "node_modules", "imports"];
const INATIVO: &[&str] = &["obsolet", "substitu", "rejeitad", "arquivad", "descartad", "superseded", "deprecated", "cancelad", "encerrad"];
const CONHECIMENTO: &[&str] = &["decisoes", "features", "rfcs"];
const ESTADO_MAX_LINHAS: usize = 40;
const MEMORIA_MAX_LINHAS: usize = 200;
const MEMORIA_MAX_BYTES: usize = 25_000;
const RASCUNHO_MAX_DIAS: i64 = 7;
const STATUS_DECISAO: &[&str] = &["proposta", "aceita", "rejeitada", "obsoleta", "substituida", "substituída"];
const TIPOS_COM_DATA: &[&str] = &["decisao", "feature", "rfc", "postmortem", "devtrack"];

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!?\[\[([^\]\n]+?)\]\]").unwrap());
static CERCA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```|`[^`\n]+`").unwrap());
static FM_CRU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---").unwrap());

/// (pastas que não são link, arquivos), em ordem de nome.
fn listar(d: &Path) -> (Vec<String>, Vec<String>) {
    let (mut dirs, mut arqs) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !e.path().is_dir() {
            arqs.push(n);
        } else if e.file_type().is_ok_and(|t| t.is_dir()) {
            dirs.push(n);
        }
    }
    dirs.sort();
    arqs.sort();
    (dirs, arqs)
}

/// Todos os arquivos do vault, como caminho relativo.
fn arquivos(vault: &Path) -> Vec<String> {
    fn desce(vault: &Path, rel: &str, out: &mut Vec<String>) {
        let junta = |n: &str| if rel.is_empty() { n.to_string() } else { format!("{rel}/{n}") };
        let (dirs, arqs) = listar(&vault.join(rel));
        out.extend(arqs.iter().map(|f| junta(f)));
        for x in dirs.iter().filter(|x| !x.starts_with('.') && !SKIP.contains(&x.as_str())) {
            desce(vault, &junta(x), out);
        }
    }
    let mut out = Vec::new();
    desce(vault, "", &mut out);
    out
}

/// Conjuntos para resolver wikilinks no estilo do Obsidian.
struct Indice {
    rels: BTreeSet<String>,
    base: HashMap<String, BTreeSet<String>>,
    notas: Vec<String>,
}

impl Indice {
    fn novo(vault: &Path) -> Self {
        let mut i = Indice { rels: BTreeSet::new(), base: HashMap::new(), notas: Vec::new() };
        for rel in arquivos(vault) {
            let f = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            let baixo = rel.to_lowercase();
            for chave in [f.strip_suffix(".md").unwrap_or(&f).to_lowercase(), f.to_lowercase()] {
                i.base.entry(chave).or_default().insert(baixo.clone());
            }
            i.rels.insert(baixo);
            if f.ends_with(".md") {
                i.notas.push(rel);
            }
        }
        i
    }

    fn alvo_limpo(alvo: &str) -> String {
        alvo.split('|').next().unwrap_or("").split('#').next().unwrap_or("").trim().replace('\\', "").to_lowercase()
    }

    fn resolve(&self, alvo: &str) -> bool {
        let t = Self::alvo_limpo(alvo);
        if t.is_empty() || self.rels.contains(&t) || self.rels.contains(&format!("{t}.md")) {
            return true;
        }
        let nome = t.rsplit('/').next().unwrap_or("");
        let mut achados: Vec<&String> = self.base.get(nome.strip_suffix(".md").unwrap_or(nome)).into_iter().flatten().collect();
        achados.extend(self.base.get(nome).into_iter().flatten());
        if t.contains('/') {
            let sufixo = if t.ends_with(".md") { t.clone() } else { format!("{t}.md") };
            return achados.iter().any(|h| h.ends_with(&format!("/{sufixo}")) || **h == sufixo);
        }
        !achados.is_empty()
    }

    /// A nota a que o link se refere, ou `None` se não existe ou é ambíguo.
    fn alvo(&self, alvo: &str) -> Option<String> {
        let t = Self::alvo_limpo(alvo);
        if t.is_empty() {
            return None;
        }
        if let Some(c) = [t.clone(), format!("{t}.md")].into_iter().find(|c| self.rels.contains(c)) {
            return Some(c);
        }
        let sem = t.strip_suffix(".md").unwrap_or(&t);
        let achados = self.base.get(sem.rsplit('/').next().unwrap_or(""))?;
        (achados.len() == 1).then(|| achados.iter().next().cloned()).flatten()
    }

    fn links(&self, texto: &str) -> Vec<String> {
        let limpo = CERCA.replace_all(texto, "");
        LINK.captures_iter(&limpo).map(|m| m[1].to_string()).collect()
    }
}

fn campo(fm: &Frontmatter, k: &str) -> String {
    fm.get(k).map(Valor::plano).unwrap_or_default()
}

fn tem_resumo(fm: &Frontmatter) -> bool {
    let r = fm.get("resumo").filter(|v| !v.vazio()).or_else(|| fm.get("description").filter(|v| !v.vazio()));
    r.is_some_and(|v| !v.plano().trim().is_empty())
}

/// Forma neutra para comparar o que dois leitores entenderam.
fn comparavel(v: Option<&Valor>) -> Valor {
    match v {
        None => Valor::Texto(String::new()),
        Some(Valor::Lista(l)) => Valor::Lista(l.iter().map(|x| comparavel(Some(x))).collect()),
        Some(Valor::Mapa(m)) => Valor::Mapa(m.iter().map(|(k, x)| (k.clone(), comparavel(Some(x)))).collect()),
        Some(Valor::Logico(b)) => Valor::Texto(b.to_string()),
        Some(Valor::Texto(t)) if !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit()) => {
            let n = t.trim_start_matches('0');
            Valor::Texto(if n.is_empty() { "0" } else { n }.into())
        }
        Some(t) => t.clone(),
    }
}

/// Chaves que o leitor YAML e o leitor simples entendem de forma diferente.
fn divergencias(texto: &str) -> Vec<String> {
    let Some(m) = FM_CRU.captures(texto) else { return Vec::new() };
    let (a, b) = (nota::ler(texto).0, nota::frontmatter_simples(&m[1]));
    let chaves: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
    chaves.into_iter().filter(|k| comparavel(a.get(*k)) != comparavel(b.get(*k))).cloned().collect()
}

#[derive(Default)]
struct Ciclo {
    cita: Vec<Value>,
    vencida: Vec<(String, String, String)>,
    sem_resumo: Vec<String>,
    divergente: Vec<(String, Vec<String>)>,
}

fn ciclo_de_vida(vault: &Path, ind: &Indice) -> Ciclo {
    let hoje = Local::now().date_naive();
    let mut out = Ciclo::default();
    let papeis = indice::papeis(vault);
    let dirs: Vec<String> = CONHECIMENTO.iter().filter_map(|r| papeis.get(*r)).filter(|p| p.ends_with('/'))
        .map(|p| format!("{}/", p.trim_end_matches('/'))).collect();
    let mut notas: BTreeMap<String, (String, Frontmatter, String)> = BTreeMap::new();
    for rel in &ind.notas {
        let Ok(texto) = nota::ler_arquivo(&vault.join(rel)) else { continue };
        let (fm, corpo) = nota::ler(&texto);
        notas.insert(rel.to_lowercase(), (rel.clone(), fm, corpo.to_string()));
        let dv = divergencias(&texto);
        if !dv.is_empty() {
            out.divergente.push((rel.clone(), dv));
        }
    }
    let substituida = |fm: &Frontmatter| {
        let st = campo(fm, "status").trim().to_lowercase();
        ["substitu", "obsolet", "superseded"].iter().any(|x| st.starts_with(x)) || !campo(fm, "substituida-por").trim().is_empty()
    };
    let nome = |r: &str| r.rsplit('/').next().unwrap_or(r).strip_suffix(".md").unwrap_or("").to_lowercase();
    for (baixo, (rel, fm, corpo)) in &notas {
        let st = campo(fm, "status").trim().to_lowercase();
        let inativa = INATIVO.iter().any(|x| st.starts_with(x)) || !campo(fm, "substituida-por").trim().is_empty();
        if inativa || !dirs.iter().any(|d| rel.starts_with(d.as_str())) {
            continue;
        }
        for chave in ["valido-ate", "revisar-em"] {
            if let Some(d) = parse_data(&campo(fm, chave)).filter(|d| *d < hoje) {
                out.vencida.push((rel.clone(), chave.into(), d.to_string()));
            }
        }
        if !tem_resumo(fm) {
            out.sem_resumo.push(rel.clone());
        }
        let minha = nota::numero_da_nota(rel);
        let subst = campo(fm, "substitui");
        for link in ind.links(corpo) {
            let Some(alvo) = ind.alvo(&link).filter(|a| a != baixo) else { continue };
            let Some((t_rel, t_fm, _)) = notas.get(&alvo) else { continue };
            if !substituida(t_fm) {
                continue;
            }
            let por = format!("{} {}", campo(t_fm, "substituida-por"), campo(t_fm, "status"));
            // citar é o ponto quando uma declara que substituiu a outra
            if nota::numero_da_nota(t_rel).is_some_and(|n| nota::numeros_citados(&subst).contains(&n)) || subst.to_lowercase().contains(&nome(t_rel)) {
                continue;
            }
            if minha.is_some_and(|n| nota::numeros_citados(&por).contains(&n)) || por.to_lowercase().contains(&nome(rel)) {
                continue;
            }
            out.cita.push(json!([rel, t_rel]));
        }
    }
    out
}

pub(crate) fn inativa(status: &str, substituida_por: &str) -> bool {
    let st = status.trim().to_lowercase();
    INATIVO.iter().any(|x| st.starts_with(x)) || !substituida_por.trim().is_empty()
}

/// Sinais de ciclo de vida para `obsoletos`: os mesmos do `check`, mais os links quebrados das notas de conhecimento.
pub(crate) fn sinais_de_revisao(vault: &Path) -> Vec<Value> {
    let ind = Indice::novo(vault);
    let ciclo = ciclo_de_vida(vault, &ind);
    let mut out: Vec<Value> = ciclo.vencida.iter()
        .map(|(rel, chave, dia)| json!({"nota": rel, "motivo": if chave == "valido-ate" { "validade-vencida" } else { "revisao-vencida" }, "detalhe": format!("{chave} {dia}")}))
        .collect();
    out.extend(ciclo.cita.iter().map(|x| json!({"nota": x[0], "motivo": "cita-superada", "detalhe": x[1]})));
    for rel in &ind.notas {
        let Ok(t) = nota::ler_arquivo(&vault.join(rel)) else { continue };
        let (fm, corpo) = nota::ler(&t);
        if !["decisao", "feature", "rfc", "padrao", "nota"].contains(&campo(&fm, "tipo").as_str()) || inativa(&campo(&fm, "status"), &campo(&fm, "substituida-por")) {
            continue;
        }
        out.extend(ind.links(corpo).into_iter().filter(|l| !ind.resolve(l)).map(|l| json!({"nota": rel, "motivo": "link-quebrado", "detalhe": l})));
    }
    out
}

/// (erros, avisos) de UMA nota recém-gravada.
pub fn validar_nota(caminho: &Path) -> (Vec<String>, Vec<String>) {
    let (mut erros, mut avisos) = (Vec::new(), Vec::new());
    let texto = match nota::ler_arquivo(caminho) {
        Ok(t) => t,
        Err(e) => return (vec![format!("não consegui ler: {e}")], avisos),
    };
    if !FM_CRU.is_match(&texto) {
        return (vec!["sem frontmatter (ou sem o `---` que o fecha)".into()], avisos);
    }
    let (fm, corpo) = nota::ler(&texto);
    let tipo = campo(&fm, "tipo").trim().to_string();
    if tipo.is_empty() {
        erros.push("falta `tipo:` no frontmatter".into());
    }
    if TIPOS_COM_DATA.contains(&tipo.as_str()) {
        if parse_data(&campo(&fm, "data")).is_none() {
            erros.push(format!("`data:` ausente ou inválida ({}); use AAAA-MM-DD", repr(&campo(&fm, "data"))));
        }
        if !tem_resumo(&fm) {
            avisos.push("sem `resumo:` (uma frase: é o que a busca e o hook leem primeiro)".into());
        }
    }
    let abs = std::path::absolute(caminho).unwrap_or_else(|_| caminho.into());
    let pasta = abs.parent().unwrap_or(&abs);
    let meu = abs.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (dirs, arqs) = listar(pasta);
    let mut irmaos: Vec<String> = dirs.into_iter().chain(arqs).filter(|f| f.ends_with(".md") && *f != meu).collect();
    irmaos.sort();
    if let Some(num) = nota::numero_da_nota(&meu) {
        if let Some(rep) = irmaos.iter().find(|f| nota::numero_da_nota(f) == Some(num)) {
            erros.push(format!("número {num:03} repetido na pasta: {rep}"));
        }
        for chave in ["substitui", "substituida-por"] {
            for n in nota::numeros_citados(&campo(&fm, chave)) {
                if n != num && !irmaos.iter().any(|f| nota::numero_da_nota(f) == Some(n)) {
                    erros.push(format!("`{chave}:` aponta para {n:03}, que não existe nesta pasta"));
                }
            }
        }
    }
    if tipo == "decisao" {
        static POR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^substitu[ií]da por\s+\d+").unwrap());
        let st = campo(&fm, "status").trim().to_lowercase();
        if !STATUS_DECISAO.contains(&st.as_str()) && !POR.is_match(&st) {
            erros.push(format!("`status: {}` fora da lista ({})", campo(&fm, "status"), STATUS_DECISAO[..5].join(" | ")));
        }
        if st.starts_with("substitu") && campo(&fm, "substituida-por").trim().is_empty() && !st.contains("por") {
            avisos.push("status `substituida` sem `substituida-por:` (diga por qual decisão)".into());
        }
    }
    if tipo == "feature" {
        if !texto.contains("| Verificação |") && !texto.contains("| Verificacao |") {
            avisos.push("tabela de critérios sem a coluna Verificação".into());
        }
        let k = texto.matches("[NEEDS CLARIFICATION").count();
        if k > 0 {
            avisos.push(format!("{k} [NEEDS CLARIFICATION] em aberto: a spec não está pronta para implementar"));
        }
    }
    if let Some(vault) = abs.ancestors().skip(1).take(8).find(|d| d.join("_secondbrain.md").is_file()) {
        let ind = Indice::novo(vault);
        avisos.extend(ind.links(corpo).into_iter().filter(|l| !ind.resolve(l)).map(|l| format!("link que não resolve: [[{l}]]")));
    }
    erros.extend(segredos(&texto, true).into_iter().map(|s| format!("possível segredo na nota ({s}): tire antes de seguir")));
    (erros, avisos)
}

fn extras(manifesto: &str) -> Vec<String> {
    static SEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(papeis|extras):").unwrap());
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"path:\s*([^,}]+),\s*descricao:\s*"([^"]*)""#).unwrap());
    let Some(fm) = FM_CRU.captures(manifesto) else { return Vec::new() };
    let (mut sec, mut out) = (String::new(), Vec::new());
    for ln in linhas(&fm[1]) {
        if let Some(c) = SEC.captures(ln) {
            sec = c[1].into();
            continue;
        }
        if !ln.is_empty() && !ln.starts_with([' ', '\t']) {
            sec.clear();
        }
        if sec == "extras" {
            if let Some(m) = ITEM.captures(ln) {
                out.push(m[1].trim().to_string());
            }
        }
    }
    out
}

fn claude_mds(projeto: &Path) -> Vec<PathBuf> {
    fn desce(d: &Path, nivel: usize, out: &mut Vec<PathBuf>) {
        let (dirs, arqs) = listar(d);
        if arqs.iter().any(|f| f == "CLAUDE.md") {
            out.push(d.join("CLAUDE.md"));
        }
        if nivel > 2 {
            return;
        }
        for x in dirs.iter().filter(|x| !SKIP.contains(&x.as_str()) && !["build", "dist", ".dart_tool", "Pods"].contains(&x.as_str())
            && !x.starts_with('.') && !x.ends_with("SecondBrain")) {
            desce(&d.join(x), nivel + 1, out);
        }
    }
    let mut out = Vec::new();
    desce(projeto, 0, &mut out);
    out
}

/// Caminhos da pasta pessoal citados nos CLAUDE.md e que não existem.
fn caminhos_ausentes(a: &Ambiente, projeto: &Path, claudes: &[PathBuf]) -> Vec<Value> {
    let home = a.home.to_string_lossy().into_owned();
    let re = Regex::new(&format!(r#"(?:^|[`\s])((?:{}|~)/[^\s`'")\]]+)"#, regex::escape(&home))).unwrap();
    let mut out = Vec::new();
    for cf in claudes {
        let Ok(texto) = nota::ler_arquivo(cf) else { continue };
        let achados: BTreeSet<String> = re.captures_iter(&texto).map(|m| m[1].to_string()).collect();
        for cru in achados {
            let p = cru.trim_end_matches(['.', ',', ';', ':', ')']);
            if p.contains(['*', '{', '}', '<', '>', '$', '|', '…']) || p.contains("...") {
                continue;
            }
            let p = p.replacen(&home, "~", 1);
            let inteiro = p.strip_prefix("~/").map_or_else(|| PathBuf::from(&p), |r| a.home.join(r));
            if !inteiro.exists() {
                let rel = projeto.parent().and_then(|b| cf.strip_prefix(b).ok()).unwrap_or(cf);
                out.push(json!([rel, cru]));
            }
        }
    }
    out
}

fn memoria(a: &Ambiente, projeto: &Path) -> Value {
    let md = indice::pasta_memoria(a, projeto);
    if !md.is_dir() {
        return json!({"sem_memoria": true});
    }
    let Ok(texto) = nota::ler_arquivo(&md.join("MEMORY.md")) else {
        return json!({"links_quebrados": [], "orfas": [], "linhas": 0, "bytes": 0, "sem_indice": true});
    };
    static LIG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\]\(([^)]+\.md)\)").unwrap());
    let (n, bytes) = (texto.matches('\n').count() + 1, texto.len());
    let ligados: BTreeSet<String> = LIG.captures_iter(&texto).map(|m| m[1].to_string()).collect();
    let quebrados: Vec<&String> = ligados.iter().filter(|f| !md.join(f).is_file()).collect();
    let orfas: BTreeSet<String> = std::fs::read_dir(&md).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".md") && f != "MEMORY.md" && !ligados.contains(f)).collect();
    json!({"links_quebrados": quebrados, "orfas": orfas, "linhas": n, "bytes": bytes, "grande": n > MEMORIA_MAX_LINHAS || bytes > MEMORIA_MAX_BYTES})
}

pub fn checar(a: &Ambiente, vault: &Path) -> Result<Value, String> {
    let vault: PathBuf = std::path::absolute(vault).map_err(|e| e.to_string())?.components().collect();
    let projeto = vault.parent().unwrap_or(&vault).to_path_buf();
    let mf = nota::ler_arquivo(&vault.join("_secondbrain.md")).ok();
    let mut res = Map::new();
    let (mut papeis_aus, mut extras_aus, mut invalido) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(t) = &mf {
        let manifesto = crate::vault::manifesto(t);
        res.insert("perfil".into(), json!(manifesto.perfil.as_deref().unwrap_or("legado")));
        invalido = manifesto.invalidos;
        if !FM_CRU.is_match(t) {
            return Err("manifesto sem frontmatter".into());
        }
        for (papel, p) in indice::papeis(&vault) {
            if !vault.join(&p).exists() {
                papeis_aus.push(format!("{papel}: {p}"));
            }
        }
        extras_aus = extras(t).into_iter().filter(|p| !vault.join(p).exists()).collect();
    }
    res.insert("vault".into(), json!(vault.file_name().unwrap_or_default().to_string_lossy()));
    res.insert("projeto".into(), json!(projeto));
    res.insert("manifesto".into(), json!(mf.is_some()));
    res.insert("papeis_ausentes".into(), json!(papeis_aus));
    res.insert("extras_ausentes".into(), json!(extras_aus));
    res.insert("manifesto_invalido".into(), json!(invalido));
    let estado = crate::painel::arquivo_estado(&vault).and_then(|p| nota::ler_arquivo(&p).ok());
    let rascunho = estado.as_ref().and_then(|t| {
        let fm = nota::ler(t).0;
        let d = parse_data(&campo(&fm, "atualizado")).filter(|_| estado_rascunho(&fm))?;
        let idade = (Local::now().date_naive() - d).num_days();
        (idade > RASCUNHO_MAX_DIAS).then_some(idade)
    });
    res.insert("estado_rascunho_antigo".into(), json!(rascunho));
    res.insert("estado_longo".into(), json!(estado.as_ref().map(|t| linhas(t).len()).filter(|n| *n > ESTADO_MAX_LINHAS)));
    let ind = Indice::novo(&vault);
    let ciclo = ciclo_de_vida(&vault, &ind);
    res.insert("vigente_cita_substituida".into(), json!(ciclo.cita));
    res.insert("revisao_vencida".into(), json!(ciclo.vencida));
    res.insert("sem_resumo".into(), json!(ciclo.sem_resumo));
    res.insert("frontmatter_divergente".into(), json!(ciclo.divergente));
    let (mut quebrados, mut fm_quebrado) = (Vec::new(), Vec::new());
    for rel in &ind.notas {
        let Ok(t) = nota::ler_arquivo(&vault.join(rel)) else { continue };
        quebrados.extend(ind.links(&t).into_iter().filter(|l| !ind.resolve(l)).map(|l| json!([rel, l])));
        let cabeca: String = t.chars().take(6000).collect();
        if cabeca.starts_with("---") && !FM_CRU.is_match(&cabeca) {
            fm_quebrado.push(rel.clone());
        }
    }
    res.insert("links_quebrados".into(), json!(quebrados));
    res.insert("frontmatter_quebrado".into(), json!(fm_quebrado));
    static GLOBAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^tipo-vault:\s*global").unwrap());
    let global = mf.as_ref().is_some_and(|t| GLOBAL.is_match(t));
    let claudes = if global { Vec::new() } else { claude_mds(&projeto) };
    res.insert("claude_md".into(), json!(claudes.iter().map(|c| c.strip_prefix(&projeto).unwrap_or(c)).collect::<Vec<_>>()));
    res.insert("claude_md_caminhos_ausentes".into(), json!(caminhos_ausentes(a, &projeto, &claudes)));
    res.insert("memoria".into(), if global { json!({"sem_memoria": true}) } else { memoria(a, &projeto) });
    Ok(Value::Object(res))
}

/// Como o `repr` de uma string no Python.
fn repr(s: &str) -> String {
    let aspa = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let corpo = s.replace('\\', "\\\\").replace('\n', "\\n").replace(aspa, &format!("\\{aspa}"));
    format!("{aspa}{corpo}{aspa}")
}

pub fn texto(r: &Value) -> String {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let lista = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let ou = |v: &Value, vazio: &str| {
        let l = lista(v);
        if l.is_empty() { vazio.to_string() } else { format!("[{}]", l.iter().map(|x| repr(&t(x))).collect::<Vec<_>>().join(", ")) }
    };
    let mut out = vec![format!("== {}", t(&r["vault"]))];
    out.push(format!("  manifesto: {}; papéis ausentes: {}; extras ausentes: {}", if r["manifesto"] == true { "ok" } else { "AUSENTE" },
        ou(&r["papeis_ausentes"], "nenhum"), ou(&r["extras_ausentes"], "nenhum")));
    let inv: Vec<String> = lista(&r["manifesto_invalido"]).iter().map(t).collect();
    if !inv.is_empty() {
        out.push(format!("  ⚠ manifesto com valor inválido (tratado como o mais restrito): {}", inv.join(", ")));
    }
    if let Some(d) = r["estado_rascunho_antigo"].as_i64() {
        out.push(format!("  ✗ ESTADO.md é rascunho de migração há {d} dias (limite {RASCUNHO_MAX_DIAS}): rode /cemv-devtrack para reescrevê-lo"));
    }
    if let Some(n) = r["estado_longo"].as_u64() {
        out.push(format!("  ⚠ ESTADO.md tem {n} linhas (limite {ESTADO_MAX_LINHAS}): corte o que é histórico, que mora no devtrack"));
    }
    for x in lista(&r["vigente_cita_substituida"]).iter().take(15) {
        out.push(format!("  ⚠ nota vigente cita nota substituída: {} -> {}", t(&x[0]), t(&x[1])));
    }
    for x in lista(&r["revisao_vencida"]).iter().take(15) {
        out.push(format!("  ⚠ {} vencido ({}): {}", t(&x[1]), t(&x[2]), t(&x[0])));
    }
    let sem = lista(&r["sem_resumo"]);
    if let Some(p) = sem.first() {
        out.push(format!("  · {} nota(s) de conhecimento sem `resumo:` (ex.: {})", sem.len(), t(p)));
    }
    for x in lista(&r["frontmatter_divergente"]).iter().take(10) {
        let chaves: Vec<String> = lista(&x[1]).iter().map(t).collect();
        out.push(format!("  ⚠ frontmatter lido diferente com e sem PyYAML ({}): {}", chaves.join(", "), t(&x[0])));
    }
    out.push(format!("  links quebrados: {}; frontmatter quebrado: {}", lista(&r["links_quebrados"]).len(), lista(&r["frontmatter_quebrado"]).len()));
    out.push(format!("  CLAUDE.md: {}; caminhos inexistentes citados: {}", ou(&r["claude_md"], "nenhum"), lista(&r["claude_md_caminhos_ausentes"]).len()));
    let m = &r["memoria"];
    let resumo = if m["sem_memoria"] == true {
        "{'sem_memoria': True}".to_string()
    } else if m["sem_indice"] == true {
        "{'links_quebrados': [], 'orfas': [], 'linhas': 0, 'bytes': 0, 'sem_indice': True}".to_string()
    } else {
        format!("{} linhas, {} B, links quebrados {}, órfãs {}", m["linhas"], m["bytes"], lista(&m["links_quebrados"]).len(), lista(&m["orfas"]).len())
    };
    out.push(format!("  memória: {resumo}"));
    if m["grande"] == true {
        out.push(format!("  ⚠ MEMORY.md passa do que o Claude Code carrega ({MEMORIA_MAX_LINHAS} linhas ou {} KB): o resto não entra na sessão", MEMORIA_MAX_BYTES / 1000));
    }
    out.join("\n")
}
