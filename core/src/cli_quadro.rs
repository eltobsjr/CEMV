//! `cemv board`: os subcomandos do quadro. Porte de `board.cmd` em `scripts/board.py`, com as mesmas travas.
//! Diferença de propósito: quem está "dentro" de um projeto é decidido só pela pasta atual (nunca por `--project-atual`).

use crate::args::Args;
use crate::cli::{json_bonito, liberar};
use crate::indice::Ambiente;
use crate::quadro::{self, s, Cartao, Mudanca, COLUNAS, PRIORIDADES};
use crate::semana;
use chrono::{Local, NaiveDate};
use indexmap::IndexMap;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::path::Path;

const ESQUEMA: u32 = 1;
const ABERTAS: usize = 5; // as primeiras colunas: tudo menos Feito e Descartado

fn fechado(k: &Cartao) -> bool {
    ["feito", "descartado"].contains(&s(k, "status"))
}

fn enxuto(cards: &[&Cartao]) -> Value {
    Value::Array(cards.iter().map(|k| {
        let mut m = (*k).clone();
        m.shift_remove("sens");
        m.shift_remove("policy");
        Value::Object(m)
    }).collect())
}

fn cortar(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}

fn limite<'a>(mut v: Vec<&'a Cartao>, n: usize) -> Vec<&'a Cartao> {
    if n > 0 {
        v.truncate(n);
    }
    v
}

fn grupos(sel: &[&Cartao], colunas: usize) {
    for (chave, rotulo) in &COLUNAS[..colunas] {
        let g: Vec<_> = sel.iter().filter(|k| s(k, "status") == *chave).collect();
        if !g.is_empty() {
            println!("\n## {rotulo} ({})", g.len());
            g.iter().for_each(|k| println!("{}", quadro::formatar(k)));
        }
    }
}

fn por_projeto_oculto(cards: &[Cartao]) -> Map<String, Value> {
    let mut out: std::collections::BTreeMap<&str, IndexMap<&str, u64>> = Default::default();
    for k in cards.iter().filter(|k| !s(k, "oculto").is_empty() && !fechado(k)) {
        *out.entry(s(k, "projeto")).or_default().entry(s(k, "oculto")).or_default() += 1;
    }
    out.into_iter().map(|(p, v)| (p.to_string(), json!(v))).collect()
}

struct Gravacao<'a> {
    a: &'a Args,
    cwd: &'a Path,
}

impl Gravacao<'_> {
    /// Aplica e mostra o resultado. De fora de um vault restrito, nenhum texto dele sai (nem em aviso, nem na simulação).
    fn aplicar(&self, amb: &Ambiente, c: &Connection, proj: &str, ch: &[Mudanca], sem_propagar: bool) -> Result<(quadro::Gravado, bool), String> {
        let op = quadro::Opcoes { confirmo: self.a.tem("--confirmo"), simular: self.a.tem("--dry-run"), sem_propagar, ..Default::default() };
        let aberto = liberar(c, proj, self.cwd, self.a.tem("--sem-politica")).is_ok();
        let mut g = quadro::aplicar(amb, c, proj, ch, &op)?;
        if !aberto {
            for e in &mut g.efeitos {
                if let (Some(i), Some(f)) = (e.find('«'), e.rfind('»')) {
                    e.replace_range(i + '«'.len_utf8()..f, "…");
                }
            }
        }
        Ok((g, aberto))
    }
    fn marca(&self) -> &'static str {
        if self.a.tem("--dry-run") { "[simulação] " } else { "" }
    }
}

fn data(r: Result<NaiveDate, String>) -> Result<String, String> {
    r.map(|d| d.to_string()).map_err(|e| format!("quadro: {e}"))
}

pub fn rodar(amb: &Ambiente, c: &Connection, a: &Args, cwd: &Path) -> Result<(), String> {
    let sub = a.p(1, "o subcomando do quadro")?;
    let atual = quadro::projeto_atual(c, cwd);
    let atual = (!a.tem("--sem-politica")).then_some(atual.as_str());
    let projeto = a.val("--project");
    let hoje = Local::now().date_naive();
    let g = Gravacao { a, cwd };
    let json_com = |mut m: Map<String, Value>| {
        m.insert("schema".into(), json!(ESQUEMA));
        println!("{}", json_bonito(&Value::Object(m)));
    };
    let obj = |v: Value| v.as_object().cloned().unwrap_or_default();
    match sub {
        "show" | "summary" | "proposals" | "ready" => {
            let todos = quadro::montar(amb, c, projeto, atual, true)?;
            let cards: Vec<&Cartao> = todos.iter().filter(|k| s(k, "oculto").is_empty()).collect();
            let n: usize = a.num("--limit", 0)?;
            match sub {
                "summary" => {
                    let mut resumo: std::collections::BTreeMap<&str, Vec<u64>> = Default::default();
                    for k in &cards {
                        if let Some(i) = COLUNAS.iter().position(|x| x.0 == s(k, "status")) {
                            resumo.entry(s(k, "projeto")).or_insert_with(|| vec![0; COLUNAS.len()])[i] += 1;
                        }
                    }
                    let ocultos = por_projeto_oculto(&todos);
                    if a.tem("--json") {
                        let r: Map<String, Value> = resumo.iter().map(|(p, v)| {
                            (p.to_string(), Value::Object(COLUNAS.iter().zip(v).map(|(c, n)| (c.0.to_string(), json!(n))).collect()))
                        }).collect();
                        json_com(obj(json!({"resumo": r, "ocultos": ocultos})));
                        return Ok(());
                    }
                    for (p, v) in &resumo {
                        let cols: Vec<String> = COLUNAS.iter().zip(v).filter(|x| *x.1 > 0).map(|(c, n)| format!("{} {n}", c.1)).collect();
                        let extra = ocultos.get(*p).and_then(Value::as_object).map(|o| {
                            let total: u64 = o.values().filter_map(Value::as_u64).sum();
                            let m: Vec<String> = o.iter().map(|(m, n)| format!("{m} {n}")).collect();
                            format!("   [ocultos {total}: {}]", m.join(", "))
                        }).unwrap_or_default();
                        println!("{p:24} {}{extra}", cols.join("  "));
                    }
                    if !ocultos.is_empty() {
                        println!("\nOcultos não são apagados: `board show --ocultos` lista cada um com o motivo; `reconcile <projeto>` propõe o que fechar.");
                    }
                }
                "show" if a.tem("--ocultos") => {
                    let sel = limite(todos.iter().filter(|k| !s(k, "oculto").is_empty() && !fechado(k)).collect(), n);
                    if a.tem("--json") {
                        json_com(obj(json!({"cartoes": enxuto(&sel)})));
                        return Ok(());
                    }
                    for k in &sel {
                        let ev = if s(k, "evidencia").is_empty() { String::new() } else { format!("  ← {}", s(k, "evidencia")) };
                        println!("[{}] {}{ev}", s(k, "oculto"), quadro::formatar(k));
                    }
                    println!("\n{} cartão(ões) oculto(s). Nada foi alterado.", sel.len());
                }
                "show" => {
                    let quer: Option<Vec<&str>> = a.val("--status").filter(|v| !v.is_empty()).map(|v| v.split(',').map(str::trim).collect());
                    let sel = limite(cards.into_iter().filter(|k| match &quer {
                        Some(q) => q.contains(&s(k, "status")),
                        None => a.tem("--todos") || !fechado(k),
                    }).collect(), n);
                    if a.tem("--json") {
                        json_com(obj(json!({"colunas": COLUNAS.iter().map(|x| x.0).collect::<Vec<_>>(), "cartoes": enxuto(&sel)})));
                        return Ok(());
                    }
                    grupos(&sel, COLUNAS.len());
                }
                "ready" => {
                    let visiveis: Vec<Cartao> = cards.into_iter().cloned().collect();
                    let sel = limite(quadro::prontos(&visiveis), n);
                    if a.tem("--json") {
                        json_com(obj(json!({"cartoes": enxuto(&sel)})));
                        return Ok(());
                    }
                    sel.iter().for_each(|k| println!("{}", quadro::formatar(k)));
                    println!("\n{} cartão(ões) pronto(s) para começar (em A fazer e sem bloqueio aberto).", sel.len());
                }
                _ => {
                    let dias: i64 = a.num("--older-than", quadro::TRIAGEM_DIAS)?;
                    let mut por: IndexMap<&str, Vec<&Cartao>> = IndexMap::new();
                    for k in cards.iter().filter(|k| s(k, "status") == "triagem" && k["idade_dias"].as_i64().unwrap_or(0) >= dias) {
                        por.entry(s(k, "projeto")).or_default().push(k);
                    }
                    let total: usize = por.values().map(Vec::len).sum();
                    println!("{total} cartões em Triagem com {dias}+ dias, em {} projetos. Nada foi gravado.", por.len());
                    let mut lista: Vec<_> = por.into_iter().collect();
                    lista.sort_by_key(|x| std::cmp::Reverse(x.1.len()));
                    for (p, l) in lista {
                        println!("  {p:24} {:4}   ex.: {}", l.len(), cortar(s(l[0], "titulo"), 70));
                    }
                }
            }
        }
        "propose" => {
            let proj = a.p(2, "o projeto")?;
            liberar(c, proj, cwd, a.tem("--sem-politica"))?;
            let cand = quadro::propor(amb, c, proj, a.num("--dias", quadro::PROPOR_DIAS)?, quadro::PROPOR_MAX)?;
            let t = |v: &Value| v.as_str().unwrap_or("").to_string();
            if a.tem("--json") {
                let pergunta = if cand.is_empty() { "" } else { quadro::PERGUNTA };
                println!("{}", json!({"projeto": proj, "modo": quadro::modo(c, proj), "candidatas": cand, "pergunta": pergunta}));
            } else if cand.is_empty() {
                println!("Nenhuma candidata nova para o quadro.");
            } else {
                for (i, x) in cand.iter().enumerate() {
                    println!("{}. {}  ({})", i + 1, cortar(&t(&x["titulo"]), 110), t(&x["origem"]));
                }
                println!("{} (só depois do sim: `board add`)", quadro::PERGUNTA);
            }
        }
        "verificar" | "plan" | "prazo" => {
            let (proj, id) = (a.p(2, "o projeto")?, a.p(3, "o id")?);
            let cards = quadro::montar(amb, c, Some(proj), None, true)?;
            let k = quadro::achar_cartao(&cards, id)?;
            let mut col = s(k, "status").to_string();
            let mut campos: IndexMap<String, String> = IndexMap::new();
            if sub == "verificar" {
                campos.insert("verificado".into(), a.pos.get(4).map_or("", |x| x.trim()).into());
            } else {
                if fechado(k) {
                    return Err(format!("quadro: o cartão {id} está em {}; reabra antes de planejar ou dar prazo.", quadro::rotulo_coluna(&col)));
                }
                if sub == "plan" {
                    let sem = semana::resolver_semana(a.val("--semana").ok_or("falta --semana")?, hoje).map_err(|e| format!("quadro: {e}"))?;
                    campos.insert("semana".into(), sem.clone());
                    if let Some(p) = a.val("--prazo").filter(|p| !p.is_empty()) {
                        campos.insert("prazo".into(), data(semana::resolver_data(p, hoje))?);
                    } else if sem != semana::BACKLOG && s(k, "prazo").is_empty() {
                        if let Some(i) = semana::inicio(&sem) {
                            campos.insert("prazo".into(), (i + chrono::Duration::days(6)).to_string());
                        }
                    }
                    if col == "triagem" {
                        col = "a-fazer".into();
                    }
                } else {
                    let v = if a.tem("--limpar") { String::new() } else { data(semana::resolver_data(a.pos.get(4).map_or("", String::as_str), hoje))? };
                    campos.insert("prazo".into(), v);
                }
            }
            let ou_limpo = |v: &str| if v.is_empty() { "(limpo)".to_string() } else { v.to_string() };
            let resumo: Vec<String> = campos.iter().map(|(k, v)| format!("{k} = {}", ou_limpo(v))).collect();
            let (feito, _) = g.aplicar(amb, c, proj, &[quadro::mudanca(k, &col, campos)], true)?;
            println!("{}{id}: {} -> {}", g.marca(), resumo.join(", "), feito.path.display());
        }
        "semana" | "agenda" | "revisao" => {
            let vis = quadro::montar(amb, c, projeto, atual, false)?;
            let onde = projeto.map_or_else(|| " · todos os projetos".to_string(), |p| format!(" · {p}"));
            match sub {
                "semana" => {
                    let ult = semana::ultima_semana(&vis);
                    let sem = match a.val("--semana").filter(|x| !x.is_empty()) {
                        Some(x) => semana::resolver_semana(x, hoje).map_err(|e| format!("quadro: {e}"))?,
                        None => ult.clone().unwrap_or_else(|| semana::semana_iso(hoje)),
                    };
                    if sem == semana::BACKLOG {
                        return Err("quadro: backlog não é uma semana; use `board show` para ver o que está sem semana.".into());
                    }
                    let (abertas, feitas) = semana::da_semana(&vis, &sem);
                    let cap = projeto.map_or(0, |p| quadro::config(c, p).1);
                    let n = semana::carga(&vis, &sem);
                    let cheia = cap > 0 && n as i64 > cap;
                    let surgiram = vis.iter().filter(|k| s(k, "surgiu") == sem).count();
                    let atrasados = abertas.iter().filter(|k| s(k, "flag") == "atrasado").count();
                    let chegando = abertas.iter().filter(|k| ["chegando", "hoje"].contains(&s(k, "flag"))).count();
                    let rotulo = semana::rotulo(&sem).unwrap_or_default();
                    if a.tem("--json") {
                        json_com(obj(json!({"semana": sem, "rotulo": rotulo, "ultima_semana": ult, "hoje": hoje.to_string(), "planejados": n, "capacidade": cap,
                            "cheia": cheia, "surgiram": surgiram, "atrasados": atrasados, "chegando": chegando, "abertas": enxuto(&abertas), "feitas": enxuto(&feitas)})));
                        return Ok(());
                    }
                    let marca = if ult.as_deref() == Some(sem.as_str()) { "   [última com registro]" } else { "" };
                    println!("# Semana {sem} ({rotulo}){onde}{marca}");
                    let cap_txt = if cap > 0 { format!("/{cap}") } else { String::new() };
                    let aviso = if cheia { "  ⚠ semana cheia" } else { "" };
                    println!("Planejados {n}{cap_txt}{aviso} · Surgiram {surgiram} · Feitos {} · Atrasados {atrasados} · Chegando {chegando}", feitas.len());
                    grupos(&abertas, ABERTAS);
                    if !feitas.is_empty() {
                        println!("\n## Feitas nesta semana ({})", feitas.len());
                        feitas.iter().take(30).for_each(|k| println!("{}", quadro::formatar(k)));
                    }
                    if abertas.is_empty() && feitas.is_empty() {
                        println!("\n(nada nesta semana)");
                    }
                }
                "agenda" => {
                    let ou = |v: &str, p: &str| if v.is_empty() { p.to_string() } else { v.to_string() };
                    let janelas: Vec<(&str, &str, Vec<&Cartao>)> = semana::JANELAS.iter().map(|(j, r)| {
                        let mut v: Vec<&Cartao> = vis.iter().filter(|k| !fechado(k) && s(k, "janela") == *j).collect();
                        v.sort_by_key(|k| (ou(s(k, "prazo"), "9999"), ou(s(k, "prioridade"), "P9")));
                        (*j, *r, v)
                    }).collect();
                    if a.tem("--json") {
                        let v: Vec<Value> = janelas.iter().map(|(j, r, g)| json!({"janela": j, "rotulo": r, "n": g.len(), "cartoes": enxuto(g)})).collect();
                        json_com(obj(json!({"hoje": hoje.to_string(), "janelas": v})));
                        return Ok(());
                    }
                    println!("# Agenda ({hoje}){onde}");
                    for (_, r, grp) in &janelas {
                        println!("\n## {r} ({})", grp.len());
                        for k in grp.iter().take(15) {
                            let p = if s(k, "prazo").is_empty() { String::new() } else { format!("  [{}]", s(k, "prazo")) };
                            println!("{}{p}", quadro::formatar(k));
                        }
                        if grp.len() > 15 {
                            println!("  … e mais {}", grp.len() - 15);
                        }
                    }
                }
                _ => {
                    let props = semana::propostas_revisao(&vis, hoje);
                    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
                    if a.tem("--json") {
                        json_com(obj(json!({"hoje": hoje.to_string(), "propostas": props})));
                        return Ok(());
                    }
                    if !a.tem("--aplicar") {
                        println!("# Revisão semanal ({hoje}): {} cartão(ões) abertos em semanas que já passaram. Nada foi movido.", props.len());
                        for (crit, rot) in [("prazo-futuro", "Segue o prazo (pode aplicar)"), ("em-andamento", "Em andamento (pode aplicar)"),
                            ("prazo-vencido", "Prazo venceu"), ("bloqueado", "Bloqueado"), ("sem-prazo", "Sem prazo: você decide")] {
                            let grp: Vec<&Value> = props.iter().filter(|p| p["criterio"] == crit).collect();
                            if grp.is_empty() {
                                continue;
                            }
                            println!("\n## {rot} ({})", grp.len());
                            for p in grp.iter().take(12) {
                                let para = p["para"].as_str().map(|x| format!(" -> {x}")).unwrap_or_default();
                                println!("- {} {} {}{para}  {}\n    {}", t(&p["id"]), t(&p["projeto"]), t(&p["de"]), cortar(&t(&p["titulo"]), 80), t(&p["texto"]));
                            }
                            if grp.len() > 12 {
                                println!("  … e mais {}", grp.len() - 12);
                            }
                        }
                        println!("\n`board revisao --aplicar --sim` move só os que têm critério mecânico (prazo futuro e em andamento).");
                        return Ok(());
                    }
                    let mec: Vec<&Value> = props.iter().filter(|p| p["mecanica"] == true).collect();
                    if mec.is_empty() {
                        println!("nada mecânico para aplicar");
                        return Ok(());
                    }
                    if !a.tem("--sim") && !a.tem("--dry-run") {
                        return Err(format!("quadro: {} cartões mudariam de semana. Confirme com --sim (ou veja antes com --dry-run). Nada foi gravado.", mec.len()));
                    }
                    let mut por: IndexMap<String, Vec<&Value>> = IndexMap::new();
                    for p in mec {
                        por.entry(t(&p["projeto"])).or_default().push(p);
                    }
                    for (proj, lista) in por {
                        // os cartões sem máscara: o que se grava é o título de verdade
                        let cheios = quadro::montar(amb, c, Some(&proj), None, false)?;
                        let mut ch = Vec::new();
                        for p in lista {
                            let k = quadro::achar_cartao(&cheios, &t(&p["id"]))?;
                            ch.push(quadro::mudanca(k, s(k, "status"), IndexMap::from([("semana".to_string(), t(&p["para"]))])));
                        }
                        let (feito, _) = g.aplicar(amb, c, &proj, &ch, true)?;
                        println!("{}{proj}: {} cartão(ões) -> {}", g.marca(), ch.len(), feito.path.display());
                    }
                }
            }
        }
        "move" | "add" | "discard" => {
            let proj = a.p(2, "o projeto")?;
            let cards = quadro::montar(amb, c, Some(proj), None, false)?;
            let prio = a.val("--prioridade").map(String::from);
            if prio.as_ref().is_some_and(|p| !PRIORIDADES.contains(&p.as_str())) {
                return Err(format!("prioridade inválida (use: {})", PRIORIDADES.join(", ")));
            }
            let etiquetas = a.tem("--etiqueta").then(|| a.varios("--etiqueta"));
            let coluna = |col: &str| {
                COLUNAS.iter().any(|x| x.0 == col).then_some(()).ok_or_else(|| format!("coluna inválida: {col} (use: {})", COLUNAS.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))
            };
            let ch: Vec<Mudanca> = match sub {
                "move" => {
                    let (id, col) = (a.p(3, "o id")?, a.p(4, "a coluna")?);
                    coluna(col)?;
                    let k = quadro::achar_cartao(&cards, id)?;
                    let mut campos = IndexMap::new();
                    if let Some(b) = a.val("--bloqueado-por").filter(|x| !x.is_empty()) {
                        campos.insert("bloqueado-por".to_string(), b.to_string());
                    }
                    campos.extend(quadro::campos_ao_mover(k, col));
                    vec![Mudanca { prioridade: prio, etiquetas, ..quadro::mudanca(k, col, campos) }]
                }
                "add" => {
                    let titulo = a.p(3, "o título")?;
                    let col = a.val("--coluna").unwrap_or("a-fazer");
                    coluna(col)?;
                    let agora = Local::now().format("%Y-%m-%dT%H:%M:%S%.6f");
                    let hash: String = Sha1::digest(format!("{proj}\0{titulo}\0{agora}").as_bytes()).iter().take(3).map(|x| format!("{x:02x}")).collect();
                    let mut campos = IndexMap::new();
                    for chave in ["origem", "responsavel"] {
                        if let Some(v) = a.val(&format!("--{chave}")).filter(|x| !x.is_empty()) {
                            campos.insert(chave.to_string(), v.to_string());
                        }
                    }
                    if let Some(p) = a.val("--prazo").filter(|x| !x.is_empty()) {
                        campos.insert("prazo".to_string(), data(semana::resolver_data(p, hoje))?);
                    }
                    vec![Mudanca { id: format!("m{hash}"), titulo: titulo.into(), col: col.into(), prioridade: prio, etiquetas: Some(etiquetas.unwrap_or_default()), campos }]
                }
                _ => {
                    let descartar = |k: &Cartao| quadro::mudanca(k, "descartado", IndexMap::new());
                    let ch: Vec<Mudanca> = if a.pos.len() > 3 {
                        a.pos[3..].iter().map(|i| quadro::achar_cartao(&cards, i).map(descartar)).collect::<Result<_, _>>()?
                    } else {
                        let dias: i64 = a.num("--older-than", quadro::TRIAGEM_DIAS)?;
                        cards.iter().filter(|k| s(k, "status") == "triagem" && k["idade_dias"].as_i64().unwrap_or(0) >= dias).map(descartar).collect()
                    };
                    if ch.is_empty() {
                        println!("nada para descartar");
                        return Ok(());
                    }
                    if !a.tem("--sim") && !a.tem("--dry-run") {
                        return Err(format!("quadro: {} cartões iriam para Descartado em {proj}. Confirme com --sim (ou veja antes com --dry-run). Nada foi gravado.", ch.len()));
                    }
                    ch
                }
            };
            let (feito, aberto) = g.aplicar(amb, c, proj, &ch, a.tem("--sem-propagar"))?;
            println!("{}{} cartão(ões) -> {}", g.marca(), ch.len(), feito.path.display());
            if sub == "add" {
                println!("id: {}", ch[0].id);
            }
            feito.efeitos.iter().for_each(|e| println!("  {e}"));
            if a.tem("--dry-run") {
                if aberto {
                    println!("{}", cortar(&feito.texto, 1500));
                } else {
                    println!("(texto omitido: vault restrito; rode na pasta dele)");
                }
            }
        }
        _ => return Err(format!("subcomando de quadro desconhecido: {sub}")),
    }
    Ok(())
}
