//! Indexa o HOME temporário e despeja banco e buscas em JSON (tests/paridade_indice.py).
use cemv_core::{busca::*, indice::*};
use serde_json::{json, Value};

fn main() {
    let v: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let a = Ambiente::do_sistema();
    let (c, _) = indexar(&a, false).unwrap();
    let mut buscas = Vec::new();
    for q in v["consultas"].as_array().unwrap() {
        let q = q.as_str().unwrap();
        let h = hibrida(&c, q, 6, &Filtro::default()).unwrap();
        buscas.push(h.iter().map(|h| json!([referencia(&h.row), format!("{:.9}", h.score), formatar(h, q, Some("proj_a"), false, false, 1)])).collect::<Vec<_>>());
    }
    println!("{}", json!({"buscas": buscas}));
}
