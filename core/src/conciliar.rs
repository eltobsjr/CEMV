//! Conciliação (decisão 011): confronta as pendências abertas com o git e propõe o que fechar. Porte de `reconcile.py`.
//! Só o nível A pode ser aplicado, e só quando o dono confirma.

use crate::indice::Ambiente;
use crate::nota;
use crate::pend::{self, Corpus};
use crate::quadro::{self, s};
use crate::repos::Repo;
use regex::Regex;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::LazyLock;

const MAX_ARQUIVOS: usize = 150;
const NOTAS_COM_HASH: &str = "'devtrack','estado','prioridade','feature','decisao','rfc','postmortem','analise','release','nota'";

static ARQUIVO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"`([\w.\-/\[\]]+\.(?:java|ts|tsx|js|py|scss|css|html|xml|cfg|json5?|sql|ya?ml|md|png|sh|dart|kt))`").unwrap()
});

/// Hashes (7 a 12 hex) soltos no texto, que misturam letras e números.
fn hashes(texto: &str) -> Vec<&str> {
    static HEXA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9a-f]{7,}").unwrap());
    let cola = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    HEXA.find_iter(texto).filter(|m| {
        m.len() <= 12
            && !texto[..m.start()].chars().next_back().is_some_and(|c| cola(c) || c == '/' || c == '.')
            && !texto[m.end()..].chars().next().is_some_and(cola)
    }).map(|m| m.as_str()).filter(|h| h.bytes().any(|b| b.is_ascii_digit()) && h.bytes().any(|b| b.is_ascii_alphabetic())).collect()
}

fn git(repo: &PathBuf, args: &[&str], entrada: Option<&str>) -> String {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(if entrada.is_some() { Stdio::piped() } else { Stdio::null() });
    let Ok(mut p) = cmd.spawn() else { return String::new() };
    if let (Some(t), Some(mut w)) = (entrada, p.stdin.take()) {
        let t = t.to_string();
        std::thread::spawn(move || w.write_all(t.as_bytes()));
    }
    p.wait_with_output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// {hash: repositório onde existe}
fn existentes(repos: &[&Repo], hs: &[String]) -> HashMap<String, PathBuf> {
    let mut achados = HashMap::new();
    let mut faltam: Vec<String> = hs.to_vec();
    for r in repos {
        if faltam.is_empty() {
            break;
        }
        let entrada = faltam.iter().map(|h| format!("{h}^{{commit}}")).collect::<Vec<_>>().join("\n") + "\n";
        let out = git(&r.caminho, &["cat-file", "--batch-check"], Some(&entrada));
        let mut resto = Vec::new();
        for (h, ln) in faltam.iter().zip(out.lines()) {
            if ln.ends_with(" commit") || ln.contains(" commit ") {
                achados.insert(h.clone(), r.caminho.clone());
            } else {
                resto.push(h.clone());
            }
        }
        faltam = resto;
    }
    achados
}

struct Commit {
    hash: String,
    data: String,
    autor: String,
    assunto: String,
    arquivos: HashSet<String>,
    caminhos: HashSet<String>,
    repo: String,
}

fn base(p: &str) -> String {
    p.rsplit('/').next().unwrap_or(p).into()
}

fn commits(repo: &PathBuf, desde: &str) -> Vec<Commit> {
    let r = git(repo, &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"], None);
    let referencia = if r.trim().is_empty() { "HEAD" } else { r.trim() };
    let out = git(repo, &["log", referencia, "--no-merges", &format!("--since={desde}"), "--name-only", "--format=@@%h|%ad|%an|%s", "--date=short"], None);
    let nome = repo.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut cs: Vec<Commit> = Vec::new();
    for ln in out.lines() {
        if let Some(cab) = ln.strip_prefix("@@") {
            let mut p = cab.splitn(4, '|');
            let mut prox = || p.next().unwrap_or("").to_string();
            cs.push(Commit { hash: prox(), data: prox(), autor: prox(), assunto: prox(), arquivos: HashSet::new(), caminhos: HashSet::new(), repo: nome.clone() });
        } else if let (false, Some(c)) = (ln.trim().is_empty(), cs.last_mut()) {
            c.arquivos.insert(base(ln.trim()));
            c.caminhos.insert(ln.trim().into());
        }
    }
    cs
}

pub fn hashes_inexistentes(c: &Connection, projeto: &str, repos: &[&Repo]) -> Result<Vec<(String, String)>, String> {
    let mut st = c.prepare(&format!("select path, rel from notes where project=? and kind in ({NOTAS_COM_HASH})")).map_err(|e| e.to_string())?;
    let notas = st.query_map([projeto], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mut achados: indexmap::IndexMap<String, String> = indexmap::IndexMap::new();
    for (path, rel) in notas {
        let Ok(t) = nota::ler_arquivo(path.as_ref()) else { continue };
        for h in hashes(&t) {
            achados.entry(h.into()).or_insert_with(|| rel.clone());
        }
    }
    let ok = existentes(repos, &achados.keys().cloned().collect::<Vec<_>>());
    let mut v: Vec<(String, String)> = achados.into_iter().filter(|(h, _)| !ok.contains_key(h)).collect();
    v.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(v)
}

fn arredondar(x: f64) -> f64 {
    format!("{x:.2}").parse().unwrap_or(x)
}

pub fn propor(a: &Ambiente, c: &Connection, projeto: &str, repos: &[&Repo], desde: Option<&str>) -> Result<Vec<Value>, String> {
    let mut cards = quadro::montar(a, c, Some(projeto), None, true)?;
    cards.retain(|k| !["feito", "descartado"].contains(&s(k, "status")) && !["pergunta", "narrativo"].contains(&s(k, "oculto")));
    if cards.is_empty() {
        return Ok(vec![]);
    }
    let data_de = |k: &quadro::Cartao| -> String { k["origem"]["data"].as_str().unwrap_or("").chars().take(10).collect() };
    let desde = desde.map(String::from).unwrap_or_else(|| {
        cards.iter().map(|k| Some(data_de(k)).filter(|d| !d.is_empty()).unwrap_or_else(|| "9999".into())).min().unwrap()
    });
    let cs: Vec<Commit> = repos.iter().flat_map(|r| commits(&r.caminho, &desde)).collect();
    let textos: Vec<&str> = cards.iter().map(|k| s(k, "titulo")).chain(cs.iter().map(|c| c.assunto.as_str())).collect();
    let corpus = Corpus::new(&textos);
    let toc: Vec<pend::Tokens> = cs.iter().map(|c| pend::tokens(&c.assunto)).collect();
    let mut por_arquivo: HashMap<&str, Vec<&Commit>> = HashMap::new();
    for cm in cs.iter().filter(|c| c.arquivos.len() <= MAX_ARQUIVOS) {
        for f in &cm.arquivos {
            por_arquivo.entry(f).or_default().push(cm);
        }
    }
    let citados: Vec<String> = cards.iter().flat_map(|k| hashes(s(k, "titulo"))).map(String::from).collect::<BTreeSet<_>>().into_iter().collect();
    let existem = existentes(repos, &citados);
    let corta = |t: &str| t.chars().take(90).collect::<String>();
    let mut props: Vec<Value> = Vec::new();
    for k in &cards {
        let data = data_de(k);
        let toq = pend::tokens(s(k, "titulo"));
        let mut ev: Vec<Value> = Vec::new();
        for h in hashes(s(k, "titulo")) {
            if let Some(r) = existem.get(h) {
                ev.push(json!({"nivel": "A", "tipo": "hash citado existe", "hash": h, "repo": r.file_name().unwrap_or_default().to_string_lossy()}));
            }
        }
        for (cm, t) in cs.iter().zip(&toc) {
            if cm.data < data {
                continue;
            }
            let sim = corpus.sim(&toq, t);
            let (nivel, tipo) = if sim >= pend::SIM_FECHA && toq.intersection(t).count() >= 3 {
                ("A", "commit descreve o mesmo assunto")
            } else if sim >= pend::SIM_PROPOSTA {
                ("B", "commit parece tratar do assunto")
            } else {
                continue;
            };
            ev.push(json!({"nivel": nivel, "tipo": tipo, "hash": cm.hash, "data": cm.data, "assunto": corta(&cm.assunto), "repo": cm.repo, "semelhanca": arredondar(sim)}));
        }
        for m in ARQUIVO.captures_iter(s(k, "titulo")) {
            let f = &m[1];
            let sufixo = format!("/{}", f.trim_start_matches(['.', '/']));
            let primeiro = por_arquivo.get(base(f).as_str()).into_iter().flatten()
                .filter(|c| c.data >= data && (!f.contains('/') || c.caminhos.iter().any(|p| p == f || p.ends_with(&sufixo))))
                .min_by(|a, b| a.data.cmp(&b.data));
            if let Some(cm) = primeiro {
                ev.push(json!({"nivel": "C", "tipo": "arquivo citado foi alterado", "arquivo": base(f), "hash": cm.hash, "data": cm.data, "assunto": corta(&cm.assunto), "repo": cm.repo}));
            }
        }
        if ev.is_empty() {
            continue;
        }
        let g = |e: &Value, c: &str| e[c].as_str().unwrap_or("").to_string();
        let nivel = ev.iter().map(|e| g(e, "nivel")).min().unwrap();
        let ab: HashSet<String> = ev.iter().filter(|e| g(e, "nivel") != "C").map(|e| g(e, "hash")).collect();
        let mesmo_commit = ev.iter().any(|e| g(e, "nivel") == "C" && ab.contains(&g(e, "hash")));
        let resp = s(k, "responsavel").trim().to_lowercase();
        let autor = cs.iter().find(|c| !resp.is_empty() && c.data >= data && c.autor.to_lowercase().contains(&resp));
        if let Some(cm) = autor {
            ev.push(json!({"nivel": "C", "tipo": "o autor do commit é o responsável do cartão", "hash": cm.hash, "data": cm.data, "assunto": "", "repo": cm.repo}));
        }
        let conv = mesmo_commit || autor.is_some_and(|a| ev.iter().any(|e| g(e, "nivel") != "C" && cs.iter().any(|c| c.hash == g(e, "hash") && c.hash == a.hash)));
        ev.sort_by(|a, b| g(a, "nivel").cmp(&g(b, "nivel")).then(b["semelhanca"].as_f64().unwrap_or(0.0).total_cmp(&a["semelhanca"].as_f64().unwrap_or(0.0))));
        ev.truncate(3);
        props.push(json!({"id": s(k, "id"), "titulo": s(k, "titulo"), "nivel": nivel, "convergem": conv, "evidencias": ev, "oculto": s(k, "oculto"), "data": data}));
    }
    props.sort_by_key(|p| (p["nivel"].as_str().unwrap_or("").to_string(), !p["convergem"].as_bool().unwrap_or(false), p["data"].as_str().unwrap_or("").to_string()));
    Ok(props)
}
