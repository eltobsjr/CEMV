//! Quadro kanban (decisões 009, 011 e 012): cartões DERIVADOS das caixas e dos critérios, mais as decisões do `quadro.md`.
//! Porte de `scripts/board.py`. Nada nas notas é apagado; toda gravação tem cópia fora do vault.
//! Os cartões são objetos JSON com os mesmos campos da versão Python.

use crate::busca::detectar_projeto;
use crate::disco;
use crate::indice::{self, ler_manifesto, Ambiente};
use crate::nota;
use crate::pend::{self, Caixa};
use crate::semana;
use crate::specs;
use crate::texto::{linhas, sem_acento};
use chrono::{Local, NaiveDate};
use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const COLUNAS: &[(&str, &str)] = &[("triagem", "Triagem"), ("a-fazer", "A fazer"), ("fazendo", "Fazendo"), ("bloqueado", "Bloqueado"),
    ("revisao", "Revisão"), ("feito", "Feito"), ("descartado", "Descartado")];
pub const PRIORIDADES: &[&str] = &["P0", "P1", "P2", "P3"];
pub const TRIAGEM_DIAS: i64 = 60;
const PARADO_DIAS: i64 = 14;
const CAPACIDADE: i64 = 7;
const BACKUP_MANTER: usize = 50;

pub type Erro = String;
pub type Cartao = Map<String, Value>;

fn e<T: std::fmt::Display>(x: T) -> Erro {
    x.to_string()
}

pub fn rotulo_coluna(c: &str) -> &str {
    COLUNAS.iter().find(|x| x.0 == c).map_or(c, |x| x.1)
}

fn posicao_coluna(c: &str) -> usize {
    COLUNAS.iter().position(|x| x.0 == c).unwrap_or(COLUNAS.len())
}

/// Texto de um campo do cartão ("" se ausente).
pub fn s<'a>(k: &'a Cartao, campo: &str) -> &'a str {
    k.get(campo).and_then(Value::as_str).unwrap_or("")
}

pub fn b(k: &Cartao, campo: &str) -> bool {
    k.get(campo).and_then(Value::as_bool).unwrap_or(false)
}

fn norm_col(nome: &str) -> Option<&'static str> {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").unwrap());
    let n = RE.replace_all(&sem_acento(&nome.to_lowercase()), "-").trim_matches('-').to_string();
    COLUNAS.iter().find(|x| x.0 == n).map(|x| x.0)
}

/// Texto normalizado de um cartão: a identidade dele.
pub fn norm_texto(t: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W+").unwrap());
    RE.replace_all(&sem_acento(&t.to_lowercase()), " ").trim().chars().take(120).collect()
}

fn sha1_hex(t: &str) -> String {
    Sha1::digest(t.as_bytes()).iter().map(|x| format!("{x:02x}")).collect()
}

pub fn id_cartao(projeto: &str, norm: &str) -> String {
    format!("c{}", &sha1_hex(&format!("{projeto}\0{norm}"))[..10])
}

/// Um id antigo (c + 6 hex) vale como prefixo do novo (c + 10 hex), se for único.
fn id_atual<'a>(cid: &str, candidatos: impl Iterator<Item = &'a String> + Clone) -> String {
    static ANTIGO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^c[0-9a-f]{6}$").unwrap());
    if !ANTIGO.is_match(cid) || candidatos.clone().any(|k| k == cid) {
        return cid.into();
    }
    let achados: Vec<&String> = candidatos.filter(|k| k.starts_with(cid)).collect();
    if achados.len() == 1 { achados[0].clone() } else { cid.into() }
}

fn idade(data: &str, hoje: NaiveDate) -> i64 {
    semana::parse_data(data).map_or(0, |d| (hoje - d).num_days())
}

pub fn vault_de(c: &Connection, projeto: &str) -> Option<PathBuf> {
    c.query_row("select min(vault) from notes where project=?", [projeto], |r| r.get::<_, Option<String>>(0)).ok().flatten().map(PathBuf::from)
}

/// `quadro:` do manifesto: derivado (padrão), manual ou off.
pub fn modo(c: &Connection, projeto: &str) -> String {
    vault_de(c, projeto).and_then(|v| ler_manifesto(&v).ok()).map_or_else(|| "derivado".into(), |m| m.quadro_modo)
}

type Linhas = Vec<(Caixa, String, String, String, String)>; // caixa, norm, projeto, sens, policy

fn caixas(c: &Connection, projeto: Option<&str>) -> Result<Linhas, Erro> {
    let sql = format!("select t.text,t.norm,t.checked,t.line,n.data,n.project,n.rel,n.kind,n.sens,n.policy from todos t join notes n on n.id=t.note_id{}",
        if projeto.is_some() { " where n.project=?1" } else { "" });
    let mut st = c.prepare(&sql).map_err(e)?;
    let mut rows = st.query(rusqlite::params_from_iter(projeto)).map_err(e)?;
    let mut out = Vec::new();
    while let Some(r) = rows.next().map_err(e)? {
        let t = |i| -> Result<String, Erro> { Ok(r.get::<_, Option<String>>(i).map_err(e)?.unwrap_or_default()) };
        let caixa = Caixa { text: t(0)?, checked: r.get::<_, i64>(2).map_err(e)? != 0, line: r.get(3).map_err(e)?, data: t(4)?, rel: t(6)?, kind: t(7)? };
        out.push((caixa, t(1)?, t(5)?, t(8)?, t(9)?));
    }
    Ok(out)
}

fn pares(c: &Connection, sql: &str) -> Result<Vec<(String, String, String)>, Erro> {
    let mut st = c.prepare(sql).map_err(e)?;
    let n = st.column_count();
    let r = st.query_map([], |r| {
        let g = |i: usize| -> rusqlite::Result<String> { if i < n { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) } else { Ok(String::new()) } };
        Ok((g(0)?, g(1)?, g(2)?))
    }).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    Ok(r)
}

fn cartao(v: Value) -> Cartao {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// Um cartão por (projeto, texto normalizado); vale a ocorrência mais recente.
fn derivar(a: &Ambiente, c: &Connection, projeto: Option<&str>, hoje: NaiveDate) -> Result<IndexMap<String, Cartao>, Erro> {
    static DATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d{4}-\d{2}-\d{2}").unwrap());
    let mut rows = caixas(c, projeto)?;
    let modos: HashMap<String, String> = rows.iter().map(|r| r.2.clone()).collect::<HashSet<_>>().into_iter().map(|p| { let m = modo(c, &p); (p, m) }).collect();
    rows.retain(|r| modos[&r.2] == "derivado");
    let mut grupos: IndexMap<(String, String), Vec<usize>> = IndexMap::new();
    let mut por_projeto: HashMap<&str, Vec<Caixa>> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        grupos.entry((r.2.clone(), r.1.clone())).or_default().push(i);
        por_projeto.entry(&r.2).or_default().push(r.0.clone());
    }
    let ultimo: HashMap<String, String> = pares(c, "select project, max(data) from notes where kind='devtrack' group by project")?.into_iter().map(|x| (x.0, x.1)).collect();
    let mut vivos: HashMap<String, Vec<String>> = HashMap::new();
    for (p, rel, txt) in pares(c, "select n.project, n.rel, ch.text from chunks ch join notes n on n.id=ch.note_id where (n.kind in ('estado','prioridade','memory','claude-md') or lower(n.rel) = 'estado.md') and n.inactive=0")? {
        if !rel.contains("_arquivo") && !rel.contains("_historico") {
            vivos.entry(p).or_default().extend(linhas(&txt).into_iter().filter(|l| l.trim().chars().count() >= 12).map(String::from));
        }
    }
    let mut analise: HashMap<String, pend::Projeto> = HashMap::new();
    let mut cards = IndexMap::new();
    for ((proj, norm), mut occ) in grupos {
        occ.sort_by(|&x, &y| (&rows[x].0.data, &rows[x].0.rel, rows[x].0.line).cmp(&(&rows[y].0.data, &rows[y].0.rel, rows[y].0.line)));
        let (ult, pri) = (&rows[*occ.last().unwrap()], &rows[occ[0]]);
        let u = &ult.0;
        let age = idade(&u.data, hoje);
        let cid = id_cartao(&proj, &norm);
        let mut col = if u.checked { "feito" } else if age > TRIAGEM_DIAS { "triagem" } else { "a-fazer" };
        let (mut oculto, mut evid, mut origem_status, mut feito_ev) = (String::new(), String::new(), "automatico", String::new());
        if !u.checked {
            oculto = pend::ruido(&u.text, &u.kind).into();
            if oculto.is_empty() && u.kind == "devtrack" {
                let an = analise.entry(proj.clone()).or_insert_with(|| {
                    pend::Projeto::new(&por_projeto[proj.as_str()], ultimo.get(&proj).map_or("", String::as_str), vivos.get(&proj).map_or(&[][..], Vec::as_slice))
                });
                let (estado, ev, _) = an.classificar(&u.text, &u.data, &u.rel);
                evid = ev;
                if estado == "feito" {
                    (col, origem_status) = ("feito", "evidencia");
                    feito_ev = DATA.find(&evid).map_or(String::new(), |m| m.as_str().into());
                } else if estado == "repetido" || estado == "sem-sinal" {
                    oculto = estado.into();
                }
            }
        }
        let dev = u.kind == "devtrack";
        let surgiu = semana::parse_data(&pri.0.data).filter(|_| dev).map(semana::semana_iso).unwrap_or_default();
        let feito_em = if !feito_ev.is_empty() { feito_ev } else if u.checked && dev { u.data.chars().take(10).collect() } else { String::new() };
        let k = json!({
            "id": cid, "titulo": pend::limpa_marcador(&u.text), "status": col, "prioridade": "", "tipo": if u.kind == "feature" { "criterio-feature" } else { "todo" },
            "projeto": proj, "origem": {"nota": u.rel, "linha": u.line, "data": u.data},
            "criado": pri.0.data, "atualizado": u.data, "idade_dias": age, "parado": !u.checked && age > PARADO_DIAS && dev,
            "bloqueado_por": [], "relacionadas": [], "etiquetas": [], "modo": "derivado", "responsavel": "", "prazo": "", "verificado": "",
            "marcada": pend::marcada(&u.text), "orfao": false, "status_origem": origem_status, "sens": ult.3, "policy": ult.4,
            "oculto": oculto, "evidencia": evid, "kind": u.kind, "surgiu": surgiu, "semana": "", "feito_em": feito_em,
        });
        cards.insert(cid, cartao(k));
    }
    cards.extend(derivar_criterios(a, c, projeto, hoje)?);
    Ok(cards)
}

fn derivar_criterios(a: &Ambiente, c: &Connection, projeto: Option<&str>, hoje: NaiveDate) -> Result<IndexMap<String, Cartao>, Erro> {
    let sql = format!("select project, vault, rel, data, sens, policy from notes where kind='feature'{}", if projeto.is_some() { " and project=?1" } else { "" });
    let mut st = c.prepare(&sql).map_err(e)?;
    let rows: Vec<[String; 6]> = st.query_map(rusqlite::params_from_iter(projeto), |r| {
        let g = |i| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) };
        Ok([g(0)?, g(1)?, g(2)?, g(3)?, g(4)?, g(5)?])
    }).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    let mut cards = IndexMap::new();
    let mut modos: HashMap<String, String> = HashMap::new();
    for [proj, vault, rel, data, sens, policy] in rows {
        if modos.entry(proj.clone()).or_insert_with(|| modo(c, &proj)) != "derivado" {
            continue;
        }
        let vault = PathBuf::from(vault);
        for sp in specs::situacao(a, &vault, Some(&vault.join(&rel))) {
            for cr in sp["criterios"].as_array().into_iter().flatten() {
                let t = |k: &str| cr[k].as_str().unwrap_or("").to_string();
                let (ca, sit) = (t("ca"), t("situacao"));
                let cid = id_cartao(&proj, &format!("spec {rel} {ca}").to_lowercase());
                let prova = &cr["prova"];
                let quando: String = prova["data"].as_str().unwrap_or("").chars().take(10).collect();
                let etiq: Vec<&str> = ["reconferir", "sem-prova"].iter().filter(|x| **x == sit).copied().collect();
                let feito = ["provado", "manual"].contains(&sit.as_str());
                let col = match sit.as_str() { "pendente" => "a-fazer", "em-progresso" => "fazendo", "reconferir" | "sem-prova" => "revisao", "descartado" => "descartado", _ => "feito" };
                let titulo: String = format!("{ca} {}", t("criterio")).chars().take(200).collect();
                let verificado = if prova["resultado"] == "passou" && (sit == "provado" || sit == "reconferir") {
                    let commit = prova["commit"].as_str().filter(|x| !x.is_empty()).map(|x| format!(" ({x})")).unwrap_or_default();
                    format!("spec verificar em {quando}{commit}")
                } else {
                    String::new()
                };
                let mudaram: Vec<&str> = cr["mudaram"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let evid = if !mudaram.is_empty() {
                    format!("mudou depois da prova: {}", mudaram.join(", "))
                } else if t("motivo") == "comando mudou" {
                    "o comando de verificação mudou depois da prova".into()
                } else {
                    String::new()
                };
                let atualizado = if quando.is_empty() { data.chars().take(10).collect() } else { quando.clone() };
                let k = json!({
                    "id": cid, "titulo": titulo, "status": col, "prioridade": "", "tipo": "criterio-spec", "projeto": proj,
                    "origem": {"nota": rel, "linha": cr["linha"], "data": data, "ca": ca, "spec": sp["titulo"]},
                    "criado": data, "atualizado": atualizado, "idade_dias": idade(&data, hoje),
                    "parado": false, "bloqueado_por": [], "relacionadas": [], "etiquetas": etiq, "modo": "derivado", "responsavel": "",
                    "prazo": "", "verificado": verificado, "marcada": false, "orfao": false, "status_origem": "criterio", "sens": sens, "policy": policy,
                    "oculto": "", "evidencia": evid, "reconferir": sit == "reconferir", "situacao": sit,
                    "kind": "feature", "surgiu": "", "semana": "", "feito_em": if feito { quando } else { String::new() },
                });
                cards.insert(cid, cartao(k));
            }
        }
    }
    Ok(cards)
}

/// Um cartão como está escrito no `quadro.md`.
#[derive(Clone, Default, Debug)]
pub struct Item {
    pub id: String,
    pub col: String,
    pub feito: bool,
    pub titulo: String,
    pub prioridade: String,
    pub etiquetas: Vec<String>,
    pub campos: IndexMap<String, String>,
    pub extras: Vec<String>,
}

static CARTAO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-\s*\[( |x|X)\]\s+(.*?)\s*$").unwrap());
static TITULO_COL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^##\s+(.+?)\s*$").unwrap());
static FM_QUADRO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---\r?\n").unwrap());

/// `#etiqueta` que não vem colada em outra palavra.
fn etiquetas_em(raw: &str) -> Vec<(usize, usize)> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#([\w-]+)").unwrap());
    TAG.find_iter(raw).filter(|m| raw[..m.start()].chars().next_back().is_none_or(char::is_whitespace)).map(|m| (m.start(), m.end())).collect()
}

pub fn ler_quadro(texto: &str) -> Vec<Item> {
    static CAMPO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s+([a-z][a-z0-9-]*)::\s*(.*)$").unwrap());
    static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s\^([A-Za-z0-9-]+)\s*$").unwrap());
    let corpo = FM_QUADRO.replace(texto, "");
    let mut out: Vec<Item> = Vec::new();
    let mut col: Option<&str> = None;
    for ln in linhas(&corpo) {
        if let Some(m) = TITULO_COL.captures(ln) {
            col = norm_col(&m[1]);
            continue;
        }
        let Some(atual) = col else { continue };
        if let Some(m) = CARTAO_RE.captures(ln) {
            let mut raw = m[2].to_string();
            let espacado = format!(" {raw}");
            let mut id = String::new();
            if let Some(c) = ID.captures(&espacado) {
                id = c[1].into();
                raw = espacado[..c.get(0).unwrap().start()].trim().to_string();
            }
            let spans = etiquetas_em(&raw);
            let tags: Vec<String> = spans.iter().map(|&(i, f)| raw[i + 1..f].to_string()).collect();
            let eh_prio = |t: &String| PRIORIDADES.contains(&t.to_uppercase().as_str());
            let prioridade = tags.iter().find(|t| eh_prio(t)).map(|t| t.to_uppercase()).unwrap_or_default();
            let mut titulo = raw.clone();
            for &(i, f) in spans.iter().rev() {
                titulo.replace_range(i..f, "");
            }
            out.push(Item { id, col: atual.into(), feito: &m[1] != " ", titulo: titulo.trim().into(), prioridade,
                etiquetas: tags.into_iter().filter(|t| !eh_prio(t)).collect(), ..Default::default() });
            continue;
        }
        let Some(ultimo) = out.last_mut() else { continue };
        if let Some(f) = CAMPO.captures(ln) {
            ultimo.campos.insert(f[1].into(), f[2].trim().into());
        } else if !ln.trim().is_empty() && ln.starts_with([' ', '\t']) {
            ultimo.extras.push(ln.trim_end().into());
        }
    }
    out
}

fn ler_decisoes(vault: &Path) -> Vec<Item> {
    nota::ler_arquivo(&vault.join("quadro.md")).map(|t| ler_quadro(&t)).unwrap_or_default()
}

/// (alerta em dias, capacidade por semana) do manifesto.
pub fn config(c: &Connection, projeto: &str) -> (i64, i64) {
    let m = vault_de(c, projeto).and_then(|v| ler_manifesto(&v).ok());
    let n = |t: Option<&String>, p: i64| t.filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())).and_then(|t| t.parse().ok()).unwrap_or(p);
    (n(m.as_ref().map(|m| &m.quadro_alerta), semana::ALERTA_DIAS), n(m.as_ref().map(|m| &m.quadro_capacidade), CAPACIDADE))
}

fn semana_de(t: &str) -> String {
    semana::parse_data(t).map(semana::semana_iso).unwrap_or_default()
}

fn anotar(c: &Connection, cards: &mut [Cartao], hoje: NaiveDate) {
    let mut alertas: HashMap<String, i64> = HashMap::new();
    for k in cards {
        let exp = s(k, "semana").to_string();
        let surgiu = s(k, "surgiu").to_string();
        let backlog = exp == semana::BACKLOG || (exp.is_empty() && surgiu.is_empty());
        let ef = if backlog { String::new() } else if exp.is_empty() { surgiu } else { exp.clone() };
        let fora = k["etiquetas"].as_array().is_some_and(|a| a.iter().any(|t| t.as_str().is_some_and(|t| t.starts_with("limpeza-"))));
        let status = s(k, "status").to_string();
        let feito_semana = if status == "feito" && !fora { semana_de(s(k, "feito_em")) } else { String::new() };
        k.insert("backlog".into(), json!(backlog));
        k.insert("semana_ef".into(), json!(ef));
        k.insert("planejado".into(), json!(!exp.is_empty() && exp != semana::BACKLOG));
        k.insert("fora_calendario".into(), json!(fora));
        k.insert("feito_semana".into(), json!(feito_semana));
        let (flag, dias, texto, janela) = if status == "feito" || status == "descartado" {
            ("", None, String::new(), "")
        } else {
            let p = s(k, "projeto").to_string();
            let alerta = *alertas.entry(p.clone()).or_insert_with(|| config(c, &p).0);
            let prazo = s(k, "prazo");
            let (f, d, t) = semana::situacao(prazo, hoje, alerta);
            (f, d, t, semana::janela(prazo, hoje))
        };
        k.insert("flag".into(), json!(flag));
        k.insert("flag_dias".into(), json!(dias));
        k.insert("flag_texto".into(), json!(texto));
        k.insert("janela".into(), json!(janela));
        if status != "feito" && status != "descartado" && !s(k, "prazo").is_empty() {
            k.insert("parado".into(), json!(false));
        }
    }
}

fn lista_de(t: &str) -> Vec<String> {
    t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Quadro completo: derivados com as decisões do `quadro.md` por cima. `atual` aplica a privacidade entre projetos.
pub fn montar(a: &Ambiente, c: &Connection, projeto: Option<&str>, atual: Option<&str>, ocultos: bool) -> Result<Vec<Cartao>, Erro> {
    let hoje = Local::now().date_naive();
    let mut derivados = derivar(a, c, projeto, hoje)?;
    let projetos: Vec<String> = match projeto {
        Some(p) => vec![p.into()],
        None => pares(c, "select distinct project from notes order by project")?.into_iter().map(|x| x.0).collect(),
    };
    let modos: HashMap<String, String> = projetos.iter().map(|p| (p.clone(), modo(c, p))).collect();
    for proj in &projetos {
        let Some(vault) = vault_de(c, proj).filter(|_| modos[proj] != "off") else { continue };
        // cartão escrito só no quadro.md herda a política do vault: sem isso o título saía para outros projetos
        let (sens, policy): (String, String) = c.query_row("select sens, policy from notes where project=?1 limit 1", [proj], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        for (pos, ov) in ler_decisoes(&vault).into_iter().enumerate() {
            let cid = if ov.id.is_empty() { id_cartao(proj, &norm_texto(&ov.titulo)) } else { id_atual(&ov.id, derivados.keys()) };
            let campo = |n: &str| ov.campos.get(n).cloned().unwrap_or_default();
            let bloqueio: Vec<String> = Some(campo("bloqueado-por")).into_iter().filter(|x| !x.is_empty()).collect();
            let Some(d) = derivados.get_mut(&cid) else {
                let orig = campo("origem");
                let origem = if orig.is_empty() { json!({}) } else { json!({"nota": orig.replace(['[', ']'], ""), "linha": 0, "data": ""}) };
                let k = json!({
                    "id": cid, "titulo": ov.titulo, "status": ov.col, "prioridade": ov.prioridade, "tipo": if orig.is_empty() { "manual" } else { "todo" },
                    "projeto": proj, "origem": origem, "criado": campo("criado"), "atualizado": campo("atualizado"), "idade_dias": idade(&campo("criado"), hoje),
                    "parado": false, "bloqueado_por": bloqueio, "relacionadas": lista_de(&campo("relacionadas")),
                    "etiquetas": ov.etiquetas, "modo": if orig.is_empty() { "manual" } else { "derivado" }, "responsavel": campo("responsavel"),
                    "prazo": campo("prazo"), "verificado": campo("verificado"), "marcada": false, "orfao": !orig.is_empty() && modos[proj] == "derivado",
                    "status_origem": "quadro", "sens": sens, "policy": policy, "ordem": pos, "oculto": "", "evidencia": "",
                    "kind": "manual", "surgiu": semana_de(&campo("criado")), "semana": campo("semana"), "feito_em": campo("feito-em"),
                });
                derivados.insert(cid, cartao(k));
                continue;
            };
            let col = if b(d, "reconferir") && ov.col != "descartado" {
                "revisao".to_string() // critério provado cujo arquivo mudou volta para Revisão
            } else if s(d, "status") == "feito" && ov.col != "descartado" {
                "feito".to_string() // a origem concluída vale mais que o resto
            } else {
                ov.col.clone()
            };
            let feito_em = Some(campo("feito-em")).filter(|x| !x.is_empty()).unwrap_or_else(|| s(d, "feito_em").into());
            let prio = if ov.prioridade.is_empty() { s(d, "prioridade").to_string() } else { ov.prioridade.clone() };
            for (n, v) in [("semana", json!(campo("semana"))), ("feito_em", json!(feito_em)), ("status", json!(col)), ("oculto", json!("")),
                ("prioridade", json!(prio)), ("etiquetas", json!(ov.etiquetas)), ("bloqueado_por", json!(bloqueio)),
                ("relacionadas", json!(lista_de(&campo("relacionadas")))), ("responsavel", json!(campo("responsavel"))),
                ("prazo", json!(campo("prazo"))), ("verificado", json!(campo("verificado"))), ("status_origem", json!("quadro")), ("ordem", json!(pos))] {
                d.insert(n.into(), v);
            }
        }
    }
    let mut cards: Vec<Cartao> = derivados.into_values().filter(|k| modos.get(s(k, "projeto")).is_none_or(|m| m != "off")).collect();
    anotar(c, &mut cards, hoje);
    if !ocultos {
        cards.retain(|k| s(k, "oculto").is_empty());
    }
    if let Some(cur) = atual {
        cards.retain(|k| s(k, "projeto") == cur || s(k, "policy") != "nenhum");
        for k in cards.iter_mut() {
            // o título do cartão É o texto da caixa: não sai de vault restrito
            if s(k, "projeto") != cur && s(k, "policy") == "titulos" {
                for (n, v) in [("titulo", json!("(item de vault restrito)")), ("origem", json!({})), ("relacionadas", json!([])),
                    ("bloqueado_por", json!([])), ("evidencia", json!("")), ("etiquetas", json!([]))] {
                    k.insert(n.into(), v);
                }
            }
        }
    }
    let prio = |k: &Cartao| PRIORIDADES.iter().position(|p| *p == s(k, "prioridade")).unwrap_or(9);
    cards.sort_by_key(|k| {
        let ordem = k.get("ordem").and_then(Value::as_i64);
        (posicao_coluna(s(k, "status")), ordem.is_none(), ordem.unwrap_or(0), prio(k), -k["idade_dias"].as_i64().unwrap_or(0))
    });
    Ok(cards)
}

fn renderizar_cartao(k: &Item) -> String {
    let tags: String = Some(&k.prioridade).filter(|p| !p.is_empty()).into_iter().chain(&k.etiquetas).map(|t| format!(" #{t}")).collect();
    let mut out = vec![format!("- [{}] {}{tags} ^{}", if k.col == "feito" { "x" } else { " " }, k.titulo, k.id)];
    for chave in ["origem", "bloqueado-por", "relacionadas", "responsavel", "prazo", "verificado", "semana", "feito-em", "criado", "atualizado"] {
        if let Some(v) = k.campos.get(chave).filter(|v| !v.is_empty()) {
            out.push(format!("  {chave}:: {v}"));
        }
    }
    out.extend(k.extras.iter().cloned());
    out.join("\n")
}

/// O que o leitor não reconhece e a reescrita não pode perder.
#[derive(Default)]
struct Sobras {
    fm: Vec<String>,
    pre: Vec<String>,
    soltas: HashMap<&'static str, Vec<String>>,
    secoes: Vec<String>,
}

fn sobras(texto: &str) -> Sobras {
    let mut out = Sobras::default();
    let mut corpo = texto;
    if let Some(m) = FM_QUADRO.captures(texto) {
        out.fm = linhas(&m[1]).into_iter()
            .filter(|l| !l.trim().is_empty() && !["kanban-plugin", "schema", "tipo", "atualizado"].contains(&l.split(':').next().unwrap_or("").trim()))
            .map(String::from).collect();
        corpo = &texto[m.get(0).unwrap().end()..];
    }
    let mut col: Option<&'static str> = None;
    let mut secoes: Vec<Vec<&str>> = Vec::new();
    let mut em_secao = false;
    for ln in linhas(corpo) {
        if let Some(h) = TITULO_COL.captures(ln) {
            col = norm_col(&h[1]);
            em_secao = col.is_none();
            if em_secao {
                secoes.push(vec![ln]);
            }
            continue;
        }
        if em_secao {
            secoes.last_mut().unwrap().push(ln);
        } else if let Some(c) = col {
            if !ln.trim().is_empty() && !CARTAO_RE.is_match(ln) && !ln.starts_with([' ', '\t']) {
                out.soltas.entry(c).or_default().push(ln.trim_end().into());
            }
        } else if !ln.trim().is_empty() && !ln.starts_with("> Quadro de ") {
            out.pre.push(ln.trim_end().into());
        }
    }
    out.secoes = secoes.into_iter().map(|s| s.join("\n").trim_end().to_string()).collect();
    out
}

fn renderizar(projeto: &str, colunas: &HashMap<String, Vec<Item>>, resto: &Sobras, hoje: NaiveDate) -> String {
    let fm: String = resto.fm.iter().map(|l| format!("{l}\n")).collect();
    let mut head = format!("---\nkanban-plugin: board\nschema: 1\ntipo: quadro\natualizado: {hoje}\n{fm}---\n\n");
    head += &format!("> Quadro de {projeto}. Guarda só decisões; o resto vem das caixas `- [ ]` das notas (derivado). Mover um cartão entre colunas é decidir.\n\n");
    if !resto.pre.is_empty() {
        head += &format!("{}\n\n", resto.pre.join("\n"));
    }
    let partes: Vec<String> = COLUNAS.iter().map(|(chave, rotulo)| {
        let cartoes: String = colunas.get(*chave).into_iter().flatten().map(|k| renderizar_cartao(k) + "\n").collect();
        let soltas: String = resto.soltas.get(chave).into_iter().flatten().map(|l| format!("{l}\n")).collect();
        format!("## {rotulo}\n\n{cartoes}{soltas}")
    }).collect();
    head + &partes.join("\n") + &resto.secoes.iter().map(|b| format!("\n{b}\n")).collect::<String>()
}

/// Uma decisão a gravar.
#[derive(Clone, Default, Debug)]
pub struct Mudanca {
    pub id: String,
    pub titulo: String,
    pub col: String,
    pub prioridade: Option<String>,
    pub etiquetas: Option<Vec<String>>,
    pub campos: IndexMap<String, String>,
}

pub fn mudanca(k: &Cartao, col: &str, campos: IndexMap<String, String>) -> Mudanca {
    let mut camp = IndexMap::new();
    if let Some(n) = k["origem"]["nota"].as_str().filter(|n| !n.is_empty()) {
        camp.insert("origem".into(), format!("[[{}]]", n.strip_suffix(".md").unwrap_or(n)));
    }
    camp.extend(campos);
    Mudanca { id: s(k, "id").into(), titulo: s(k, "titulo").into(), col: col.into(), campos: camp, ..Default::default() }
}

/// Carimba `feito-em` ao concluir e limpa ao reabrir.
pub fn campos_ao_mover(k: &Cartao, nova: &str) -> IndexMap<String, String> {
    let mut m = IndexMap::new();
    if nova == "feito" && s(k, "status") != "feito" {
        m.insert("feito-em".into(), Local::now().date_naive().to_string());
    } else if nova != "feito" && s(k, "status") == "feito" {
        m.insert("feito-em".into(), String::new());
    }
    m
}

fn palavras(t: &str) -> HashSet<String> {
    norm_texto(t).split_whitespace().filter(|w| w.chars().count() >= 4).map(String::from).collect()
}

/// Põe a caixa de origem de acordo com a coluna. Só mexe se a linha ainda é a mesma caixa.
fn ajustar_caixa(a: &Ambiente, projeto: &str, path: &Path, linha: i64, titulo: &str, col: &str, simular: bool) -> (Option<String>, Option<String>) {
    static CAIXA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*[-*]\s*)\[( |x|X|-)\](\s*)(.+)$").unwrap());
    let novo = match col { "feito" => "x", "descartado" => "-", _ => " " };
    let nome = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let Ok(texto) = std::fs::read_to_string(path) else { return (None, Some(format!("nota de origem não encontrada: {nome}"))) };
    let mut ls: Vec<String> = texto.split_inclusive('\n').map(String::from).collect();
    let alvo = norm_texto(titulo);
    let i0 = (linha > 0 && linha as usize <= ls.len()).then(|| linha as usize - 1);
    let ordem: Vec<usize> = i0.into_iter().chain((0..ls.len()).filter(|i| Some(*i) != i0)).collect();
    for i in ordem {
        let sem_fim = ls[i].trim_end_matches(['\r', '\n']);
        let Some(m) = CAIXA.captures(sem_fim) else { continue };
        if norm_texto(&m[4]) != alvo {
            continue;
        }
        if m[2].to_lowercase() == novo {
            return (None, None);
        }
        let nova_linha = format!("{}[{novo}]{}{}{}", &m[1], &m[3], &m[4], &ls[i][sem_fim.len()..]);
        ls[i] = nova_linha;
        if !simular {
            let curto: String = nome.chars().take(60).collect();
            let r = disco::copia(path, &a.dado("backups/notas").join(projeto), &format!("{curto}-"), "", usize::MAX)
                .and_then(|_| disco::gravar_atomico(path, &ls.concat(), disco::modo_de(path, 0o644)));
            if let Err(err) = r {
                return (None, Some(format!("não consegui gravar {nome}: {err}")));
            }
        }
        return (Some(format!("caixa `[{novo}]` em {nome}:{}", i + 1)), None);
    }
    let curto: String = titulo.chars().take(50).collect();
    (None, Some(format!("a caixa de «{curto}» não está mais em {nome}; nada foi alterado na nota")))
}

/// Põe `revisar: "..."` no frontmatter do ESTADO.
fn marcar_revisar(path: &Path, msg: &str, simular: bool) -> bool {
    let Ok(texto) = nota::ler_arquivo(path) else { return false };
    let msg: String = msg.replace('"', "'").chars().take(240).collect();
    if !texto.starts_with("---\n") {
        return false;
    }
    let Some(fim) = texto[4..].find("\n---").map(|i| i + 4) else { return false };
    let mut fm: Vec<String> = linhas(&texto[4..fim]).into_iter().map(String::from).collect();
    match fm.iter().position(|l| l.starts_with("revisar:")) {
        Some(n) => {
            let antigo = fm[n].split_once(':').map_or("", |x| x.1).trim().trim_matches('"').to_string();
            if antigo.contains(&msg) {
                return false;
            }
            let junto: String = format!("{antigo}; {msg}").chars().take(300).collect();
            fm[n] = format!("revisar: \"{junto}\"");
        }
        None => fm.push(format!("revisar: \"{msg}\"")),
    }
    if !simular {
        return disco::gravar_atomico(path, &format!("---\n{}{}", fm.join("\n"), &texto[fim..]), disco::modo_de(path, 0o644)).is_ok();
    }
    true
}

/// O que se decide no quadro chega onde a IA lê: caixa de origem, ESTADO que cita o item e índice.
fn propagar(a: &Ambiente, c: &Connection, projeto: &str, vault: &Path, mudancas: &[Mudanca], simular: bool) -> Result<(Vec<String>, Vec<String>), Erro> {
    let (mut efeitos, mut avisos, mut tocou) = (Vec::new(), Vec::new(), false);
    let hoje = Local::now().date_naive();
    let cartoes = derivar(a, c, Some(projeto), hoje)?;
    let estados: Vec<(String, String)> = {
        let mut st = c.prepare("select path, rel from notes where project=? and inactive=0 and (kind in ('estado','prioridade') or lower(rel)='estado.md')").map_err(e)?;
        let r = st.query_map([projeto], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).map_err(e)?.collect::<rusqlite::Result<Vec<_>>>().map_err(e)?;
        r.into_iter().filter(|x| !x.1.contains("_arquivo") && !x.1.contains("_historico")).collect()
    };
    for ch in mudancas {
        let Some(k) = cartoes.get(&ch.id).filter(|_| !ch.col.is_empty()) else { continue };
        let titulo = s(k, "titulo");
        let (ef, av) = ajustar_caixa(a, projeto, &vault.join(k["origem"]["nota"].as_str().unwrap_or("")), k["origem"]["linha"].as_i64().unwrap_or(0), titulo, &ch.col, simular);
        avisos.extend(av);
        let mexeu = ef.is_some();
        if let Some(ef) = ef {
            efeitos.push(format!("{}: {ef}", ch.id));
            tocou = true;
        }
        if ch.col == "feito" || ch.col == "descartado" || mexeu {
            let pt = palavras(titulo);
            let minimo = 3.max((pt.len() as f64 * 0.7 + 0.999) as usize);
            for (path, rel) in &estados {
                let Ok(txt) = nota::ler_arquivo(Path::new(path)) else { continue };
                let corpo = txt.split_once("\n---").map_or(txt.as_str(), |x| x.1);
                if pt.len() >= 3 && linhas(corpo).iter().any(|l| pt.intersection(&palavras(l)).count() >= minimo) {
                    let curto: String = titulo.chars().take(60).collect();
                    let msg = format!("«{curto}» foi para {} no quadro em {hoje}", rotulo_coluna(&ch.col));
                    if marcar_revisar(Path::new(path), &msg, simular) {
                        efeitos.push(format!("{}: {rel} cita o item e ficou marcado `revisar`", ch.id));
                        tocou = true;
                    }
                }
            }
        }
    }
    if tocou && !simular {
        if let Err(err) = indice::indexar(a, false) {
            avisos.push(format!("índice não atualizado ({err}); rode `cemv index`"));
        }
    }
    Ok((efeitos, avisos))
}

#[derive(Default)]
pub struct Opcoes {
    pub confirmo: bool,
    pub simular: bool,
    pub sem_propagar: bool,
    pub ordem: HashMap<String, Vec<String>>,
}

pub struct Gravado {
    pub path: PathBuf,
    pub texto: String,
    pub efeitos: Vec<String>,
}

/// Mescla as mudanças no `quadro.md`. Uma gravação por vez, com cópia antes e recusa se o arquivo mudou no meio.
pub fn aplicar(a: &Ambiente, c: &Connection, projeto: &str, mudancas: &[Mudanca], op: &Opcoes) -> Result<Gravado, Erro> {
    let vault = vault_de(c, projeto).ok_or_else(|| format!("quadro: projeto desconhecido: {projeto}"))?;
    if let Ok(m) = ler_manifesto(&vault) {
        if m.quadro == "false" || m.quadro_modo == "off" {
            return Err(format!("quadro: o manifesto de {projeto} desliga o quadro (quadro: false). Nada foi gravado."));
        }
        if (m.sens == "alta" || m.versionado == "true") && !op.confirmo {
            return Err(format!("quadro: {projeto} é sensível ou versionado; gravar `quadro.md` exige confirmação explícita (--confirmo). Nada foi gravado."));
        }
    } else if vault.join("_secondbrain.md").exists() {
        return Err(format!("quadro: manifesto de {projeto} ilegível. Nada foi gravado."));
    }
    let pasta_backup = a.dado("backups/quadro").join(projeto);
    let _t = if op.simular { None } else { Some(disco::trava(&pasta_backup.join(".trava")).map_err(e)?) };
    let path = vault.join("quadro.md");
    let carimbo = |p: &Path| std::fs::metadata(p).ok().filter(|m| m.is_file()).map(|m| (m.modified().ok(), m.len()));
    let antes = carimbo(&path);
    let atual = if antes.is_some() { nota::ler_arquivo(&path).map_err(e)? } else { String::new() };
    let mut itens = ler_quadro(&atual);
    let resto = sobras(&atual);
    let novos: IndexSet<String> = mudancas.iter().map(|m| m.id.clone()).collect();
    for k in itens.iter_mut().filter(|k| !k.id.is_empty()) {
        k.id = id_atual(&k.id, novos.iter());
    }
    let mut por_id: HashMap<String, usize> = itens.iter().enumerate().filter(|(_, k)| !k.id.is_empty()).map(|(i, k)| (k.id.clone(), i)).collect();
    let hoje = Local::now().date_naive();
    for ch in mudancas {
        if let Some(&i) = por_id.get(&ch.id) {
            let k = &mut itens[i];
            if !ch.col.is_empty() {
                k.col = ch.col.clone();
            }
            if let Some(p) = &ch.prioridade {
                k.prioridade = p.clone();
            }
            if let Some(t) = &ch.etiquetas {
                k.etiquetas = t.clone();
            }
            for (chave, v) in &ch.campos {
                if v.is_empty() {
                    k.campos.shift_remove(chave);
                } else {
                    k.campos.insert(chave.clone(), v.clone());
                }
            }
            k.feito = k.col == "feito";
        } else {
            let mut campos = ch.campos.clone();
            campos.entry("criado".into()).or_insert_with(|| hoje.to_string());
            por_id.insert(ch.id.clone(), itens.len());
            itens.push(Item { id: ch.id.clone(), col: ch.col.clone(), feito: ch.col == "feito", titulo: ch.titulo.clone(),
                prioridade: ch.prioridade.clone().unwrap_or_default(), etiquetas: ch.etiquetas.clone().unwrap_or_default(), campos, extras: vec![] });
        }
    }
    let mut colunas: HashMap<String, Vec<Item>> = HashMap::new();
    for k in itens {
        colunas.entry(k.col.clone()).or_default().push(k);
    }
    for (col, ids) in &op.ordem {
        if let Some(v) = colunas.get_mut(col) {
            v.sort_by_key(|k| ids.iter().position(|i| *i == k.id).unwrap_or(ids.len()));
        }
    }
    let texto = renderizar(projeto, &colunas, &resto, hoje);
    let mut efeitos = Vec::new();
    if !op.simular {
        if carimbo(&path) != antes {
            return Err("quadro: o quadro.md mudou enquanto era lido (outro programa gravou). Nada foi gravado; tente de novo.".into());
        }
        if antes.is_some() {
            disco::copia(&path, &pasta_backup, "quadro-", ".md", BACKUP_MANTER).map_err(e)?;
        }
        disco::gravar_atomico(&path, &texto, disco::modo_de(&path, 0o644)).map_err(e)?;
    }
    if !op.sem_propagar {
        let (ef, av) = propagar(a, c, projeto, &vault, mudancas, op.simular)?;
        efeitos = ef;
        efeitos.extend(av.into_iter().map(|x| format!("aviso: {x}")));
    }
    Ok(Gravado { path, texto, efeitos })
}

pub fn achar_cartao<'a>(cards: &'a [Cartao], id: &str) -> Result<&'a Cartao, Erro> {
    cards.iter().find(|k| s(k, "id") == id).ok_or_else(|| format!("quadro: cartão {id} não existe neste projeto (use `board show --project ... ` para ver os ids)"))
}

/// Em A fazer, visíveis e sem bloqueio aberto: do mais urgente ao menos.
pub fn prontos(cards: &[Cartao]) -> Vec<&Cartao> {
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[,\s]+").unwrap());
    let ids: HashSet<&str> = cards.iter().map(|k| s(k, "id")).collect();
    let abertos: HashSet<&str> = cards.iter().filter(|k| !["feito", "descartado"].contains(&s(k, "status"))).map(|k| s(k, "id")).collect();
    let mut out: Vec<&Cartao> = cards.iter().filter(|k| {
        s(k, "status") == "a-fazer" && s(k, "oculto").is_empty()
            && !k["bloqueado_por"].as_array().into_iter().flatten().filter_map(Value::as_str)
                .flat_map(|x| SEP.split(x)).filter(|x| !x.is_empty()).any(|x| abertos.contains(x) || !ids.contains(x))
    }).collect();
    out.sort_by_key(|k| {
        let p = PRIORIDADES.iter().position(|p| *p == s(k, "prioridade")).unwrap_or(PRIORIDADES.len());
        (p, if s(k, "prazo").is_empty() { "9999".into() } else { s(k, "prazo").to_string() }, -k["idade_dias"].as_i64().unwrap_or(0))
    });
    out
}

pub fn formatar(k: &Cartao) -> String {
    let pr = if s(k, "prioridade").is_empty() { String::new() } else { format!("[{}] ", s(k, "prioridade")) };
    let titulo: String = s(k, "titulo").chars().take(110).collect();
    let mut out = format!("- {} {pr}{titulo} · {}", s(k, "id"), s(k, "projeto"));
    if b(k, "parado") {
        out += &format!(" · parado há {}d", k["idade_dias"]);
    }
    if ["chegando", "hoje", "atrasado"].contains(&s(k, "flag")) {
        out += &format!(" · {}", s(k, "flag_texto"));
    }
    if !s(k, "verificado").is_empty() {
        out += &format!(" · verificado: {}", s(k, "verificado").chars().take(50).collect::<String>());
    }
    if b(k, "reconferir") {
        out += " · reconferir";
    } else if s(k, "situacao") == "sem-prova" {
        out += " · sem prova";
    }
    if b(k, "orfao") {
        out += " (órfão)";
    }
    out
}

/// O projeto da pasta atual; fora de qualquer projeto vale a política mais restrita.
pub fn projeto_atual(c: &Connection, cwd: &Path) -> String {
    detectar_projeto(c, cwd).ok().flatten().unwrap_or_else(|| "\0sem-projeto".into())
}

pub const PROPOR_DIAS: i64 = 14;
pub const PROPOR_MAX: usize = 5;
pub const PERGUNTA: &str = "Colocar no quadro: todas, escolher ou nenhuma?";

/// Itens de uma seção `## <prefixo>...` do ESTADO; ignora "nenhum".
fn itens_secao(corpo: &str, prefixo: &str) -> Vec<String> {
    static MARCA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:[-*]\s*(?:\[[ xX-]\]\s*)?|\d+[.)]\s*)").unwrap());
    static NADA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(nenhum|nada|—|-)").unwrap());
    let (mut out, mut dentro) = (Vec::new(), false);
    for ln in linhas(corpo) {
        if let Some(t) = ln.strip_prefix("## ") {
            dentro = sem_acento(&t.to_lowercase()).starts_with(prefixo);
            continue;
        }
        if !dentro || ln.trim().is_empty() {
            continue;
        }
        let t = MARCA.replace(ln, "");
        let t = t.trim();
        if !t.is_empty() && !NADA.is_match(t) {
            out.push(t.chars().take(200).collect());
        }
    }
    out
}

/// Candidatas ao quadro: Próximo passo e Bloqueios do ESTADO.md e as caixas abertas recentes que ainda não estão nele.
/// Só lê; nunca grava.
pub fn propor(a: &Ambiente, c: &Connection, projeto: &str, dias: i64, limite: usize) -> Result<Vec<Value>, Erro> {
    let m = modo(c, projeto);
    let Some(vault) = vault_de(c, projeto).filter(|_| m != "off") else { return Ok(Vec::new()) };
    let ovs = ler_decisoes(&vault);
    let mut ja_ids: HashSet<String> = ovs.iter().filter(|o| !o.id.is_empty()).map(|o| o.id.clone()).collect();
    let mut ja_txt: HashSet<String> = ovs.iter().map(|o| norm_texto(&o.titulo)).collect();
    if m == "derivado" {
        for k in montar(a, c, Some(projeto), None, true)? {
            ja_ids.insert(s(&k, "id").into());
            ja_txt.insert(norm_texto(s(&k, "titulo")));
        }
    }
    let mut cand: Vec<(String, String)> = Vec::new();
    if let Some(t) = crate::painel::dentro_do_vault(&vault, "ESTADO.md").filter(|p| p.is_file()).and_then(|p| nota::ler_arquivo(&p).ok()) {
        let (fm, corpo) = nota::ler(&t);
        if !crate::painel::estado_rascunho(&fm) {
            cand.extend(itens_secao(corpo, "proximo passo").into_iter().map(|t| (t, "ESTADO.md (Próximo passo)".into())));
            cand.extend(itens_secao(corpo, "bloqueio").into_iter().map(|t| (t, "ESTADO.md (Bloqueios)".into())));
        }
    }
    let corte = (Local::now().date_naive() - chrono::Duration::days(dias)).to_string();
    let mut ult: IndexMap<String, Caixa> = IndexMap::new();
    for (caixa, norm, ..) in caixas(c, Some(projeto))? {
        if (caixa.kind == "devtrack" || caixa.kind == "checklist") && ult.get(&norm).is_none_or(|u| caixa.data >= u.data) {
            ult.insert(norm, caixa);
        }
    }
    let mut ult: Vec<Caixa> = ult.into_values().collect();
    ult.sort_by(|x, y| y.data.cmp(&x.data));
    for r in ult {
        let dia: String = r.data.chars().take(10).collect();
        if !r.checked && dia >= corte && pend::ruido(&r.text, &r.kind).is_empty() {
            cand.push((pend::limpa_marcador(&r.text), r.rel));
        }
    }
    let (mut out, mut vistos) = (Vec::new(), HashSet::new());
    for (titulo, origem) in cand {
        let n = norm_texto(&titulo);
        let cid = id_cartao(projeto, &n);
        if n.is_empty() || vistos.contains(&n) || ja_txt.contains(&n) || ja_ids.contains(&id_atual(&cid, ja_ids.iter())) || ja_ids.contains(&cid) {
            continue;
        }
        vistos.insert(n);
        out.push(json!({"id": cid, "titulo": titulo, "origem": origem}));
        if out.len() >= limite {
            break;
        }
    }
    Ok(out)
}

/// Das caixas que um devtrack deixou abertas (e o projeto seguiu depois), quantas reaparecem e quantas nunca mais.
/// Devolve (projeto, itens, reaparecem), na ordem em que os projetos aparecem.
pub fn continuidade(c: &Connection, projeto: Option<&str>) -> Result<Vec<(String, u64, u64)>, Erro> {
    let mut por: IndexMap<String, Vec<Caixa>> = IndexMap::new();
    let mut modos: HashMap<String, String> = HashMap::new();
    for (caixa, _, p, ..) in caixas(c, projeto)? {
        if caixa.kind == "devtrack" && *modos.entry(p.clone()).or_insert_with(|| modo(c, &p)) == "derivado" {
            por.entry(p).or_default().push(caixa);
        }
    }
    let ultimo: HashMap<String, String> = pares(c, "select project, max(data) from notes where kind='devtrack' group by project")?.into_iter().map(|x| (x.0, x.1)).collect();
    let mut out = Vec::new();
    for (p, rows) in por {
        let ult = ultimo.get(&p).map_or("", String::as_str);
        let pj = pend::Projeto::new(&rows, ult, &[] as &[String]);
        let (mut n, mut volta) = (0, 0);
        for r in &rows {
            if r.checked || !pend::ruido(&r.text, &r.kind).is_empty() {
                continue;
            }
            let velho = semana::parse_data(&r.data).zip(semana::parse_data(ult)).is_some_and(|(d, u)| (u - d).num_days() >= pend::SUPERADO_DIAS);
            if !velho || pend::tokens(&r.text).len() < 2 {
                continue;
            }
            n += 1;
            if ["feito", "repetido"].contains(&pj.classificar(&r.text, &r.data, &r.rel).0) {
                volta += 1;
            }
        }
        if n > 0 {
            out.push((p, n, volta));
        }
    }
    Ok(out)
}
