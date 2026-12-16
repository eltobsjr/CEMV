//! Critérios das specs, aprovação do comando exato, execução e prova (o V do CEMV). Porte de `scripts/specs.py`.
//! Regra que não afrouxa: só roda sozinho o texto exato que o dono aprovou; o que altera estado ou está em vault
//! versionado pede confirmação a cada vez.

use crate::disco;
use crate::indice::{env, ler_manifesto, papeis, Ambiente};
use crate::nota;
use crate::texto::linhas;
use indexmap::IndexMap;
use regex::Regex;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

const TRECHO_LINHAS: usize = 8;
const TRECHO_LARGURA: usize = 200;
pub const TIMEOUT_PADRAO: u64 = 300;
const HISTORICO: usize = 5;
const BACKUP_MANTER: usize = 20;
pub const SITUACOES: &[&str] = &["pendente", "em-progresso", "provado", "reconferir", "sem-prova", "manual", "descartado"];

pub fn msg(chave: &str) -> &'static str {
    match chave {
        "altera" => "altera estado: confirme a cada execução",
        "versionado" => "vault versionado: confirme a cada execução",
        "novo" => "comando novo ou alterado: aprove o texto exato",
        "manual" => "passo manual: só uma pessoa confirma",
        "vazia" => "sem verificação: escreva um comando ou um passo manual",
        "descartado" => "descartado",
        "nao_aprova_altera" => "comando que altera estado não fica aprovado; confirme a cada execução (--sim)",
        "nao_aprova_versionado" => "vault versionado: a aprovação não fica guardada; confirme a cada execução (--sim)",
        "gate_gravar" => "status não gravado: vault sensível ou versionado exige confirmação (--sim)",
        "nota_mudou" => "a linha do critério mudou durante a execução; status não gravado",
        _ => "",
    }
}

fn status_texto(s: &str) -> &'static str {
    match s {
        "concluido" => "✅ Concluído",
        "progresso" => "🔄 Em progresso",
        "descartado" => "❌ Descartado",
        _ => "🔲 Pendente",
    }
}

pub(crate) fn dados(a: &Ambiente) -> PathBuf {
    env("DADOS").map(PathBuf::from).unwrap_or_else(|| a.dado("aprovacoes.json").parent().unwrap().to_path_buf())
}

fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn hexa(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn limpo(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || "_.-".contains(c) { c } else { '_' }).collect()
}

pub(crate) fn slug(vault: &Path) -> String {
    let v = real(vault);
    let nome: String = limpo(&v.file_name().unwrap_or_default().to_string_lossy()).chars().take(40).collect();
    format!("{nome}-{}", &hexa(&Sha1::digest(v.to_string_lossy().as_bytes()))[..10])
}

fn ler_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}))
}

fn gravar_json(p: &Path, v: &Value) -> std::io::Result<()> {
    disco::criar_pasta(p.parent().unwrap())?;
    let mut buf = Vec::new();
    let f = serde_json::ser::PrettyFormatter::with_indent(b" ");
    serde::Serialize::serialize(v, &mut serde_json::Serializer::with_formatter(&mut buf, f))?;
    disco::gravar_atomico(p, &String::from_utf8_lossy(&buf), 0o600)
}

fn sem_acento(s: &str) -> String {
    s.nfd().filter(|c| get_general_category(*c) != GeneralCategory::NonspacingMark).collect::<String>().to_lowercase()
}

/// Intervalos (em bytes) do conteúdo de cada célula. `|` dentro de `código` ou escapado não divide.
fn celulas(linha: &str) -> Vec<(usize, usize)> {
    let s = linha.trim_end_matches(['\r', '\n']);
    let Some(ini) = s.find('|') else { return Vec::new() };
    let mut spans = Vec::new();
    let (mut comeco, mut em_codigo, mut pular) = (ini + 1, false, false);
    let b = s.as_bytes();
    for i in ini + 1..b.len() {
        if pular {
            pular = false;
            continue;
        }
        match b[i] {
            b'\\' if b.get(i + 1) == Some(&b'|') => pular = true,
            b'`' => em_codigo = !em_codigo,
            b'|' if !em_codigo => {
                spans.push((comeco, i));
                comeco = i + 1;
            }
            _ => {}
        }
    }
    if !s[comeco..].trim().is_empty() {
        spans.push((comeco, s.len()));
    }
    spans
}

fn status(texto: &str) -> &'static str {
    let t = sem_acento(texto);
    if texto.contains('✅') || t.contains("conclu") || ["ok", "feito"].contains(&t.trim()) {
        "concluido"
    } else if texto.contains('🔄') || t.contains("progresso") || t.contains("andamento") {
        "progresso"
    } else if texto.contains('❌') || t.contains("descart") || t.contains("cancel") {
        "descartado"
    } else {
        "pendente"
    }
}

/// Só é comando a célula que é INTEIRA um trecho de código; o resto é passo manual.
fn verificacao(celula: &str) -> (String, &'static str) {
    let v = celula.trim();
    let modelo = |s: &str| s.starts_with('{') && s.ends_with('}');
    if v.len() > 2 && v.starts_with('`') && v.ends_with('`') && !v[1..v.len() - 1].contains('`') {
        let cmd = v[1..v.len() - 1].replace("\\|", "|").trim().to_string();
        return if cmd.is_empty() || modelo(&cmd) { (String::new(), "vazia") } else { (cmd, "comando") };
    }
    if v.is_empty() || v == "-" || v == "—" || modelo(v) {
        (String::new(), "vazia")
    } else {
        (String::new(), "manual")
    }
}

#[derive(Clone)]
pub struct Criterio {
    pub ca: String,
    pub criterio: String,
    pub verificacao: String,
    pub comando: String,
    pub tipo: &'static str,
    pub status: &'static str,
    pub linha: usize,
    span: (usize, usize),
}

pub fn criterios(texto: &str) -> Vec<Criterio> {
    static SEPARADOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\|[\s:|-]+\|?\s*$").unwrap());
    let ls = linhas(texto);
    let tabela = |l: &str| l.trim_start().starts_with('|');
    let (mut out, mut i) = (Vec::new(), 0);
    while i < ls.len() {
        if tabela(ls[i]) {
            let cab: Vec<String> = celulas(ls[i]).iter().map(|&(a, b)| sem_acento(&ls[i][a..b]).trim().to_string()).collect();
            let col = |p: &str| cab.iter().position(|c| c.starts_with(p));
            if let (Some(crit), Some(ver), Some(st)) = (col("criterio"), col("verificacao"), col("status")) {
                if i + 1 < ls.len() && SEPARADOR.is_match(ls[i + 1]) {
                    let mut j = i + 2;
                    while j < ls.len() && tabela(ls[j]) {
                        let sp = celulas(ls[j]);
                        if sp.len() > crit.max(ver).max(st) {
                            let cel = |k: usize| &ls[j][sp[k].0..sp[k].1];
                            let ca = if crit != 0 { cel(0).trim().trim_matches('*').to_string() } else { String::new() };
                            let (comando, tipo) = verificacao(cel(ver));
                            out.push(Criterio {
                                ca: if ca.is_empty() { format!("L{}", j + 1) } else { ca },
                                criterio: cel(crit).trim().into(), verificacao: cel(ver).trim().into(),
                                comando, tipo, status: status(cel(st)), linha: j + 1, span: sp[st],
                            });
                        }
                        j += 1;
                    }
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// `## Arquivos por critério` com linhas `- CA01: src/a.py, tests/test_a.py`.
fn arquivos_declarados(texto: &str) -> IndexMap<String, Vec<String>> {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*[-*]\s*`?([A-Za-z]+\d+)`?\s*:\s*(.+)$").unwrap());
    let (mut out, mut dentro) = (IndexMap::new(), false);
    for ln in linhas(texto) {
        if let Some(t) = ln.strip_prefix("## ") {
            dentro = sem_acento(t).trim().starts_with("arquivos");
            continue;
        }
        if let Some(m) = dentro.then(|| ITEM.captures(ln)).flatten() {
            let v = m[2].split(',').map(|x| x.trim().trim_matches('`').to_string()).filter(|x| !x.is_empty()).collect();
            out.insert(m[1].to_string(), v);
        }
    }
    out
}

pub struct Spec {
    pub titulo: String,
    pub numero: Option<u64>,
    pub criterios: Vec<Criterio>,
    pub arquivos: IndexMap<String, Vec<String>>,
}

pub fn ler_spec(p: &Path) -> std::io::Result<Spec> {
    static FM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n.*?\r?\n---\r?\n?").unwrap());
    let texto = nota::ler_arquivo(p)?;
    let corpo = FM.replace(&texto, "");
    let nome = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Ok(Spec {
        titulo: nota::primeiro_h1(&corpo).unwrap_or_else(|| nome.trim_end_matches(".md").into()),
        numero: nota::numero_da_nota(&nome),
        criterios: criterios(&texto),
        arquivos: arquivos_declarados(&texto),
    })
}

fn pasta_features(vault: &Path) -> PathBuf {
    if let Some(f) = papeis(vault).get("features") {
        return vault.join(f);
    }
    ["features", "HUs"].iter().map(|d| vault.join(d)).find(|p| p.is_dir()).unwrap_or_else(|| vault.join("features"))
}

pub fn listar(vault: &Path) -> Vec<PathBuf> {
    fn desce(d: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if !e.file_name().to_string_lossy().starts_with('.') {
                    desce(&p, out);
                }
            } else if p.extension().is_some_and(|x| x == "md") && nota::ler_arquivo(&p).is_ok_and(|t| !criterios(&t).is_empty()) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    desce(&pasta_features(vault), &mut out);
    out.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    out
}

pub fn achar(vault: &Path, spec: &str) -> Option<PathBuf> {
    if spec.is_empty() {
        return None;
    }
    if Path::new(spec).is_file() {
        return std::path::absolute(spec).ok();
    }
    let todas = listar(vault);
    let nome = |p: &PathBuf| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if spec.bytes().all(|c| c.is_ascii_digit()) {
        let n: u64 = spec.parse().ok()?;
        return todas.into_iter().find(|p| nota::numero_da_nota(&nome(p)) == Some(n));
    }
    let alvo = sem_acento(spec);
    todas.into_iter().find(|p| sem_acento(&nome(p)).contains(&alvo))
}

pub fn pasta_projeto(vault: &Path) -> PathBuf {
    std::path::absolute(vault).ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

fn normalizar(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => {
                out.pop();
            }
            Component::ParentDir if out.has_root() => {}
            x => out.push(x),
        }
    }
    if out.as_os_str().is_empty() { ".".into() } else { out }
}

/// A seção `## Arquivos por critério` mais os caminhos que aparecem no comando (só os de dentro do projeto).
fn arquivos_ligados(proj: &Path, spec: &Spec, ca: &str) -> Vec<String> {
    let mut out = spec.arquivos.get(ca).cloned().unwrap_or_default();
    if let Some(c) = spec.criterios.iter().find(|c| c.ca == ca && !c.comando.is_empty()) {
        let partes = shlex::split(&c.comando).unwrap_or_else(|| c.comando.split_whitespace().map(String::from).collect());
        for p in partes {
            let p = p.split("::").next().unwrap_or("");
            if p.starts_with('-') || p.is_empty() {
                continue;
            }
            let alvo = normalizar(&proj.join(p));
            if alvo.is_file() && alvo.starts_with(proj) {
                out.push(alvo.strip_prefix(proj).unwrap().to_string_lossy().into_owned());
            }
        }
    }
    let mut v: Vec<String> = out.iter().map(|x| normalizar(Path::new(x)).to_string_lossy().into_owned()).collect();
    v.sort();
    v.dedup();
    v
}

fn hash_arquivo(p: &Path) -> String {
    std::fs::read(p).map(|b| hexa(&Sha256::digest(b))).unwrap_or_default()
}

/// (sensibilidade, versionado). Sem manifesto legível: falha fechada.
fn manifesto(vault: &Path) -> (String, String) {
    ler_manifesto(vault).map(|m| (m.sens, m.versionado)).unwrap_or_else(|_| ("alta".into(), "true".into()))
}

pub fn versionado(vault: &Path) -> bool {
    manifesto(vault).1 == "true"
}

pub fn chave(vault: &Path, comando: &str) -> String {
    hexa(&Sha256::digest(format!("{}\0{comando}", real(vault).to_string_lossy()).as_bytes()))
}

fn palavra_em(lista: &str, w: &str) -> bool {
    lista.split(' ').any(|x| x == w)
}

fn subcomandos(w0: &str) -> &'static str {
    match w0 {
        "git" => "push commit reset checkout switch clean rebase merge tag am apply stash rm mv restore pull fetch cherry-pick revert branch init clone add",
        "npm" | "yarn" | "pnpm" | "bun" => "publish install i ci add remove uninstall update upgrade link unpublish version",
        "pip" | "pip3" => "install uninstall",
        "uv" => "pip add remove sync publish",
        "poetry" => "add remove install publish update",
        "cargo" => "install publish add remove",
        "gem" => "install push uninstall",
        "go" => "install get",
        "brew" => "install uninstall upgrade",
        "kubectl" => "apply delete create rollout scale patch replace edit drain",
        "helm" => "install upgrade uninstall rollback",
        "terraform" => "apply destroy import taint",
        "docker" => "rm rmi push kill stop run compose system volume network",
        "flutter" => "pub clean create upgrade",
        "dart" => "pub",
        _ => "",
    }
}

const SEMPRE: &str = "rm rmdir mv dd mkfs chmod chown sudo doas shred truncate tee kill pkill killall reboot shutdown ln install mount umount";
const NUVEM: &str = "supabase firebase vercel netlify fly flyctl heroku gcloud aws az wrangler railway";

/// O comando parece mudar algo fora da própria execução? Falso negativo é possível; por isso só roda o aprovado.
pub fn altera_estado(comando: &str) -> bool {
    static SEM_EFEITO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d*>&\d+|&>\s*/dev/null|\d*>>?\s*/dev/null").unwrap());
    static SEPARA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\|\||&&|[;|&()]|`|\$\(").unwrap());
    static ATRIB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").unwrap());
    static PERIGO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[:/_.-])(deploy|migrat|publish|release|seed|drop|truncate|destroy|delete|purge|wipe)").unwrap());
    let cmd = SEM_EFEITO.replace_all(comando, " ");
    // redireciona para arquivo (`>` que não é parte de `<>`, `>=`, `=>` ou `!>`)
    let b = cmd.as_bytes();
    if b.iter().enumerate().any(|(i, c)| *c == b'>' && (i == 0 || !b"<>=!".contains(&b[i - 1]))) {
        return true;
    }
    let base = |s: &str| s.rsplit('/').next().unwrap_or(s).to_string();
    for seg in SEPARA.split(&cmd) {
        let mut w: Vec<&str> = seg.split_whitespace().collect();
        while !w.is_empty() && ATRIB.is_match(w[0]) {
            w.remove(0);
        }
        if w.is_empty() {
            continue;
        }
        let mut w0 = base(w[0]);
        let mut w1 = w.get(1).copied().unwrap_or("").to_string();
        if (w0 == "python" || w0 == "python3") && w1 == "-m" && w.len() > 2 {
            w0 = w[2].to_string();
            w1 = w.get(3).copied().unwrap_or("").to_string();
        }
        let resto = &w[1..];
        if palavra_em(SEMPRE, &w0) || palavra_em(NUVEM, &w0) || (!w1.is_empty() && palavra_em(subcomandos(&w0), &w1)) {
            return true;
        }
        if (w0 == "sed" && resto.iter().any(|x| x.starts_with("-i")))
            || (w0 == "find" && ["-delete", "-exec", "-execdir"].iter().any(|f| w.contains(f)))
            || (w0 == "xargs" && resto.iter().any(|x| palavra_em(SEMPRE, &base(x))))
            || (["curl", "wget", "http"].contains(&w0.as_str())
                && "-X --request -d --data --data-raw --data-binary -T --upload-file -F --form -o -O --output".split(' ').any(|f| w.contains(&f)))
        {
            return true;
        }
        let mut nomes: Vec<&str> = vec![&w0];
        nomes.extend(w.iter().skip(1).take(1).filter(|x| !x.contains('/') && !x.contains('.')));
        if ["npm", "yarn", "pnpm", "bun", "make", "just", "task"].contains(&w0.as_str()) && w.len() > 1 {
            nomes.extend(w.iter().skip(1).take(2));
        }
        if nomes.iter().any(|x| PERIGO.is_match(&x.to_lowercase())) {
            return true;
        }
    }
    false
}

fn caminho_aprovacoes(a: &Ambiente) -> PathBuf {
    dados(a).join("aprovacoes.json")
}

pub fn aprovado(a: &Ambiente, vault: &Path, comando: &str) -> bool {
    ler_json(&caminho_aprovacoes(a))["aprovacoes"].get(chave(vault, comando)).is_some()
}

/// "" se pode rodar sozinho; senão o motivo.
pub fn precisa_aprovacao(a: &Ambiente, vault: &Path, comando: &str) -> &'static str {
    if altera_estado(comando) {
        msg("altera")
    } else if versionado(vault) {
        msg("versionado")
    } else if !aprovado(a, vault, comando) {
        msg("novo")
    } else {
        ""
    }
}

fn mudar_aprovacoes(a: &Ambiente, f: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let _t = disco::trava(&dados(a).join(".trava-aprovacoes")).map_err(|e| e.to_string())?;
    let p = caminho_aprovacoes(a);
    let mut d = ler_json(&p);
    if !d.is_object() {
        d = json!({});
    }
    let obj = d.as_object_mut().unwrap();
    let ap = obj.entry("aprovacoes").or_insert_with(|| json!({}));
    f(ap.as_object_mut().ok_or("aprovacoes.json inválido")?);
    gravar_json(&p, &d).map_err(|e| e.to_string())
}

pub fn aprovar(a: &Ambiente, vault: &Path, comando: &str) -> Result<String, String> {
    if altera_estado(comando) {
        return Err(msg("nao_aprova_altera").into());
    }
    if versionado(vault) {
        return Err(msg("nao_aprova_versionado").into());
    }
    if crate::prevencao::sensivel(comando) {return Err("comando sensível".into());}
    let k = chave(vault, comando);
    let item = json!({"vault": real(vault), "comando": comando, "aprovado_em": agora()});
    mudar_aprovacoes(a, |m| {
        m.insert(k.clone(), item);
    })?;
    Ok(k)
}

pub fn revogar(a: &Ambiente, vault: &Path, comando: &str) -> Result<bool, String> {
    let mut tirou = false;
    mudar_aprovacoes(a, |m| tirou = m.shift_remove(&chave(vault, comando)).is_some())?;
    Ok(tirou)
}

fn agora() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn caminho_provas(a: &Ambiente, vault: &Path) -> PathBuf {
    dados(a).join("provas").join(format!("{}.json", slug(vault)))
}

pub fn provas(a: &Ambiente, vault: &Path) -> Value {
    ler_json(&caminho_provas(a, vault)).get("specs").cloned().unwrap_or_else(|| json!({}))
}

fn guardar_prova(a: &Ambiente, vault: &Path, rel: &str, rec: &Value) -> std::io::Result<()> {
    let _t = disco::trava(&dados(a).join(".trava-provas"))?;
    let p = caminho_provas(a, vault);
    let mut d = ler_json(&p);
    d["vault"] = json!(real(vault));
    if !d["specs"].is_object() {
        d["specs"] = json!({});
    }
    let item = &mut d["specs"][rel][rec["ca"].as_str().unwrap_or("")];
    let mut hist = item["historico"].as_array().cloned().unwrap_or_default();
    let sobra = hist.len().saturating_sub(HISTORICO - 1);
    hist.drain(..sobra);
    hist.push(json!({"instante":rec["instante"], "criterio": rec["criterio"], "revisao":rec["revisao"], "resultado": rec["resultado"], "data": rec["data"], "commit": rec["commit"], "comando": rec["comando"]}));
    *item = json!({"historico": hist, "ultima": rec});
    gravar_json(&p, &d)
}

fn situacao_criterio(proj: &Path, c: &Criterio, prova: &Value) -> (&'static str, Vec<String>) {
    match c.status {
        "descartado" => return ("descartado", vec![]),
        "pendente" => return ("pendente", vec![]),
        "progresso" => return ("em-progresso", vec![]),
        _ => {}
    }
    if c.tipo == "manual" {
        return ("manual", vec![]);
    }
    let ult = &prova["ultima"];
    if c.tipo != "comando" || ult["resultado"] != "passou" {
        return ("sem-prova", vec![]);
    }
    if ult["criterio"] != c.criterio.as_str() || ult["comando"] != c.comando.as_str() {
        return ("reconferir", vec![]);
    }
    let mudaram: Vec<String> = ult["arquivos"].as_object().into_iter().flatten()
        .filter(|(f, h)| h.as_str() != Some(&hash_arquivo(&proj.join(f)))).map(|(f, _)| f.clone()).collect();
    (if mudaram.is_empty() { "provado" } else { "reconferir" }, mudaram)
}

/// [{rel, path, titulo, numero, criterios: [...], resumo}]
pub fn situacao(a: &Ambiente, vault: &Path, spec: Option<&Path>) -> Vec<Value> {
    let proj = pasta_projeto(vault);
    let pv = provas(a, vault);
    let alvos = spec.map(|p| vec![p.to_path_buf()]).unwrap_or_else(|| listar(vault));
    let mut out = Vec::new();
    for p in alvos {
        let Ok(s) = ler_spec(&p) else { continue };
        let rel = p.strip_prefix(vault).unwrap_or(&p).to_string_lossy().into_owned();
        let cr: Vec<Value> = s.criterios.iter().map(|c| {
            let prova = &pv[&rel][&c.ca];
            let (mut sit, mud) = situacao_criterio(&proj, c, prova);
            let ult = &prova["ultima"];
            let ligados = arquivos_ligados(&proj, &s, &c.ca);
            if sit == "provado" && (ult["arquivos"].as_object().map(|m| m.len()) != Some(ligados.len())
                || ligados.iter().any(|f| ult["arquivos"].get(f).is_none())) {
                sit = "reconferir";
            }
            let tdd = sit == "provado" && prova["historico"].as_array().into_iter().flatten().rev()
                .take_while(|h| h["revisao"].is_string() && h["revisao"] == ult["revisao"])
                .any(|h| h["resultado"] == "falhou");
            let motivo = match (sit, mud.is_empty()) {
                ("reconferir", true) if ult["comando"] != c.comando => "comando mudou",
                ("reconferir", true) => "critério ou vínculos mudaram",
                ("reconferir", false) => "arquivo mudou",
                _ => "",
            };
            let mut ult = prova["ultima"].clone();
            if let Some(o) = ult.as_object_mut() {
                o.shift_remove("arquivos");
            }
            let aprov = if c.tipo == "comando" { precisa_aprovacao(a, vault, &c.comando) } else { "" };
            json!({"tdd":tdd, "ca": c.ca, "criterio": c.criterio, "verificacao": c.verificacao, "comando": c.comando, "tipo": c.tipo,
                   "status": c.status, "linha": c.linha, "situacao": sit, "mudaram": mud, "motivo": motivo, "prova": ult, "aprovacao": aprov})
        }).collect();
        let resumo: Map<String, Value> = SITUACOES.iter().map(|s| (s.to_string(), json!(cr.iter().filter(|c| c["situacao"] == *s).count()))).collect();
        out.push(json!({"rel": rel, "path": p, "titulo": s.titulo, "numero": s.numero, "criterios": cr, "resumo": resumo}));
    }
    out
}

fn git(proj: &Path, args: &[&str]) -> String {
    Command::new("git").arg("-C").arg(proj).args(args).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// Como no Python: processo morto por sinal tem código negativo.
fn codigo_de(st: std::process::ExitStatus) -> Option<i32> {
    st.code().or_else(|| std::os::unix::process::ExitStatusExt::signal(&st).map(|s| -s))
}

/// Roda um comando já liberado na pasta do projeto. Linhas sensíveis são omitidas antes do log e da saída ao vivo.
fn rodar(comando: &str, proj: &Path, log: &Path, timeout: u64, ao_vivo: &mut dyn FnMut(&str)) -> std::io::Result<(&'static str, Option<i32>, Vec<String>)> {
    disco::criar_pasta(log.parent().unwrap())?;
    let mut f = std::fs::File::create(log)?;
    std::fs::set_permissions(log, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    write!(f, "$ {comando}\n# pasta: {}\n# início: {}\n\n", proj.display(), agora())?;
    // um grupo de processos próprio, para o tempo esgotado matar os filhos também; stderr junto do stdout
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c").arg(format!("exec 2>&1\n{comando}")).current_dir(proj).stdin(Stdio::null()).stdout(Stdio::piped()).process_group(0);
    let mut filho = match cmd.spawn() {
        Ok(p) => p,
        Err(e) => {
            writeln!(f, "erro ao iniciar: {e}")?;
            return Ok(("erro", None, vec![e.to_string()]));
        }
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let saida = filho.stdout.take().unwrap();
    std::thread::spawn(move || {
        let mut r = BufReader::new(saida);
        let mut buf = Vec::new();
        while matches!(r.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
            let l = String::from_utf8_lossy(&buf).trim_end_matches(['\n', '\r']).to_string();
            buf.clear();
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let mut ls = Vec::new();
    let fim = Instant::now() + Duration::from_secs(timeout);
    let mut receber = |l: String, ls: &mut Vec<String>, f: &mut std::fs::File| {
        let l = if crate::prevencao::sensivel(&l) { "[saída omitida]".to_owned() } else { l };
        let _ = writeln!(f, "{l}");
        ao_vivo(&l);
        ls.push(l);
    };
    let (resultado, codigo) = loop {
        while let Ok(l) = rx.try_recv() {
            receber(l, &mut ls, &mut f);
        }
        if let Some(st) = filho.try_wait()? {
            break (if st.success() { "passou" } else { "falhou" }, codigo_de(st));
        }
        if Instant::now() >= fim {
            // SAFETY: kill num grupo de processos que este processo acabou de criar
            unsafe { libc::killpg(filho.id() as i32, libc::SIGKILL) };
            let st = filho.wait()?;
            ls.push(format!("(tempo esgotado: {timeout} s)"));
            break ("tempo-esgotado", codigo_de(st));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let mut resto = Instant::now() + Duration::from_secs(2);
    while let Ok(l) = rx.recv_timeout(resto.saturating_duration_since(Instant::now())) {
        receber(l, &mut ls, &mut f);
        resto = resto.min(Instant::now() + Duration::from_secs(2));
    }
    writeln!(f, "\n# fim: {} código {} -> {resultado}", agora(), codigo.map_or("None".into(), |c| c.to_string()))?;
    Ok((resultado, codigo, ls))
}

fn escrever_status(a: &Ambiente, vault: &Path, path: &Path, mudancas: &IndexMap<String, (String, &'static str)>, confirmar: bool) -> std::io::Result<(Vec<String>, Vec<String>)> {
    if mudancas.is_empty() {
        return Ok((vec![], vec![]));
    }
    let (sens, vers) = manifesto(vault);
    if (sens == "alta" || vers == "true") && !confirmar {
        return Ok((vec![], vec![msg("gate_gravar").into()]));
    }
    let (mut gravados, mut avisos) = (Vec::new(), Vec::new());
    let _t = disco::trava(&dados(a).join(".trava-specs"))?;
    // sem normalizar fim de linha: só a célula Status muda
    let texto = std::fs::read_to_string(path)?;
    let mut ls: Vec<String> = texto.split_inclusive('\n').map(String::from).collect();
    for c in criterios(&texto) {
        let Some((usado, novo)) = mudancas.get(&c.ca) else { continue };
        if &c.comando != usado {
            avisos.push(format!("{}: {}", c.ca, msg("nota_mudou")));
            continue;
        }
        if c.status == *novo {
            continue;
        }
        let ln = &ls[c.linha - 1];
        ls[c.linha - 1] = format!("{} {} {}", &ln[..c.span.0], status_texto(novo), &ln[c.span.1..]);
        gravados.push(c.ca.clone());
    }
    if !gravados.is_empty() {
        let nome: String = path.file_name().unwrap_or_default().to_string_lossy().chars().take(60).collect();
        disco::copia(path, &dados(a).join("backups/specs").join(slug(vault)), &format!("{nome}-"), "", BACKUP_MANTER)?;
        disco::gravar_atomico(path, &ls.concat(), disco::modo_de(path, 0o644))?;
    }
    Ok((gravados, avisos))
}

/// `confirmar` é o "sim" do dono para ESTA execução. Resultado por critério: passou, falhou, tempo-esgotado, erro,
/// aguarda-aprovacao, manual, vazia ou descartado.
#[allow(clippy::too_many_arguments)]
pub fn verificar(a: &Ambiente, vault: &Path, spec_path: &Path, ca: Option<&str>, confirmar: bool, gravar: bool, timeout: u64, ao_vivo: &mut dyn FnMut(&str, &str)) -> Result<Vec<Value>, String> {
    let io = |e: std::io::Error| e.to_string();
    let spec = ler_spec(spec_path).map_err(io)?;
    let proj = pasta_projeto(vault);
    let rel = spec_path.strip_prefix(vault).unwrap_or(spec_path).to_string_lossy().into_owned();
    let commit = git(&proj, &["rev-parse", "--short", "HEAD"]);
    let sujo = !commit.is_empty() && !git(&proj, &["status", "--porcelain"]).is_empty();
    let mut out = Vec::new();
    let mut mudancas: IndexMap<String, (String, &'static str)> = IndexMap::new();
    for c in spec.criterios.iter().filter(|c| ca.is_none_or(|x| x == c.ca)) {
        if crate::prevencao::sensivel(&c.comando) || crate::prevencao::sensivel(&c.criterio) {
            return Err("remova dados sensíveis do critério e do comando".into());
        }
        let mut base = json!({"ca": c.ca, "criterio": c.criterio, "comando": c.comando, "status_antes": c.status});
        let pronto = if c.status == "descartado" {
            Some(("descartado", msg("descartado")))
        } else if c.tipo != "comando" {
            Some((c.tipo, msg(c.tipo)))
        } else {
            let m = precisa_aprovacao(a, vault, &c.comando);
            (!m.is_empty() && !confirmar).then_some(("aguarda-aprovacao", m))
        };
        if let Some((r, m)) = pronto {
            base["resultado"] = json!(r);
            base["motivo"] = json!(m);
            out.push(base);
            continue;
        }
        let ligados = arquivos_ligados(&proj, &spec, &c.ca);
        let anterior = provas(a, vault)[&rel][&c.ca]["ultima"].clone();
        let ts = chrono::Local::now();
        let prefixo = spec.numero.map(|n| format!("{n:03}-")).unwrap_or_else(|| format!("{}-", slug(spec_path).chars().take(20).collect::<String>()));
        let nome = limpo(&format!("{prefixo}{}-{}.log", c.ca, ts.format("%Y%m%d-%H%M%S-%6f")));
        let log = dados(a).join("provas/logs").join(slug(vault)).join(nome);
        let t0 = Instant::now();
        let (resultado, codigo, ls) = rodar(&c.comando, &proj, &log, timeout, &mut |l| ao_vivo(&c.ca, l)).map_err(io)?;
        let cheias: Vec<&String> = ls.iter().filter(|l| !l.trim().is_empty()).collect();
        let trecho = cheias.iter().skip(cheias.len().saturating_sub(TRECHO_LINHAS)).map(|l| l.chars().take(TRECHO_LARGURA).collect::<String>()).collect::<Vec<_>>().join("\n");
        base["revisao"] = json!(hexa(&Sha256::digest(format!("{}\0{}\0{}", c.criterio, c.comando, ligados.join("\0")).as_bytes())));
        base["resultado"] = json!(resultado);
        base["codigo"] = json!(codigo);
        base["instante"] = json!(ts.to_rfc3339());
        base["data"] = json!(ts.format("%Y-%m-%dT%H:%M:%S").to_string());
        base["commit"] = json!(commit);
        base["sujo"] = json!(sujo);
        base["trecho"] = json!(trecho);
        base["log"] = json!(log);
        base["duracao"] = json!((t0.elapsed().as_secs_f64() * 100.0).round() / 100.0);
        base["arquivos"] = Value::Object(ligados.iter().map(|f| (f.clone(), json!(hash_arquivo(&proj.join(f))))).collect());
        if resultado != "passou" && (c.status == "concluido" || anterior["resultado"] == "passou") {
            let qual = spec.numero.map(|n| n.to_string()).unwrap_or_else(|| rel.clone());
            let quando = anterior["data"].as_str().map(|d| {
                let com = anterior["commit"].as_str().filter(|c| !c.is_empty()).unwrap_or("sem commit");
                format!(" (em {}, {com})", d.chars().take(10).collect::<String>())
            }).unwrap_or_default();
            base["aprendizado_proposto"] = json!(format!("{} da spec {qual} passava{quando} e quebrou. Se a causa ensinar algo, proponha um /cemv-learn ao usuário; não grave sem o sim.", c.ca));
        }
        guardar_prova(a, vault, &rel, &base).map_err(io)?;
        if resultado == "passou" {
            mudancas.insert(c.ca.clone(), (c.comando.clone(), "concluido"));
        } else if c.status != "progresso" {
            mudancas.insert(c.ca.clone(), (c.comando.clone(), "progresso"));
        }
        out.push(base);
    }
    if gravar {
        let (gravados, avisos) = escrever_status(a, vault, spec_path, &mudancas, confirmar).map_err(io)?;
        for r in out.iter_mut() {
            let id = r["ca"].as_str().unwrap_or("").to_string();
            if let Some((_, novo)) = mudancas.get(&id) {
                let foi = gravados.contains(&id);
                r["status_gravado"] = json!(foi);
                r["status_depois"] = if foi { json!(novo) } else { r["status_antes"].clone() };
            }
        }
        if !avisos.is_empty() {
            out.push(json!({"ca": "", "resultado": "aviso", "motivo": avisos.join("; ")}));
        }
    }
    Ok(out)
}

const CODIGO: &[&str] = &[".py", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".go", ".dart", ".rs", ".java", ".kt", ".rb", ".swift", ".php",
    ".cs", ".c", ".cc", ".cpp", ".h", ".ex", ".exs", ".scala", ".vue", ".svelte"];
const PASTAS_TESTE: &[&str] = &["tests", "test", "spec", "__tests__", "testes"];
const MAX_TESTES: usize = 5;

/// (nome sem extensão, extensão com ponto), como o `os.path.splitext`.
fn separar_ext(nome: &str) -> (&str, &str) {
    match nome.rfind('.') {
        Some(i) if nome[..i].bytes().any(|b| b != b'.') => nome.split_at(i),
        _ => (nome, ""),
    }
}

pub fn eh_teste(rel: &str) -> bool {
    let (pasta, nome) = rel.rsplit_once('/').unwrap_or(("", rel));
    let base = separar_ext(nome).0;
    nome.starts_with("test_") || ["_test", "_spec", "Test", "Tests"].iter().any(|f| base.ends_with(f))
        || nome.contains(".test.") || nome.contains(".spec.") || pasta.split('/').any(|p| PASTAS_TESTE.contains(&p))
}

/// Testes que a convenção da linguagem liga a um arquivo de código (só os que existem). Um teste aponta para si mesmo.
fn testes_por_convencao(proj: &Path, rel: &str) -> Vec<String> {
    if eh_teste(rel) {
        return vec![rel.into()];
    }
    let (d, nome) = rel.rsplit_once('/').unwrap_or(("", rel));
    let (base, ext) = separar_ext(nome);
    let resto = d.split_once('/').map_or("", |x| x.1);
    let j = |a: &str, b: &str| Path::new(a).join(b).to_string_lossy().into_owned();
    let c: Vec<String> = match ext {
        ".py" => vec![format!("tests/test_{base}.py"), format!("test/test_{base}.py"), j(d, &format!("test_{base}.py")),
            format!("tests/{base}_test.py"), j(&j("tests", resto), &format!("test_{base}.py"))],
        ".ts" | ".tsx" | ".js" | ".jsx" | ".mjs" | ".cjs" | ".vue" | ".svelte" => vec![j(d, &format!("{base}.test{ext}")),
            j(d, &format!("{base}.spec{ext}")), j(&j(d, "__tests__"), &format!("{base}.test{ext}")),
            format!("tests/{base}.test{ext}"), format!("test/{base}.test{ext}")],
        ".go" => vec![j(d, &format!("{base}_test.go"))],
        ".dart" => vec![j(&j("test", resto), &format!("{base}_test.dart")), format!("test/{base}_test.dart")],
        ".java" | ".kt" => vec![rel.replace("src/main", "src/test").replace(nome, &format!("{base}Test{ext}"))],
        ".rb" => vec![j(&j("spec", resto), &format!("{base}_spec.rb")), format!("test/{base}_test.rb")],
        ".rs" => vec![format!("tests/{base}.rs")],
        _ => vec![],
    };
    let mut achados: Vec<String> = c.iter().filter(|x| proj.join(x).is_file()).map(|x| normalizar(Path::new(x)).to_string_lossy().into_owned()).collect();
    if achados.is_empty() && base.chars().count() >= 3 {
        // procura curta nas pastas de teste comuns, pelo nome
        fn anda(d: &Path, proj: &Path, base: &str, vistos: &mut usize, achados: &mut Vec<String>) -> bool {
            let mut dirs = Vec::new();
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let f = e.file_name().to_string_lossy().into_owned();
                if e.path().is_dir() {
                    if e.file_type().is_ok_and(|t| t.is_dir()) && !f.starts_with('.') && f != "node_modules" && f != "__pycache__" {
                        dirs.push(e.path());
                    }
                    continue;
                }
                *vistos += 1;
                let baixo = f.to_lowercase();
                if baixo.contains(base) && (baixo.contains("test") || baixo.contains("spec")) {
                    achados.push(e.path().strip_prefix(proj).unwrap_or(&e.path()).to_string_lossy().into_owned());
                }
            }
            if *vistos > 3000 {
                return false;
            }
            dirs.iter().all(|x| anda(x, proj, base, vistos, achados))
        }
        let (mut vistos, baixo) = (0, base.to_lowercase());
        for pasta in PASTAS_TESTE {
            anda(&proj.join(pasta), proj, &baixo, &mut vistos, &mut achados);
        }
    }
    achados.sort();
    achados.dedup();
    achados.truncate(MAX_TESTES);
    achados
}

pub type Ligacoes = IndexMap<String, Vec<Value>>;

/// {arquivo relativo ao projeto: [critérios ligados]}, lido uma vez para várias consultas.
pub fn mapa_ligacoes(vault: &Path) -> Ligacoes {
    let proj = pasta_projeto(vault);
    let mut mapa = Ligacoes::new();
    for p in listar(vault) {
        let Ok(spec) = ler_spec(&p) else { continue };
        let rel = p.strip_prefix(vault).unwrap_or(&p).to_string_lossy().into_owned();
        for c in spec.criterios.iter().filter(|c| c.status != "descartado") {
            for f in arquivos_ligados(&proj, &spec, &c.ca) {
                mapa.entry(f).or_default().push(json!({"spec": rel, "numero": spec.numero, "ca": c.ca, "comando": c.comando}));
            }
        }
    }
    mapa
}

/// Como o `os.path.realpath`: resolve links do trecho que existe e mantém o resto.
fn caminho_real(p: &Path) -> PathBuf {
    let p = normalizar(&std::path::absolute(p).unwrap_or_else(|_| p.into()));
    for base in p.ancestors() {
        if let Ok(r) = std::fs::canonicalize(base) {
            let resto = p.strip_prefix(base).unwrap_or(Path::new(""));
            return if resto.as_os_str().is_empty() { r } else { r.join(resto) };
        }
    }
    p
}

/// Critérios e testes que um arquivo afeta. `None` se o arquivo é do vault ou de fora do projeto. Só lê.
pub fn afetados(vault: &Path, arquivo: &Path, mapa: &Ligacoes) -> Option<Value> {
    let proj = pasta_projeto(vault);
    let (alvo, raiz) = (caminho_real(arquivo), caminho_real(&proj));
    if alvo == raiz || !alvo.starts_with(&raiz) || (alvo.starts_with(caminho_real(vault)) && alvo != caminho_real(vault)) {
        return None;
    }
    let rel = alvo.strip_prefix(&raiz).ok()?.to_string_lossy().into_owned();
    Some(json!({"arquivo": rel, "criterios": mapa.get(&rel).cloned().unwrap_or_default(),
                "testes": testes_por_convencao(&proj, &rel), "codigo": CODIGO.iter().any(|e| rel.ends_with(e))}))
}

/// Texto curto para o contexto (até 560 caracteres) ou vazio se não há o que dizer.
pub fn aviso_edicao(d: &Value) -> String {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let arquivo = t(&d["arquivo"]);
    let crit = d["criterios"].as_array().cloned().unwrap_or_default();
    let testes: Vec<String> = d["testes"].as_array().into_iter().flatten().map(t).collect();
    let mut partes = Vec::new();
    if !crit.is_empty() {
        let v: Vec<String> = crit.iter().take(3).map(|c| {
            let spec = c["numero"].as_u64().map_or_else(|| t(&c["spec"]), |n| n.to_string());
            let cmd: String = t(&c["comando"]).chars().take(80).collect();
            let como = if cmd.is_empty() { " (passo manual)".into() } else { format!(" (`{cmd}`)") };
            format!("{} da spec {spec}{como}", t(&c["ca"]))
        }).collect();
        partes.push(format!("afeta {}", v.join("; ")));
    }
    if !testes.is_empty() {
        partes.push(format!("testes por convenção: {}", testes.join(", ")));
    }
    if partes.is_empty() {
        if d["codigo"] != true || eh_teste(&arquivo) {
            return String::new();
        }
        return format!("tdd-hook: {arquivo} está sem teste ligado (nenhum critério de spec nem teste por convenção). Nenhum teste foi rodado.");
    }
    let mut txt = format!("tdd-hook: {arquivo} {}. Nenhum teste foi rodado (o hook só aponta).", partes.join("; "));
    if let Some((n, c)) = crit.first().and_then(|c| c["numero"].as_u64().map(|n| (n, c))) {
        txt += &format!(" Para provar: `cemv spec verificar --spec {n:03} --ca {}`.", t(&c["ca"]));
    }
    txt.chars().take(560).collect()
}

/// Tabela Markdown dos critérios e da última prova (comentário de PR ou resumo de CI). Nunca roda comando.
pub fn relatorio(a: &Ambiente, vault: &Path) -> String {
    let mut out: Vec<String> = ["## Critérios das specs", "", "| Spec | CA | Critério | Situação | Última prova |", "|---|---|---|---|---|"].map(String::from).into();
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    for s in situacao(a, vault, None) {
        let num = s["numero"].as_u64().map_or_else(|| t(&s["rel"]), |n| format!("{n:03}"));
        for cr in s["criterios"].as_array().into_iter().flatten() {
            let p = &cr["prova"];
            let prova = if p.as_object().is_some_and(|o| !o.is_empty()) {
                let commit = Some(t(&p["commit"])).filter(|c| !c.is_empty()).map(|c| format!(" ({c})")).unwrap_or_default();
                format!("{} em {}{commit}", t(&p["resultado"]), t(&p["data"]).chars().take(10).collect::<String>())
            } else {
                "—".into()
            };
            out.push(format!("| {num} | {} | {} | {} | {prova} |", t(&cr["ca"]), t(&cr["criterio"]).replace('|', "/"), t(&cr["situacao"])));
        }
    }
    out.push(String::new());
    out.push("Nenhum comando foi rodado para gerar este relatório (`cemv spec relatorio`).".into());
    out.join("\n")
}

const SISTEMA_MAX_LINHAS: usize = 60;

/// O que o sistema faz hoje, uma linha por critério concluído. Comportamento, nunca o comando nem o arquivo.
pub fn rascunho_sistema(a: &Ambiente, vault: &Path) -> String {
    let (mut corpo, mut n) = (Vec::<String>::new(), 0);
    for s in situacao(a, vault, None) {
        let itens: Vec<String> = s["criterios"].as_array().into_iter().flatten().filter_map(|c| {
            let sufixo = match c["situacao"].as_str()? {
                "provado" | "manual" => "",
                "reconferir" => " (reconferir)",
                "sem-prova" => " (sem prova)",
                _ => return None,
            };
            Some(format!("- {}{sufixo}", c["criterio"].as_str().unwrap_or("")))
        }).collect();
        if itens.is_empty() {
            continue;
        }
        if n + itens.len() > SISTEMA_MAX_LINHAS {
            corpo.push(format!("\n(… mais specs; o limite é {SISTEMA_MAX_LINHAS} linhas: veja `cemv spec status`)"));
            break;
        }
        n += itens.len();
        corpo.push(String::new());
        corpo.push(format!("## {}", s["titulo"].as_str().unwrap_or("")));
        corpo.extend(itens);
    }
    if corpo.is_empty() {
        corpo = vec![String::new(), "(nenhum critério concluído ainda)".into()];
    }
    let cab = format!("---\ntipo: sistema\natualizado: {}\nfonte: critérios concluídos das specs (cemv spec sistema)\n---\n\n# Sistema — o que ele faz hoje\n\nComportamento, não implementação. Cada linha vem de um critério concluído; a fonte é a spec. Reescrito ao fechar uma feature.", chrono::Local::now().date_naive());
    format!("{cab}\n{}\n", corpo.join("\n"))
}

/// Grava o SISTEMA.md (papel `sistema` do manifesto), com cópia do anterior fora do vault.
pub fn gravar_sistema(a: &Ambiente, vault: &Path, texto: &str) -> Result<PathBuf, String> {
    let e = |x: std::io::Error| x.to_string();
    let p = vault.join(crate::indice::papeis(vault).get("sistema").filter(|x| !x.is_empty()).map_or("SISTEMA.md", String::as_str));
    let _t = disco::trava(&dados(a).join(".trava-specs")).map_err(e)?;
    if p.is_file() {
        disco::copia(&p, &dados(a).join("backups/specs").join(slug(vault)), "SISTEMA.md-", "", usize::MAX).map_err(e)?;
    }
    disco::gravar_atomico(&p, texto, disco::modo_de(&p, 0o600)).map_err(e)?;
    Ok(p)
}
