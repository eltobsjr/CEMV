//! Lê cenários JSON na entrada e imprime os resultados (tests/paridade_pend.py).
use cemv_core::pend::*;
use serde_json::{json, Value};

fn main() {
    let v: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let s = |x: &Value| x.as_str().unwrap().to_string();
    let textos: Vec<String> = v["textos"].as_array().unwrap().iter().map(s).collect();
    let unit: Vec<Value> = textos
        .iter()
        .map(|t| json!([marcada(t), limpa_marcador(t), risco(t), tokens(t), ruido(t, "devtrack"), ruido(t, "feature")]))
        .collect();
    let mut proj = Vec::new();
    for c in v["projetos"].as_array().unwrap() {
        let caixas: Vec<Caixa> = c["caixas"].as_array().unwrap().iter().map(|r| Caixa {
            text: s(&r["text"]), checked: r["checked"].as_bool().unwrap(), data: s(&r["data"]),
            rel: s(&r["rel"]), kind: s(&r["kind"]), line: r["line"].as_i64().unwrap(),
        }).collect();
        let vivos: Vec<String> = c["vivos"].as_array().unwrap().iter().map(s).collect();
        let p = Projeto::new(&caixas, c["ultimo"].as_str().unwrap(), &vivos);
        for r in &caixas {
            let (e, ev, sim) = p.classificar(&r.text, &r.data, &r.rel);
            proj.push(json!([e, ev, format!("{sim:.9}")]));
        }
    }
    println!("{}", json!({"unit": unit, "proj": proj}));
}
