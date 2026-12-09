//! Semana, prazo e janelas do quadro (decisão 012). Porte de `scripts/semana.py`.
//! Funções puras: `hoje` entra como parâmetro.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

pub const ALERTA_DIAS: i64 = 3;
pub const BACKLOG: &str = "backlog";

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
