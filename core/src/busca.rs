//! Busca híbrida (vetor lexical + FTS5, fundidos por RRF) e a política de visibilidade. Porte de `scripts/xmem.py`.

use crate::indice::env;
use crate::texto;
use chrono::{Local, NaiveDate};
use indexmap::IndexMap;
use regex::Regex;
use rusqlite::{params_from_iter, Connection, Result};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

const RRF_K: f64 = 60.0;
const W_SEM: f64 = 0.6;
const ATEMPORAIS: &[&str] = &["decisao", "padrao", "aprendizado", "postmortem", "rfc", "memory", "claude-md"];
const BONUS: &[(&str, f64)] = &[("padrao", 1.35), ("decisao", 1.25), ("postmortem", 1.25), ("memory", 1.2), ("aprendizado", 1.25),
    ("rfc", 1.1), ("estado", 0.6), ("commit", 0.5), ("claude-md", 0.8)];

#[derive(Clone, Debug, Default)]
pub struct Linha {
    pub id: i64,
    pub project: String,
    pub vault: String,
    pub path: String,
    pub rel: String,
    pub kind: String,
    pub title: String,
    pub tipo: String,
    pub data: String,
    pub status: String,
    pub sens: String,
    pub policy: String,
    pub inactive: bool,
    pub heading: String,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct Achado {
    pub score: f64,
    pub cos: Option<f64>,
    pub cover: f64,
    /// Similaridade por significado, quando há modelo e o trecho passou do limiar.
    pub sim: Option<f32>,
    pub row: Linha,
    pub consulta: Option<String>,
}

#[derive(Default, Clone)]
pub struct Filtro {
    pub projeto: Option<String>,
    pub menos_projeto: Option<String>,
    pub kinds: Option<Vec<String>>,
    pub tipo: Option<String>,
    pub desde: Option<String>,
    pub com_inativas: bool,
    pub sem_bonus: bool,
    pub cobertura_minima: f64,
    /// Projeto de quem lê. Nota restrita de outro projeto só casa pelo título (ausente = restringe tudo).
    pub leitor: Option<String>,
    /// Consulta do próprio dono, ou coleção já filtrada por autorização.
    pub sem_politica: bool,
    /// Caminhos sensíveis a tempo (hook de sessão) não carregam o modelo.
    pub sem_vetores: bool,
}

/// Cobertura de termos a partir da qual a busca por palavras é evidência.
pub const COBERTURA_SUFICIENTE: f64 = 0.6;
const PESO_SIG: f64 = 1.0;
const GANHO_SIG: f64 = 0.5;

impl Achado {
    /// Há base para responder com este resultado?
    pub fn suficiente(&self) -> bool {
        self.cover >= COBERTURA_SUFICIENTE
            || self.sim.is_some_and(|s| crate::vetores::modelo().is_some_and(|m| s >= m.config.evidencia))
    }
}

/// `30d`, `2w`, `3m`, `1y` viram data ISO; outro texto passa como está.
pub fn desde(s: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)([dwmy])").unwrap());
    match RE.captures(s) {
        Some(c) => {
            let n: i64 = c[1].parse().unwrap_or(0);
            let d = match &c[2] { "d" => 1, "w" => 7, "m" => 30, _ => 365 };
            (Local::now().date_naive() - chrono::Duration::days(d * n)).to_string()
        }
        None => s.into(),
    }
}

fn fator_idade(r: &Linha, hoje: NaiveDate) -> f64 {
    let metade: f64 = env("IDADE_METADE_DIAS").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if metade <= 0.0 || ATEMPORAIS.contains(&r.kind.as_str()) {
        return 1.0;
    }
    match crate::semana::parse_data(&r.data) {
        Some(d) => 0.6 + 0.4 * 0.5f64.powf((hoje - d).num_days().max(0) as f64 / metade),
        None => 1.0,
    }
}

fn interrogacoes(n: usize) -> String {
    vec!["?"; n].join(",")
}

/// Busca por palavras; o modelo só entra (e só é carregado) quando ela não traz evidência suficiente.
pub fn hibrida(c: &Connection, consulta: &str, k: usize, f: &Filtro) -> Result<Vec<Achado>> {
    let lexical = rodar(c, consulta, k, f, None)?;
    if f.sem_vetores || lexical.first().is_some_and(|h| responde_por_palavras(consulta, &h.row)) {
        return Ok(lexical);
    }
    let Some(m) = crate::vetores::modelo() else { return Ok(lexical) };
    if let Err(e) = crate::vetores::sincronizar(c) {
        eprintln!("cemv: vetores incompletos ({e}); usando os que existem");
    }
    rodar(c, consulta, k, f, Some(m))
}

/// O trecho tem a maioria de TODAS as palavras da pergunta? A cobertura do resultado não serve aqui:
/// ela ignora palavra que o índice desconhece, justamente o caso da paráfrase.
fn responde_por_palavras(consulta: &str, r: &Linha) -> bool {
    let pedidas: Vec<String> = texto::tf(consulta).into_keys().filter(|t| !t.starts_with('~')).collect();
    let tem: HashSet<String> = texto::tokens(&format!("{} {} {}", r.heading, r.text, r.title)).into_iter().collect();
    !pedidas.is_empty() && pedidas.iter().filter(|t| tem.contains(*t)).count() as f64 >= COBERTURA_SUFICIENTE * pedidas.len() as f64
}

fn rodar(c: &Connection, consulta: &str, k: usize, f: &Filtro, modelo: Option<&crate::vetores::Modelo>) -> Result<Vec<Achado>> {
    static ENFASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Z]{2,6}\b|\b\w+[_\-.]\w+\b|\b[a-z]+[A-Z]\w*\b").unwrap());
    let qtf = texto::tf(consulta);
    if qtf.is_empty() {
        return Ok(Vec::new());
    }
    // A autorização vale ANTES da recuperação: o corpo restrito não seleciona nem pontua.
    let aberto = "(?1 or coalesce(n.policy,'')='completo' or n.project=?2)";
    let leitor = f.leitor.as_deref().unwrap_or("");
    // Termo que só existe em corpo restrito não pode pesar na cobertura dos resultados abertos.
    let conhecidos: HashSet<String> = c.prepare(&format!(
        "select distinct p.term from post p join chunks ch on ch.id=p.chunk_id join notes n on n.id=ch.note_id \
         where {aberto} and p.term in (select value from json_each(?3))"))?
        .query_map(rusqlite::params![f.sem_politica, leitor, serde_json::json!(qtf.keys().collect::<Vec<_>>()).to_string()], |r| r.get(0))?
        .collect::<Result<_>>()?;
    let mut restritas: Vec<(i64, String)> = Vec::new();
    if !f.sem_politica {
        let mut st = c.prepare("select min(ch.id), coalesce(n.title,'') from notes n join chunks ch on ch.note_id=n.id \
            where coalesce(n.policy,'') not in ('completo','nenhum') and n.project!=?1 group by n.id")?;
        restritas = st.query_map([leitor], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
    }
    let titulos: HashMap<i64, HashSet<String>> = restritas.iter()
        .map(|(id, t)| (*id, texto::tokens(t).into_iter().collect())).collect();
    let mut idf: HashMap<String, f64> = c.prepare(&format!("select term,v from idf where term in ({})", interrogacoes(qtf.len())))?
        .query_map(params_from_iter(qtf.keys()), |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
    idf.retain(|termo, _| conhecidos.contains(termo));
    let mut qv: IndexMap<&str, f64> = qtf.iter().filter_map(|(t, n)| idf.get(t).map(|v| (t.as_str(), (1.0 + (*n as f64).ln()) * v))).collect();
    // siglas e identificadores técnicos costumam ser o ponto da pergunta
    let enfase: HashSet<String> = ENFASE.find_iter(consulta)
        .flat_map(|m| m.as_str().split(['_', '-', '.']).map(|p| texto::sem_acento(&p.to_lowercase())).collect::<Vec<_>>()).collect();
    for (t, v) in qv.iter_mut() {
        if enfase.contains(*t) {
            *v *= 1.6;
        }
    }
    let mut norma = qv.values().map(|v| v * v).sum::<f64>().sqrt();
    if norma == 0.0 {
        norma = 1.0;
    }
    let wq: IndexMap<&str, f64> = qtf.keys().filter(|t| !t.starts_with('~'))
        // um título restrito pode não estar no índice de termos: vale peso neutro
        .filter_map(|t| idf.get(t).copied().or_else(|| titulos.values().any(|x| x.contains(t.as_str())).then_some(1.0))
            .map(|v| (t.as_str(), v * if enfase.contains(t) { 1.6 } else { 1.0 }))).collect();
    let limite = (k * 12) as i64;
    let mut notas: IndexMap<i64, f64> = IndexMap::new();
    let mut cos = HashMap::new();
    if !qv.is_empty() {
        c.execute("create temp table if not exists q(term text, w real)", [])?;
        c.execute("delete from q", [])?;
        let mut ins = c.prepare("insert into q values(?,?)")?;
        for (t, v) in &qv {
            ins.execute(rusqlite::params![t, v / norma])?;
        }
        let sem: Vec<(i64, f64)> = c.prepare(&format!("select p.chunk_id as id, sum(p.w*q.w) as s from post p join q on q.term=p.term \
            join chunks ch on ch.id=p.chunk_id join notes n on n.id=ch.note_id where {aberto} group by p.chunk_id order by s desc limit ?3"))?
            .query_map(rusqlite::params![f.sem_politica, leitor, limite], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_>>()?;
        for (pos, (id, s)) in sem.into_iter().enumerate() {
            cos.insert(id, s);
            *notas.entry(id).or_insert(0.0) += W_SEM / (RRF_K + pos as f64) + W_SEM * s * 0.1;
        }
    }
    let q = texto::consulta_fts(consulta);
    if !q.is_empty() {
        // duas listas: o BM25 do que é aberto não conta o restrito, que só entra para quem pode lê-lo
        for tabela in ["chunks_fts", "chunks_fts_r"] {
            let sql = format!("select {tabela}.rowid from {tabela} join chunks ch on ch.id={tabela}.rowid join notes n on n.id=ch.note_id \
                where {tabela} match ?3 and {aberto} order by bm25({tabela}, 1.0, 1.5, 1.2) limit ?4");
            let kw: Vec<i64> = c.prepare(&sql)
                .and_then(|mut st| st.query_map(rusqlite::params![f.sem_politica, leitor, q, limite], |r| r.get(0))?.collect()).unwrap_or_default();
            for (pos, id) in kw.into_iter().enumerate() {
                *notas.entry(id).or_insert(0.0) += (1.0 - W_SEM) / (RRF_K + pos as f64);
            }
        }
    }
    // Significado: mesma regra de visibilidade, somada depois da penalidade por falta de palavras.
    let mut por_sentido: HashMap<i64, (f32, f64)> = HashMap::new();
    if let Some(m) = modelo {
        let perto = crate::vetores::semelhantes(c, m, consulta, aberto, f.sem_politica, leitor, k * 12);
        for (pos, (id, sim)) in perto.into_iter().filter(|x| x.1 >= m.config.limiar).enumerate() {
            por_sentido.insert(id, (sim, PESO_SIG / (RRF_K + pos as f64) + GANHO_SIG * f64::from(sim - m.config.limiar)));
            notas.entry(id).or_insert(0.0);
        }
    }
    // Restritas entram só pelos termos do título, ordenadas pela parte do título que casou.
    let mut por_titulo: Vec<(i64, f64)> = titulos.iter()
        .map(|(id, t)| (*id, wq.iter().filter(|(termo, _)| t.contains(**termo)).map(|(_, w)| *w).sum::<f64>()))
        .filter(|x| x.1 > 0.0).collect();
    por_titulo.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    por_titulo.truncate(limite as usize);
    for (pos, (id, _)) in por_titulo.into_iter().enumerate() {
        *notas.entry(id).or_insert(0.0) += 1.0 / (RRF_K + pos as f64);
    }
    if notas.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = notas.keys().copied().collect();
    let mut meta = HashMap::new();
    for parte in ids.chunks(500) {
        let sql = format!("select ch.id, ch.heading, ch.text, n.id, n.project, n.vault, n.path, n.rel, n.kind, n.title, n.tipo, n.data, n.status, n.sens, n.policy, n.inactive from chunks ch join notes n on n.id=ch.note_id where ch.id in ({})", interrogacoes(parte.len()));
        let mut st = c.prepare(&sql)?;
        let mut rows = st.query(params_from_iter(parte))?;
        while let Some(r) = rows.next()? {
            let s = |i| -> Result<String> { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) };
            meta.insert(r.get::<_, i64>(0)?, Linha { heading: s(1)?, text: s(2)?, id: r.get(3)?, project: s(4)?, vault: s(5)?, path: s(6)?,
                rel: s(7)?, kind: s(8)?, title: s(9)?, tipo: s(10)?, data: s(11)?, status: s(12)?, sens: s(13)?, policy: s(14)?, inactive: r.get::<_, i64>(15)? != 0 });
        }
    }
    let hoje = Local::now().date_naive();
    let total_wq: f64 = wq.values().sum();
    let mut melhor: IndexMap<i64, Achado> = IndexMap::new();
    for (cid, mut sc) in notas {
        let Some(r) = meta.get(&cid) else { continue };
        if f.projeto.as_ref().is_some_and(|p| &r.project != p)
            || f.menos_projeto.as_ref().is_some_and(|p| &r.project == p)
            || f.kinds.as_ref().is_some_and(|ks| !ks.contains(&r.kind) && !ks.contains(&r.tipo))
            || f.tipo.as_ref().is_some_and(|t| &r.tipo != t)
            || f.desde.as_ref().is_some_and(|d| r.data < *d)
            || (r.inactive && !f.com_inativas)
        {
            continue;
        }
        // Daqui em diante, de nota restrita só existe o título: nem a saída tem o corpo.
        let restrita;
        let r = if titulos.contains_key(&cid) {
            restrita = Linha {
                id: r.id, project: r.project.clone(), title: r.title.clone(),
                rel: format!("titulo-{}", r.id), policy: r.policy.clone(),
                inactive: r.inactive, ..Default::default()
            };
            &restrita
        } else {
            r
        };
        // sem palavra conhecida, um achado só por significado não cobre nada
        let mut cover = if wq.is_empty() && por_sentido.contains_key(&cid) { 0.0 } else { 1.0 };
        if !wq.is_empty() {
            let tem: HashSet<String> = texto::tokens(&format!("{} {} {}", r.heading, r.text, r.title)).into_iter().filter(|t| !t.starts_with('~')).collect();
            cover = wq.iter().filter(|(t, _)| tem.contains(**t)).map(|(_, w)| *w).sum::<f64>() / total_wq;
            sc *= 0.2 + 0.8 * cover.powf(1.5);
            if cover < f.cobertura_minima && !por_sentido.contains_key(&cid) {
                continue;
            }
        }
        if !f.sem_bonus {
            let b = |k: &str| BONUS.iter().find(|x| x.0 == k).map(|x| x.1);
            let kb = b(&r.kind).or_else(|| b(&r.tipo)).unwrap_or(1.0);
            sc *= 1.0 + (kb - 1.0) * cover;
        }
        let sentido = por_sentido.get(&cid);
        sc += sentido.map_or(0.0, |x| x.1);
        sc *= fator_idade(r, hoje);
        if melhor.get(&r.id).is_none_or(|a| sc > a.score) {
            melhor.insert(r.id, Achado { score: sc, cos: cos.get(&cid).copied(), cover, sim: sentido.map(|x| x.0), row: r.clone(), consulta: None });
        }
    }
    let mut out: Vec<Achado> = melhor.into_values().collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(k);
    Ok(out)
}

/// A consulta e as reformulações dela, fundidas por RRF no nível da nota.
pub fn hibrida_multi(c: &Connection, consultas: &[String], k: usize, f: &Filtro) -> Result<Vec<Achado>> {
    let qs: indexmap::IndexSet<&str> = consultas.iter().map(|x| x.trim()).filter(|x| !x.is_empty()).collect();
    if qs.len() <= 1 {
        return match qs.first() {
            Some(q) => hibrida(c, q, k, f),
            None => Ok(Vec::new()),
        };
    }
    let mut fundido: IndexMap<i64, f64> = IndexMap::new();
    let mut melhor: HashMap<i64, Achado> = HashMap::new();
    for q in &qs {
        for (pos, mut h) in hibrida(c, q, k * 2, f)?.into_iter().enumerate() {
            let id = h.row.id;
            *fundido.entry(id).or_insert(0.0) += 1.0 / (RRF_K + pos as f64);
            h.consulta = Some(q.to_string());
            if melhor.get(&id).is_none_or(|m| h.score > m.score) {
                melhor.insert(id, h);
            }
        }
    }
    let mut ord: Vec<(i64, f64)> = fundido.into_iter().collect();
    ord.sort_by(|a, b| b.1.total_cmp(&a.1));
    ord.truncate(k);
    Ok(ord.into_iter().map(|(id, sc)| Achado { score: sc, ..melhor[&id].clone() }).collect())
}

pub fn referencia(r: &Linha) -> String {
    format!("{}:{}", r.project, r.rel.strip_suffix(".md").unwrap_or(&r.rel))
}

/// Sensível só mostra título a outros projetos. Sem projeto detectado NÃO é licença para tudo: vale a política da nota.
pub fn visivel<'a>(r: &'a Linha, atual: Option<&str>, sem_politica: bool) -> &'a str {
    if sem_politica || atual == Some(r.project.as_str()) {
        "completo"
    } else if r.policy.is_empty() {
        "titulos"
    } else {
        &r.policy
    }
}

pub fn formatar(h: &Achado, consulta: &str, atual: Option<&str>, sem_politica: bool, inteiro: bool, n: usize) -> String {
    let r = &h.row;
    let cadeado = if r.sens == "alta" { " 🔒" } else { "" };
    let status = if r.status.is_empty() { String::new() } else { format!(", {}", r.status) };
    let cos = h.cos.map(|c| format!(" cos {c:.2}")).unwrap_or_default();
    let linha = format!("{n}. **{}**{cadeado}  `{}`  ({}, {}{status}) relev {:.1}{cos}", r.title, referencia(r), r.tipo, r.data, h.score * 1000.0);
    // qualquer política que não seja "completo" esconde o corpo (falha fechada)
    if visivel(r, atual, sem_politica) != "completo" {
        return linha + "\n   (conteúdo restrito: vault de sensibilidade alta; abra o arquivo só se o usuário pedir)";
    }
    let corpo = if inteiro { r.text.clone() } else { texto::trecho(&r.text, consulta, 240) };
    if !r.heading.is_empty() && r.heading != "Introdução" {
        format!("{linha}\n   › {}\n   {corpo}", r.heading.trim_end())
    } else {
        format!("{linha}\n   {corpo}")
    }
}

pub fn detectar_projeto(c: &Connection, cwd: &Path) -> Result<Option<String>> {
    let cwd = std::fs::canonicalize(cwd).unwrap_or_else(|_| cwd.into());
    let mut melhor: Option<(String, usize)> = None;
    let mut st = c.prepare("select distinct project, vault from notes")?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let v: String = r.get(1)?;
        let base = Path::new(&v).parent().map(Path::to_path_buf).unwrap_or_default();
        let n = base.as_os_str().len();
        if cwd.starts_with(&base) && melhor.as_ref().is_none_or(|m| n > m.1) {
            melhor = Some((r.get(0)?, n));
        }
    }
    Ok(melhor.map(|m| m.0))
}
