//! Leitura de uma nota: frontmatter e título. Um leitor só: YAML (1.2) e, se o YAML for inválido, o leitor simples.

use crate::texto::linhas;
use indexmap::IndexMap;
use regex::Regex;
use std::sync::LazyLock;
use yaml_rust2::{Yaml, YamlLoader};

#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Texto(String),
    Lista(Vec<Valor>),
    Mapa(IndexMap<String, Valor>),
    Logico(bool),
}

impl Valor {
    /// Forma de texto usada pelo índice (o `flat` do Python).
    pub fn plano(&self) -> String {
        match self {
            Valor::Texto(s) => s.clone(),
            Valor::Logico(b) => (if *b { "True" } else { "False" }).into(),
            Valor::Lista(v) => v.iter().map(Valor::plano).collect::<Vec<_>>().join(", "),
            Valor::Mapa(m) => m.iter().map(|(k, v)| format!("{k}: {}", v.plano())).collect::<Vec<_>>().join(", "),
        }
    }

    /// Vazio no sentido do Python (`""`, `[]`, `false`).
    pub fn vazio(&self) -> bool {
        match self {
            Valor::Texto(s) => s.is_empty() || s == "0",
            Valor::Logico(b) => !b,
            Valor::Lista(v) => v.is_empty(),
            Valor::Mapa(m) => m.is_empty(),
        }
    }
}

pub type Frontmatter = IndexMap<String, Valor>;

fn de_yaml(y: &Yaml) -> Valor {
    match y {
        Yaml::String(s) | Yaml::Real(s) => Valor::Texto(s.clone()),
        Yaml::Integer(i) => Valor::Texto(i.to_string()),
        Yaml::Boolean(b) => Valor::Logico(*b),
        Yaml::Array(a) => Valor::Lista(a.iter().map(de_yaml).collect()),
        Yaml::Hash(h) => Valor::Mapa(h.iter().map(|(k, v)| (de_yaml(k).plano(), de_yaml(v))).collect()),
        _ => Valor::Texto(String::new()),
    }
}

fn sem_comentario(v: &str) -> String {
    static COM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+#.*$").unwrap());
    let v = v.trim();
    if let Some(a) = v.chars().next().filter(|c| *c == '"' || *c == '\'') {
        if let Some(fim) = v[1..].find(a) {
            return v[..fim + 2].to_string();
        }
    }
    COM.replace(v, "").trim().to_string()
}

fn escalar(v: &str) -> Valor {
    let v = sem_comentario(v);
    let b = v.as_bytes();
    if b.len() >= 2 && b[0] == b[b.len() - 1] && (b[0] == b'"' || b[0] == b'\'') {
        return Valor::Texto(v[1..v.len() - 1].into());
    }
    match v.as_str() {
        "true" => Valor::Logico(true),
        "false" => Valor::Logico(false),
        _ => Valor::Texto(v),
    }
}

fn lista_inline(v: &str) -> Vec<Valor> {
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\s*"([^"]*)"|\s*'([^']*)'|([^,\[\]]+)"#).unwrap());
    ITEM.captures_iter(v)
        .filter_map(|c| c.get(1).or(c.get(2)).or(c.get(3)).map(|m| m.as_str().trim().to_string()))
        .filter(|s| !s.is_empty())
        .map(Valor::Texto)
        .collect()
}

pub fn frontmatter_simples(raw: &str) -> Frontmatter {
    let mut fm = Frontmatter::new();
    let mut atual: Option<String> = None;
    for ln in linhas(raw) {
        if ln.trim().is_empty() || ln.trim_start().starts_with('#') {
            continue;
        }
        if !ln.starts_with([' ', '\t', '-']) {
            let Some((k, v)) = ln.split_once(':') else {
                atual = None;
                continue;
            };
            let (k, v) = (k.trim().to_string(), sem_comentario(v));
            atual = None;
            if v.is_empty() {
                fm.insert(k.clone(), Valor::Texto(String::new()));
                atual = Some(k);
            } else if v.starts_with('[') && v.ends_with(']') {
                fm.insert(k, Valor::Lista(lista_inline(&v)));
            } else {
                fm.insert(k, escalar(&v));
            }
            continue;
        }
        let Some(a) = &atual else { continue };
        let item = ln.trim();
        let slot = fm.get_mut(a).unwrap();
        if let Some(resto) = item.strip_prefix("- ") {
            if !matches!(slot, Valor::Lista(_)) {
                *slot = Valor::Lista(Vec::new());
            }
            if let Valor::Lista(l) = slot {
                l.push(escalar(resto));
            }
        } else {
            let vazio = matches!(slot, Valor::Texto(s) if s.is_empty());
            if (item.contains(':') && vazio) || matches!(slot, Valor::Mapa(_)) {
                if !matches!(slot, Valor::Mapa(_)) {
                    *slot = Valor::Mapa(IndexMap::new());
                }
                if let (Valor::Mapa(m), Some((k, v))) = (slot, item.split_once(':')) {
                    m.insert(k.trim().into(), escalar(v));
                }
            }
        }
    }
    fm
}

/// (frontmatter, corpo). O texto já deve estar com fim de linha `\n`.
pub fn ler(texto: &str) -> (Frontmatter, &str) {
    static FM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---\r?\n?").unwrap());
    let Some(c) = FM.captures(texto) else { return (Frontmatter::new(), texto) };
    let raw = c.get(1).unwrap().as_str();
    let mut fm = match YamlLoader::load_from_str(raw).ok().and_then(|mut d| if d.is_empty() { None } else { Some(d.swap_remove(0)) }) {
        Some(Yaml::Hash(h)) => h.iter().map(|(k, v)| (de_yaml(k).plano(), de_yaml(v))).collect(),
        _ => Frontmatter::new(),
    };
    if fm.is_empty() {
        fm = frontmatter_simples(raw);
    }
    (fm, &texto[c.get(0).unwrap().end()..])
}

pub fn primeiro_h1(corpo: &str) -> Option<String> {
    linhas(corpo).into_iter().take(40).find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
}

pub fn numero_da_nota(rel: &str) -> Option<u64> {
    static N: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)\b").unwrap());
    let nome = rel.rsplit('/').next().unwrap_or(rel);
    N.captures(nome).and_then(|c| c[1].parse().ok())
}

pub fn numeros_citados(valor: &str) -> std::collections::BTreeSet<u64> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]*\]\]").unwrap());
    static N: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{1,4}\b").unwrap());
    N.find_iter(&LINK.replace_all(valor, "")).filter_map(|m| m.as_str().parse().ok()).collect()
}

/// Lê como o modo texto do Python: UTF-8 inválido é descartado e CRLF/CR viram LF.
pub fn ler_arquivo(p: &std::path::Path) -> std::io::Result<String> {
    let b = std::fs::read(p)?;
    let mut s = String::with_capacity(b.len());
    for pedaco in b.utf8_chunks() {
        s.push_str(pedaco.valid());
    }
    Ok(if s.contains('\r') { s.replace("\r\n", "\n").replace('\r', "\n") } else { s })
}
