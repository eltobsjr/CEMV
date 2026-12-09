//! Saída tabulada para comparar com o Python (tests/paridade_semana.py).
use cemv_core::semana::*;
use chrono::{Duration, NaiveDate};

fn main() {
    let base = NaiveDate::from_ymd_opt(2024, 12, 20).unwrap();
    for i in 0..800 {
        let hoje = base + Duration::days(i);
        let s = semana_iso(hoje);
        println!("S\t{hoje}\t{s}\t{}\t{}", rotulo(&s).unwrap(), deslocar(&s, 1).unwrap());
        for k in [-9, -1, 0, 1, 2, 3, 4, 7, 15, 40] {
            let p = (hoje + Duration::days(k)).to_string();
            let (f, d, t) = situacao(&p, hoje, ALERTA_DIAS);
            println!("P\t{hoje}\t{p}\t{f}\t{}\t{t}\t{}", d.map_or("-".into(), |v| v.to_string()), janela(&p, hoje));
        }
    }
}
