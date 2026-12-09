//! Semana, prazo e janelas do quadro (decisão 012). Porte de `scripts/semana.py`.
//! Funções puras: `hoje` entra como parâmetro.

use crate::quadro::{b, s, Cartao};
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde_json::{json, Value};

pub const ALERTA_DIAS: i64 = 3;
pub const BACKLOG: &str = "backlog";
pub const JANELAS: &[(&str, &str)] = &[("atrasadas", "Atrasadas"), ("hoje", "Hoje"), ("esta-semana", "Esta semana"),
    ("proxima-semana", "Próxima semana"), ("adiante", "Mais adiante"), ("sem-prazo", "Sem prazo")];

pub fn parse_data(s: &str) -> Option<NaiveDate> {
    let t: String = s.chars().take(10).collect();
    let b = t.as_bytes();
    let formato = b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    if !formato {
        return None;
    }
    NaiveDate::from_ymd_opt(t[..4].parse().ok()?, t[5..7].parse().ok()?, t[8..].parse().ok()?)
}

pub fn semana_iso(d: NaiveDate) -> String {
    let w = d.iso_week();
    format!("{}-W{:02}", w.year(), w.week())
}

/// Segunda-feira da semana `AAAA-Www`.
pub fn inicio(sem: &str) -> Option<NaiveDate> {
    let (ano, num) = sem.split_once("-W")?;
    let digitos = |s: &str, n: usize| s.len() == n && s.bytes().all(|c| c.is_ascii_digit());
    if !digitos(ano, 4) || !digitos(num, 2) {
        return None;
    }
    NaiveDate::from_isoywd_opt(ano.parse().ok()?, num.parse().ok()?, Weekday::Mon)
}

pub fn deslocar(sem: &str, n: i64) -> Option<String> {
    Some(semana_iso(inicio(sem)? + Duration::weeks(n)))
}

pub fn rotulo(sem: &str) -> Option<String> {
    let a = inicio(sem)?;
    let b = a + Duration::days(6);
    Some(if a.month() == b.month() {
        format!("{:02} a {:02}/{:02}", a.day(), b.day(), b.month())
    } else {
        format!("{:02}/{:02} a {:02}/{:02}", a.day(), a.month(), b.day(), b.month())
    })
}

/// (flag, dias, texto). Sem prazo nunca atrasa.
pub fn situacao(prazo: &str, hoje: NaiveDate, alerta: i64) -> (&'static str, Option<i64>, String) {
    let Some(d) = parse_data(prazo) else {
        return ("sem-prazo", None, "sem prazo".into());
    };
    let dias = (d - hoje).num_days();
    if dias < 0 {
        let n = -dias;
        let s = if n == 1 { "" } else { "s" };
        ("atrasado", Some(n), format!("atrasado há {n} dia{s}"))
    } else if dias == 0 {
        ("hoje", Some(0), "vence hoje".into())
    } else if dias <= alerta {
        let t = if dias == 1 { "vence amanhã".into() } else { format!("vence em {dias} dias") };
        ("chegando", Some(dias), t)
    } else {
        ("no-prazo", Some(dias), format!("no prazo ({dias} dias)"))
    }
}

pub fn janela(prazo: &str, hoje: NaiveDate) -> &'static str {
    let Some(d) = parse_data(prazo) else { return "sem-prazo" };
    if d < hoje {
        return "atrasadas";
    }
    if d == hoje {
        return "hoje";
    }
    let (sh, sd) = (semana_iso(hoje), semana_iso(d));
    if sd == sh {
        "esta-semana"
    } else if Some(sd) == deslocar(&sh, 1) {
        "proxima-semana"
    } else {
        "adiante"
    }
}

/// `esta`, `proxima`, `anterior`, `backlog`, `AAAA-Www` ou `Www` (ano de hoje).
pub fn resolver_semana(txt: &str, hoje: NaiveDate) -> Result<String, String> {
    let mut t = txt.trim().to_lowercase();
    let atual = semana_iso(hoje);
    match t.as_str() {
        "esta" | "atual" => return Ok(atual),
        "proxima" | "próxima" => return Ok(deslocar(&atual, 1).unwrap_or(atual)),
        "anterior" => return Ok(deslocar(&atual, -1).unwrap_or(atual)),
        BACKLOG => return Ok(t),
        _ => {}
    }
    if let Some(n) = t.strip_prefix('w').filter(|n| (1..=2).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit())) {
        t = format!("{}-W{:02}", hoje.year(), n.parse::<u32>().unwrap_or(0));
    }
    let t = t.to_uppercase();
    inicio(&t).ok_or_else(|| format!("semana inválida: '{t}' (use AAAA-Www, esta, proxima, anterior ou backlog)"))?;
    Ok(t)
}

/// ISO, `hoje`, `amanha`, `+Nd` ou `fim-da-semana`.
pub fn resolver_data(txt: &str, hoje: NaiveDate) -> Result<NaiveDate, String> {
    let t = txt.trim().to_lowercase();
    let mais = t.strip_prefix('+').and_then(|x| x.strip_suffix('d')).filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    let d = match t.as_str() {
        "hoje" => Some(hoje),
        "amanha" | "amanhã" => hoje.succ_opt(),
        "fim-da-semana" => inicio(&semana_iso(hoje)).map(|i| i + Duration::days(6)),
        _ => match mais {
            Some(n) => n.parse().ok().and_then(Duration::try_days).and_then(|n| hoje.checked_add_signed(n)),
            None => parse_data(&t).filter(|_| t.len() == 10),
        },
    };
    d.ok_or_else(|| format!("data inválida: '{txt}' (use AAAA-MM-DD, hoje, amanha, +3d ou fim-da-semana)"))
}

fn semana_do_texto(t: &str) -> Option<String> {
    parse_data(t).map(semana_iso)
}

fn fechado(k: &Cartao) -> bool {
    ["feito", "descartado"].contains(&s(k, "status"))
}

/// Semanas em que há registro: cartão que surgiu, foi planejado ou foi concluído nelas.
pub fn com_registro(cards: &[Cartao]) -> std::collections::BTreeSet<String> {
    cards.iter().filter(|k| !b(k, "fora_calendario")).flat_map(|k| {
        let ef = Some(s(k, "semana_ef").to_string()).filter(|x| !x.is_empty());
        let feito = (s(k, "status") == "feito").then(|| semana_do_texto(s(k, "feito_em"))).flatten();
        [ef, feito]
    }).flatten().collect()
}

/// A semana mais recente em que há registro (surgiu, planejado ou concluído).
pub fn ultima_semana(cards: &[Cartao]) -> Option<String> {
    com_registro(cards).into_iter().next_back()
}

/// Todas as semanas, da mais antiga com registro até a próxima de hoje (ou do último registro), contíguas e em ordem.
pub fn semanas_do_calendario(cards: &[Cartao], hoje: NaiveDate, limite: usize) -> Vec<String> {
    let atual = semana_iso(hoje);
    let mut regs = com_registro(cards);
    regs.extend(deslocar(&atual, 1));
    regs.insert(atual);
    let (Some(ini), Some(mut s)) = (regs.iter().next().cloned(), regs.iter().next_back().cloned()) else { return vec![] };
    let mut out = Vec::new();
    while s >= ini && out.len() < limite {
        out.push(s.clone());
        match deslocar(&s, -1) {
            Some(x) => s = x,
            None => break,
        }
    }
    out.reverse();
    out
}

/// (abertas, feitas) da semana.
pub fn da_semana<'a>(cards: &'a [Cartao], sem: &str) -> (Vec<&'a Cartao>, Vec<&'a Cartao>) {
    let abertas = cards.iter().filter(|k| !fechado(k) && s(k, "semana_ef") == sem && s(k, "oculto").is_empty()).collect();
    let feitas = cards.iter().filter(|k| s(k, "status") == "feito" && !b(k, "fora_calendario") && semana_do_texto(s(k, "feito_em")).as_deref() == Some(sem)).collect();
    (abertas, feitas)
}

/// Quantos cartões abertos foram planejados (semana explícita) nesta semana.
pub fn carga(cards: &[Cartao], sem: &str) -> usize {
    cards.iter().filter(|k| b(k, "planejado") && s(k, "semana_ef") == sem && !fechado(k)).count()
}

/// Revisão semanal: abertos de semanas passadas. Propõe, nunca move. `mecanica` pode ser aplicada sem decidir nada.
pub fn propostas_revisao(cards: &[Cartao], hoje: NaiveDate) -> Vec<Value> {
    let atual = semana_iso(hoje);
    cards.iter().filter(|k| !fechado(k) && s(k, "oculto").is_empty() && !b(k, "backlog") && !s(k, "semana_ef").is_empty() && s(k, "semana_ef") < atual.as_str()).map(|k| {
        let d = parse_data(s(k, "prazo"));
        let status = s(k, "status");
        let (criterio, para, mecanica, texto) = match d {
            Some(d) if d >= hoje => ("prazo-futuro", json!(semana_iso(d)), true, format!("o prazo ({d}) cai em {}", semana_iso(d))),
            _ if status == "fazendo" || status == "revisao" => ("em-andamento", json!(atual), true, "está em andamento: segue na semana atual".into()),
            _ if status == "bloqueado" => ("bloqueado", Value::Null, false, "bloqueado: fica onde está, com a flag".into()),
            Some(d) => ("prazo-vencido", json!(atual), false, format!("prazo venceu em {d}: replanejar com novo prazo, ou descartar")),
            None => ("sem-prazo", Value::Null, false, "sem prazo: escolha entre semana atual, backlog ou descartar".into()),
        };
        json!({"id": s(k, "id"), "projeto": s(k, "projeto"), "titulo": s(k, "titulo"), "de": s(k, "semana_ef"),
               "criterio": criterio, "para": para, "mecanica": mecanica, "texto": texto})
    }).collect()
}
