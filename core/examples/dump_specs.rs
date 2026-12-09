//! Roda um roteiro de specs e imprime em JSON (tests/paridade_specs.py).
use cemv_core::{indice::Ambiente, specs::*};
use serde_json::{json, Value};
use std::path::Path;

fn main() {
    let v: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let a = Ambiente::do_sistema();
    let vault = Path::new(v["vault"].as_str().unwrap());
    let altera: Vec<bool> = v["comandos"].as_array().unwrap().iter().map(|c| altera_estado(c.as_str().unwrap())).collect();
    let spec = achar(vault, "1").unwrap();
    let mut passos = Vec::new();
    let verif = |sim: bool| verificar(&a, vault, &spec, None, sim, true, 2, &mut |_, _| {}).unwrap();
    passos.push(json!(situacao(&a, vault, None)));
    passos.push(json!(verif(false)));
    let ap: Vec<Value> = ["true", "test -f src.txt", "rm x"].iter().map(|c| json!(aprovar(&a, vault, c))).collect();
    passos.push(json!(ap.iter().map(|r| r.get("Ok").is_some()).collect::<Vec<_>>()));
    passos.push(json!(verif(false)));
    passos.push(json!(verif(true)));
    std::fs::write(vault.parent().unwrap().join("src.txt"), "mudou").unwrap();
    passos.push(json!(situacao(&a, vault, None)));
    passos.push(json!(std::fs::read_to_string(&spec).unwrap()));
    println!("{}", json!({"altera": altera, "passos": passos}));
}
