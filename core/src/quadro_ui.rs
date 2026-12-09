//! Dados e ações da tela do Quadro (a interface não grava nada sozinha: tudo passa pelas mesmas travas do `cemv board`).
//! Porte de `board_payload`, `validar_msg` e `_board_msg` da interface antiga.

use crate::indice::Ambiente;
use crate::quadro::{self, s, Cartao, Mudanca, COLUNAS};
use crate::semana;
use chrono::{Local, NaiveDate};
use indexmap::IndexMap;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};

const SEMANAS_MAX: usize = 80;

fn fechado(k: &Cartao) -> bool {
    ["feito", "descartado"].contains(&s(k, "status"))
}

fn sem_segredo(cards: &[Cartao]) -> Vec<Value> {
    cards.iter().map(|k| {
        let mut m = k.clone();
        m.shift_remove("sens");
        m.shift_remove("policy");
        Value::Object(m)
    }).collect()
}

/// Tudo o que a tela precisa. `projeto` vazio = todos os projetos (então um projeto restrito não mostra texto dele).
pub fn dados(a: &Ambiente, c: &Connection, projeto: Option<&str>, hoje: NaiveDate) -> Result<Value, String> {
    if let Some(p) = projeto {
        quadro::vault_de(c, p).ok_or_else(|| format!("projeto desconhecido: {p}"))?;
        if quadro::modo(c, p) == "off" {
            return Ok(json!({"project": p, "desligado": true}));
        }
    }
    let cards = quadro::montar(a, c, projeto, projeto, false)?;
    let semanas = semana::semanas_do_calendario(&cards, hoje, SEMANAS_MAX);
    let rotulos: Map<String, Value> = semanas.iter().map(|w| (w.clone(), json!(semana::rotulo(w).unwrap_or_default()))).collect();
    let mut projetos: Vec<&str> = cards.iter().map(|k| s(k, "projeto")).collect();
    projetos.sort_unstable();
    projetos.dedup();
    let mut base = json!({
        "project": projeto.unwrap_or(""), "triagem_dias": quadro::TRIAGEM_DIAS, "hoje": hoje.to_string(),
        "semana_hoje": semana::semana_iso(hoje), "ultima_semana": semana::ultima_semana(&cards), "semanas": semanas, "rotulos": rotulos,
        "janelas": semana::JANELAS.iter().map(|(j, r)| json!([j, r])).collect::<Vec<_>>(),
        "capacidade": projeto.map_or(0, |p| quadro::config(c, p).1), "projetos": projetos,
        "colunas": COLUNAS.iter().map(|(k, r)| json!([k, r])).collect::<Vec<_>>(), "cartoes": sem_segredo(&cards),
    });
    if projeto.is_none() {
        let mut resumo: std::collections::BTreeMap<&str, Map<String, Value>> = Default::default();
        for k in &cards {
            let e = resumo.entry(s(k, "projeto")).or_insert_with(|| COLUNAS.iter().map(|(c, _)| (c.to_string(), json!(0))).collect());
            if let Some(n) = e.get_mut(s(k, "status")) {
                *n = json!(n.as_u64().unwrap_or(0) + 1);
            }
        }
        base["resumo"] = json!(resumo);
    }
    Ok(base)
}

fn texto<'a>(m: &'a Value, campo: &str) -> &'a str {
    m.get(campo).and_then(Value::as_str).unwrap_or("")
}

/// Valida num ponto só a mensagem da interface. -> texto do erro, ou None se está certa.
pub fn validar(m: &Value) -> Option<String> {
    if !m.is_object() {
        return Some("mensagem inválida da interface (não é um objeto).".into());
    }
    let op = texto(m, "op");
    let obrigatorios: &[&str] = match op {
        "move" => &["project", "id", "col"],
        "plan" | "prazo" => &["project", "id"],
        "add" => &["project", "titulo", "col"],
        "discard-old" => &["project"],
        _ => return Some(format!("ação desconhecida da interface: {op:?}.")),
    };
    for campo in obrigatorios {
        if texto(m, campo).trim().is_empty() {
            return Some(format!("ação {op:?} sem o campo obrigatório {campo:?}."));
        }
    }
    if matches!(op, "move" | "add") && !COLUNAS.iter().any(|x| x.0 == texto(m, "col")) {
        return Some(format!("coluna desconhecida: {:?}.", texto(m, "col")));
    }
    if let Some(o) = m.get("order") {
        if !o.as_array().is_some_and(|l| l.iter().all(Value::is_string)) {
            return Some("ordem inválida: esperava uma lista de ids.".into());
        }
    }
    if op == "discard-old" {
        for campo in ["days", "n"] {
            if m.get(campo).is_some_and(|v| v.as_i64().is_none()) {
                return Some(format!("campo {campo:?} não é um número."));
            }
        }
    }
    None
}

fn achar<'a>(cards: &'a [Cartao], id: &str) -> Option<&'a Cartao> {
    cards.iter().find(|k| s(k, "id") == id)
}

fn gravar(a: &Ambiente, c: &Connection, proj: &str, ch: &[Mudanca], ordem: Option<(&str, Vec<String>)>, pronto: String, confirmo: bool) -> Result<Value, String> {
    let op = quadro::Opcoes { confirmo, ordem: ordem.into_iter().map(|(k, v)| (k.to_string(), v)).collect(), ..Default::default() };
    match quadro::aplicar(a, c, proj, ch, &op) {
        Ok(_) => Ok(json!({"mensagem": pronto})),
        // vault sensível ou versionado: a tela pergunta e repete com confirmo
        Err(e) if !confirmo && e.contains("confirmação explícita") => Ok(json!({"confirmar":
            format!("Gravar o quadro de {proj}? Este vault é sensível ou versionado. O arquivo quadro.md será criado ou alterado nele; o anterior ganha backup fora do vault.")})),
        Err(e) => Err(e),
    }
}

/// Executa uma ação. `confirmo` só vale depois de a tela perguntar ao dono.
pub fn acao(a: &Ambiente, c: &Connection, m: &Value, confirmo: bool, hoje: NaiveDate) -> Result<Value, String> {
    if let Some(e) = validar(m) {
        return Err(e);
    }
    let (op, proj) = (texto(m, "op"), texto(m, "project"));
    match op {
        "move" => {
            let cards = quadro::montar(a, c, Some(proj), Some(proj), false)?;
            let k = achar(&cards, texto(m, "id")).ok_or("Cartão não encontrado; atualize o quadro.")?;
            let col = texto(m, "col");
            let mut campos: IndexMap<String, String> = IndexMap::new();
            if let Some(b) = m.get("bloqueado_por") {
                campos.insert("bloqueado-por".into(), b.as_str().unwrap_or("").to_string());
            }
            campos.extend(quadro::campos_ao_mover(k, col));
            let prio = m.get("prioridade").map(|p| p.as_str().unwrap_or("").to_string());
            if prio.as_deref().is_some_and(|p| !p.is_empty() && !quadro::PRIORIDADES.contains(&p)) {
                return Err("prioridade inválida (use P0, P1, P2 ou P3).".into());
            }
            let mut ch = vec![Mudanca { prioridade: prio, ..quadro::mudanca(k, col, campos) }];
            let mut ordem = None;
            if let Some(ids) = m.get("order").and_then(Value::as_array).filter(|l| !l.is_empty()) {
                let ids: Vec<String> = ids.iter().filter_map(|i| i.as_str().map(String::from)).collect();
                for oid in ids.iter().filter(|i| i.as_str() != s(k, "id")) {
                    if let Some(o) = achar(&cards, oid) {
                        ch.push(quadro::mudanca(o, s(o, "status"), IndexMap::new()));
                    }
                }
                ordem = Some((col, ids));
            }
            gravar(a, c, proj, &ch, ordem, format!("Movido para {}.", quadro::rotulo_coluna(col)), confirmo)
        }
        "plan" | "prazo" => {
            let cards = quadro::montar(a, c, Some(proj), Some(proj), true)?;
            let k = achar(&cards, texto(m, "id")).filter(|k| !fechado(k)).ok_or("Cartão não encontrado ou já concluído; atualize o quadro.")?;
            let mut col = s(k, "status").to_string();
            let mut campos: IndexMap<String, String> = IndexMap::new();
            let pz = texto(m, "prazo");
            let data = |t: &str| semana::resolver_data(t, hoje).map(|d| d.to_string());
            let pronto = if op == "plan" {
                let sem = semana::resolver_semana(texto(m, "semana"), hoje)?;
                campos.insert("semana".into(), sem.clone());
                if !pz.is_empty() {
                    campos.insert("prazo".into(), data(pz)?);
                } else if sem != semana::BACKLOG && s(k, "prazo").is_empty() {
                    if let Some(i) = semana::inicio(&sem) {
                        campos.insert("prazo".into(), (i + chrono::Duration::days(6)).to_string());
                    }
                }
                if col == "triagem" {
                    col = "a-fazer".into();
                }
                if sem == semana::BACKLOG {
                    "Movido para o backlog.".to_string()
                } else {
                    let p = campos.get("prazo").map(String::as_str).filter(|x| !x.is_empty()).or(Some(s(k, "prazo")).filter(|x| !x.is_empty())).unwrap_or("sem prazo");
                    format!("Planejado para {sem} (prazo {p}).")
                }
            } else {
                let v = if pz.is_empty() { String::new() } else { data(pz)? };
                let r = if v.is_empty() { "Prazo removido.".to_string() } else { format!("Prazo definido: {v}.") };
                campos.insert("prazo".into(), v);
                r
            };
            gravar(a, c, proj, &[quadro::mudanca(k, &col, campos)], None, pronto, confirmo)
        }
        "add" => {
            let titulo = texto(m, "titulo").trim();
            if titulo.is_empty() {
                return Err("Informe o título e a coluna.".into());
            }
            let prio = Some(texto(m, "prioridade").to_string()).filter(|p| !p.is_empty());
            if prio.as_deref().is_some_and(|p| !quadro::PRIORIDADES.contains(&p)) {
                return Err("prioridade inválida (use P0, P1, P2 ou P3).".into());
            }
            let agora = Local::now().format("%Y-%m-%dT%H:%M:%S%.6f");
            let hash: String = Sha1::digest(format!("{proj}\0{titulo}\0{agora}").as_bytes()).iter().take(3).map(|x| format!("{x:02x}")).collect();
            let ch = Mudanca { id: format!("m{hash}"), titulo: titulo.into(), col: texto(m, "col").into(), prioridade: prio, etiquetas: Some(vec![]), campos: IndexMap::new() };
            gravar(a, c, proj, &[ch], None, "Cartão criado.".into(), confirmo)
        }
        _ => {
            let dias = m.get("days").and_then(Value::as_i64).unwrap_or(quadro::TRIAGEM_DIAS);
            let cards = quadro::montar(a, c, Some(proj), Some(proj), false)?;
            let ch: Vec<Mudanca> = cards.iter().filter(|k| s(k, "status") == "triagem" && k["idade_dias"].as_i64().unwrap_or(0) >= dias)
                .map(|k| quadro::mudanca(k, "descartado", IndexMap::new())).collect();
            let n = ch.len();
            gravar(a, c, proj, &ch, None, format!("{n} cartões descartados. As notas de origem não foram alteradas."), confirmo)
        }
    }
}

/// `dados` com a data de hoje.
pub fn dados_agora(a: &Ambiente, c: &Connection, projeto: Option<&str>) -> Result<Value, String> {
    dados(a, c, projeto, Local::now().date_naive())
}

/// `acao` com a data de hoje.
pub fn acao_agora(a: &Ambiente, c: &Connection, m: &Value, confirmo: bool) -> Result<Value, String> {
    acao(a, c, m, confirmo, Local::now().date_naive())
}
