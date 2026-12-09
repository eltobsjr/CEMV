//! Entrada e saída em JSON para tests/paridade_vault.py.
use cemv_core::vault::*;
use serde_json::{json, Value};
use std::path::Path;

fn main() {
    let v: Value = serde_json::from_reader(std::io::stdin()).unwrap();
    let lista = |k: &str| v[k].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>();
    let manifestos: Vec<Value> = lista("manifestos").iter().map(|t| {
        let m = manifesto(t);
        json!([m.sens, m.crossmem, m.tdd_hook, m.quadro_modo, m.backup, m.versionado, m.quadro, m.global, m.invalidos,
               m.quadro_alerta, m.quadro_capacidade, politica(&m.sens, &m.crossmem)])
    }).collect();
    let seg: Vec<Value> = lista("textos").iter().map(|t| json!([segredos(t, false), segredos(t, true)])).collect();
    let raiz = Path::new(v["raiz"].as_str().unwrap());
    let extra = lista("extra").into_iter().collect();
    let vaults = achar_vaults(raiz, 6, &extra);
    let md = arquivos_md(raiz);
    println!("{}", json!({"manifestos": manifestos, "segredos": seg, "vaults": vaults, "md": md}));
}
