//! Tokenização, consulta FTS e trechos. Porte das funções de texto de `scripts/xmem.py`.

use indexmap::IndexMap;
use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

pub const STOP: &str = "a o as os um uma uns umas de do da dos das em no na nos nas por para com sem sob sobre entre ate
que se ao aos e ou mas como mais menos muito muita ja nao sim ser foi sao era tem ter tinha isso isto este esta
esse essa aquele aquela seu sua seus suas ele ela eles elas lhe me te nos vos eu tu voce the of and to in is it
for on with as at by an be this that are was were from or not no but if then so we you they i do does did have
has had will would can could should may might also into than via per";

pub fn parada(w: &str) -> bool {
    STOP.split_whitespace().any(|s| s == w)
}

/// NFKD sem as marcas de combinação.
pub fn sem_acento(s: &str) -> String {
    s.nfkd().filter(|c| !is_combining_mark(*c)).collect()
}

/// Como `str.splitlines()` do Python.
pub fn linhas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut ini = 0;
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if matches!(c, '\n' | '\r' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            out.push(&s[ini..i]);
            ini = i + c.len_utf8();
            if c == '\r' && it.peek().is_some_and(|x| x.1 == '\n') {
                it.next();
                ini += 1;
            }
        }
    }
    if ini < s.len() {
        out.push(&s[ini..]);
    }
    out
}

pub fn tokens(texto: &str) -> Vec<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z0-9_]{2,}").unwrap());
    let t = sem_acento(&texto.to_lowercase());
    let mut out = Vec::new();
    for m in RE.find_iter(&t) {
        let w = m.as_str();
        if parada(w) || (w.len() < 3 && w.bytes().all(|c| c.is_ascii_digit())) {
            continue;
        }
        out.push(w.to_string());
        if w.len() > 5 {
            out.push(format!("~{}", &w[..5]));
        }
    }
    out
}

/// Frequência de termos, na ordem de primeira aparição.
pub fn tf(texto: &str) -> IndexMap<String, u32> {
    let mut m = IndexMap::new();
    for t in tokens(texto) {
        *m.entry(t).or_insert(0) += 1;
    }
    m
}

pub fn reduz_plural(w: &str) -> String {
    if w.chars().count() < 5 || !w.ends_with('s') || w.ends_with("ss") || w.ends_with("us") {
        return w.into();
    }
    for (suf, novo) in [("oes", "ao"), ("aes", "ao"), ("ais", "al"), ("eis", "el"), ("ois", "ol"), ("les", "l"), ("res", "r"), ("ns", "m")] {
        if let Some(base) = w.strip_suffix(suf) {
            return format!("{base}{novo}");
        }
    }
    if w.ends_with("is") { w.into() } else { w[..w.len() - 1].into() }
}

pub fn consulta_fts(consulta: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z0-9_]{2,}").unwrap());
    let t = sem_acento(&consulta.to_lowercase());
    let palavras: indexmap::IndexSet<&str> = RE.find_iter(&t).map(|m| m.as_str()).filter(|w| !parada(w)).collect();
    let mut termos = indexmap::IndexSet::new();
    for w in palavras {
        if !w.chars().all(char::is_alphabetic) {
            termos.insert(format!("\"{w}\""));
            continue;
        }
        let base = reduz_plural(w);
        if base.len() >= 6 {
            termos.insert(format!("\"{}\"*", &base[..5.max(base.len() - 3)]));
        } else {
            termos.insert(format!("\"{w}\""));
            if base.len() >= 3 && base != w {
                termos.insert(format!("\"{base}\""));
            }
        }
    }
    termos.into_iter().collect::<Vec<_>>().join(" OR ")
}

pub fn trecho(texto: &str, consulta: &str, n: usize) -> String {
    static MD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[`*_>#|]").unwrap());
    static ESP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
    static PAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z0-9]{3,}").unwrap());
    let limpo = ESP.replace_all(&MD.replace_all(texto, " "), " ").trim().to_string();
    let q = sem_acento(&consulta.to_lowercase());
    let baixo = sem_acento(&limpo.to_lowercase());
    let pos = PAL
        .find_iter(&q)
        .map(|m| m.as_str())
        .filter(|w| !parada(w))
        .filter_map(|w| baixo.find(w).map(|b| baixo[..b].chars().count()))
        .min()
        .unwrap_or(0);
    let total = limpo.chars().count();
    let ini = pos.saturating_sub(60);
    let s: String = limpo.chars().skip(ini).take(n).collect();
    format!("{}{s}{}", if ini > 0 { "…" } else { "" }, if total > ini + n { "…" } else { "" })
}

/// Cada seção `##`/`###` vira um trecho buscável; seção longa quebra em parágrafos.
pub fn partir_corpo(titulo: &str, corpo: &str) -> Vec<(String, String)> {
    static CAB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{2,3}\s+").unwrap());
    let mut partes: Vec<(String, String)> = Vec::new();
    let (mut cab, mut atual): (String, Vec<&str>) = ("Introdução".into(), Vec::new());
    for ln in linhas(corpo) {
        if CAB.is_match(ln) {
            if !atual.is_empty() {
                partes.push((cab, atual.join("\n").trim().to_string()));
            }
            cab = ln.trim_start_matches('#').trim().to_string();
            atual = Vec::new();
        } else {
            atual.push(ln);
        }
    }
    if !atual.is_empty() {
        partes.push((cab, atual.join("\n").trim().to_string()));
    }
    let n = partes.len();
    let mut out = Vec::new();
    for (cab, txt) in partes {
        let mut t: Vec<char> = txt.chars().collect();
        if t.len() < 40 && n > 1 {
            continue;
        }
        while t.len() > 2400 {
            let corte = (600..=1798).rev().find(|&i| t[i] == '\n' && t[i + 1] == '\n').unwrap_or(1800);
            let ini: String = t[..corte].iter().collect();
            out.push((cab.clone(), ini.trim().to_string()));
            let resto: String = t[corte..].iter().collect();
            t = resto.trim().chars().collect();
        }
        out.push((cab, t.into_iter().collect()));
    }
    if out.is_empty() {
        let c = corpo.trim();
        out.push(("Introdução".into(), if c.is_empty() { titulo.into() } else { c.into() }));
    }
    out
}
