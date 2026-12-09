//! Regras de pendência (decisão 011). Porte de `scripts/pend.py`: o que é tarefa, o que é ruído e o que ficou sem-sinal.

use crate::semana::parse_data;
use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

pub const SUPERADO_DIAS: i64 = 14;
pub const SIM_FECHA: f64 = 0.50;
pub const SIM_PROPOSTA: f64 = 0.35;
pub const CITADO: f64 = 0.60;
pub const NARRATIVO_MAX_PALAVRAS: usize = 6;

const STOP: &str = "para como mais sobre antes depois ainda esta este esse essa isso aqui sera serem fazer feito feita nesta nesse
desta deste usuario sessao itens item commit commits push fix feat merge branch main codigo arquivo arquivos pelo pela pelos pelas
entre quando onde pode podem deve devem tambem apenas somente depende dependem todos todas cada outro outra outros outras campo campos";

const NAO_INFINITIVO: &str = "qualquer colher mulher poder dever prazer taxer";

static NARRATIVO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(nenhum|nenhuma|nada|ainda nao|nao foi|nao foram|segue sem|continua sem|frontend nao|backend nao|/code-review nao|sem mudanca|nao rodado)\b").unwrap()
});
static RISCO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(pendentes?|pendencias?|bloquead[oa]s?|bloqueios?|expost[oa]s?|segredos?|secrets?|chaves?|tokens?|senhas?|credenciais|api.?key|service.?role|rotacion\w*|vazad[oa]s?|vazamentos?|ainda nao|futuro|roadmap|rfc|fase \d+)\b").unwrap()
});
static MARCADOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)#tarefa\b").unwrap());
static PALAVRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-z0-9_\-\.]{4,}").unwrap());
static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").unwrap());

pub type Tokens = BTreeSet<String>;

pub fn strip_acc(s: &str) -> String {
    s.nfd().filter(|c| get_general_category(*c) != GeneralCategory::NonspacingMark).collect()
}

/// Posições do marcador `#tarefa` que não vêm coladas em outra palavra.
fn marcadores(text: &str) -> Vec<(usize, usize)> {
    MARCADOR
        .find_iter(text)
        .filter(|m| text[..m.start()].chars().next_back().is_none_or(char::is_whitespace))
        .map(|m| (m.start(), m.end()))
        .collect()
}

fn troca_marcador(text: &str, por: &str) -> String {
    let (mut out, mut ini) = (String::new(), 0);
    for (a, b) in marcadores(text) {
        out.push_str(&text[ini..a]);
        out.push_str(por);
        ini = b;
    }
    out.push_str(&text[ini..]);
    out
}

pub fn marcada(text: &str) -> bool {
    !marcadores(text).is_empty()
}

pub fn limpa_marcador(text: &str) -> String {
    ESPACOS.replace_all(&troca_marcador(text, ""), " ").trim().to_string()
}

pub fn risco(text: &str) -> bool {
    RISCO.is_match(&strip_acc(&text.to_lowercase()))
}

pub fn tokens(text: &str) -> Tokens {
    let t = strip_acc(&troca_marcador(text, " ").to_lowercase()).replace('`', "");
    PALAVRA
        .find_iter(&t)
        .map(|m| m.as_str().trim_matches(['.', '-']))
        .filter(|w| w.len() >= 4 && !STOP.split_whitespace().any(|s| s == *w) && !w.bytes().all(|c| c.is_ascii_digit()))
        .map(String::from)
        .collect()
}

fn infinitivo(t: &str) -> bool {
    let w: String = t.chars().take_while(char::is_ascii_lowercase).collect();
    w.len() >= 5 && ["ar", "er", "ir", "or"].iter().any(|f| w.ends_with(f)) && !NAO_INFINITIVO.split(' ').any(|n| n == w)
}

/// "pergunta", "narrativo" ou "" (é tarefa). Só vale para devtrack.
pub fn ruido(text: &str, kind: &str) -> &'static str {
    if kind != "devtrack" || marcada(text) {
        return "";
    }
    let low = strip_acc(&text.to_lowercase());
    let t = low.trim_matches([' ', '*', '_', '`', '>', '-']);
    if t.ends_with('?') && !infinitivo(t) {
        return "pergunta";
    }
    let narrativo = NARRATIVO.find(t).is_some_and(|m| !(m.as_str() == "nada" && t[m.end()..].starts_with(" a ver")));
    if narrativo && t.split_whitespace().count() <= NARRATIVO_MAX_PALAVRAS {
        return "narrativo";
    }
    ""
}

struct Idf(HashMap<String, f64>);

impl Idf {
    fn novo<'a>(docs: impl Iterator<Item = &'a Tokens>) -> Self {
        let mut df: HashMap<&str, usize> = HashMap::new();
        let mut total = 0;
        for d in docs {
            total += 1;
            for w in d {
                *df.entry(w).or_default() += 1;
            }
        }
        let n = (total + 1) as f64;
        Idf(df.into_iter().map(|(w, v)| (w.to_string(), ((n + 1.0) / (v as f64 + 0.5)).ln())).collect())
    }

    fn peso<'a>(&self, ws: impl IntoIterator<Item = &'a String>) -> f64 {
        ws.into_iter().map(|w| self.0.get(w).copied().unwrap_or(0.0)).sum()
    }

    fn sim(&self, a: &Tokens, b: &Tokens) -> f64 {
        if a.intersection(b).count() < 2 {
            return 0.0;
        }
        self.peso(a.intersection(b)) / (self.peso(a) * self.peso(b) + 1e-9).sqrt()
    }
}

/// IDF sobre um conjunto de textos, para comparar redações do mesmo assunto.
pub struct Corpus(Idf);

impl Corpus {
    pub fn new<S: AsRef<str>>(textos: &[S]) -> Self {
        let toks: Vec<Tokens> = textos.iter().map(|t| tokens(t.as_ref())).collect();
        Corpus(Idf::novo(toks.iter()))
    }

    pub fn sim(&self, a: &Tokens, b: &Tokens) -> f64 {
        self.0.sim(a, b)
    }
}

#[derive(Clone, Debug)]
pub struct Caixa {
    pub text: String,
    pub checked: bool,
    pub data: String,
    pub rel: String,
    pub kind: String,
    pub line: i64,
}

fn prefixo(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// As caixas dos devtracks de um projeto em ordem cronológica, mais o IDF para comparar redações.
pub struct Projeto {
    dev: Vec<Caixa>,
    tok: Vec<Tokens>,
    vivos: Vec<Tokens>,
    idf: Idf,
    ultimo: Option<chrono::NaiveDate>,
}

impl Projeto {
    pub fn new<S: AsRef<str>>(todos: &[Caixa], ultimo_devtrack: &str, vivos: &[S]) -> Self {
        let mut dev: Vec<Caixa> = todos.iter().filter(|r| r.kind == "devtrack" && !r.data.is_empty()).cloned().collect();
        dev.sort_by(|a, b| (&a.data, &a.rel, a.line).cmp(&(&b.data, &b.rel, b.line)));
        let tok: Vec<Tokens> = dev.iter().map(|r| tokens(&r.text)).collect();
        let vivos: Vec<Tokens> = vivos.iter().map(|v| tokens(v.as_ref())).filter(|t| t.len() >= 2).collect();
        let idf = Idf::novo(tok.iter().chain(vivos.iter()));
        Projeto { dev, tok, vivos, idf, ultimo: parse_data(ultimo_devtrack) }
    }

    pub fn citado(&self, a: &Tokens) -> bool {
        if a.len() < 2 {
            return false;
        }
        let mut total = self.idf.peso(a);
        if total == 0.0 {
            total = 1e-9;
        }
        self.vivos.iter().any(|v| a.intersection(v).count() >= 2 && self.idf.peso(a.intersection(v)) / total >= CITADO)
    }

    /// (estado, evidência, semelhança). Estado: "feito", "repetido", "sem-sinal" ou "".
    pub fn classificar(&self, text: &str, data: &str, rel: &str) -> (&'static str, String, f64) {
        let a = tokens(text);
        if a.len() < 2 {
            return ("", String::new(), 0.0);
        }
        // pula as demais caixas da própria nota
        let depois = format!("{rel}\u{ffff}");
        let ini = self.dev.partition_point(|r| (r.data.as_str(), r.rel.as_str()) <= (data, depois.as_str()));
        let (mut chk, mut unc): ((f64, Option<&Caixa>), (f64, Option<&Caixa>)) = ((0.0, None), (0.0, None));
        for (r, t) in self.dev.iter().zip(&self.tok).skip(ini) {
            let s = self.idf.sim(&a, t);
            let melhor = if r.checked { &mut chk } else { &mut unc };
            if s > melhor.0 {
                *melhor = (s, Some(r));
            }
        }
        if let (s, Some(r)) = chk {
            if s >= SIM_FECHA {
                return ("feito", format!("marcado como feito em {}: {}", prefixo(&r.data, 10), prefixo(&r.text, 80)), s);
            }
        }
        if let (s, Some(r)) = unc {
            if s >= SIM_FECHA {
                return ("repetido", format!("reescrito em {}", prefixo(&r.data, 10)), s);
            }
        }
        let resto = chk.0.max(unc.0);
        if let (Some(d0), Some(ultimo)) = (parse_data(data), self.ultimo) {
            if (ultimo - d0).num_days() >= SUPERADO_DIAS {
                if marcada(text) {
                    return ("", "marcada como tarefa (#tarefa): o silêncio do projeto não a dá como sem sinal".into(), resto);
                }
                if risco(text) {
                    return ("", "cita risco aberto (pendente, bloqueado, exposto, segredo): não vira sem-sinal sozinho".into(), resto);
                }
                if self.citado(&a) {
                    return ("", "citado no estado vivo do projeto".into(), resto);
                }
                return ("sem-sinal", format!("o projeto seguiu até {ultimo} e o item não reapareceu"), 0.0);
            }
        }
        ("", String::new(), resto)
    }
}
