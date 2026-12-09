//! Imprime o JSON que as telas do CEMV recebem. Uso: cargo run --example dump_quadro_ui <home> [projeto]
use cemv_core::{consultas, indice::*, notas_ui, painel, quadro_ui, specs_ui};
use serde_json::json;

fn main() {
    let mut a = std::env::args().skip(1);
    let home = std::path::PathBuf::from(a.next().expect("home"));
    let projeto = a.next().filter(|p| !p.is_empty());
    let amb = Ambiente { banco: home.join("indice.db"), home };
    let (c, _) = indexar(&amb, false).unwrap();
    let quem = consultas::Quem { atual: projeto.as_deref(), sem_politica: false };
    let nota = notas_ui::buscar(&c, "", "todos", None, false).unwrap();
    let regras = notas_ui::buscar(&c, "cupom regras", "todos", None, false).unwrap()["notas"].as_array().unwrap().iter().find(|n| n["title"] == "Regras do cupom").map(|n| n["id"].as_i64().unwrap()).unwrap_or(0);
    let id = nota["notas"][0]["id"].as_i64().unwrap();
    println!("{}", json!({
        "quadro": quadro_ui::dados_agora(&amb, &c, projeto.as_deref()).unwrap(),
        "specs": specs_ui::dados(&amb, &c, projeto.as_deref()).unwrap(),
        "inicio": painel::inicio(&amb, &c, projeto.as_deref().unwrap_or("app-loja")).unwrap(),
        "insights": consultas::insights(&amb, &c, "30d", 14, quem).unwrap(),
        "notas": nota, "nota": notas_ui::ler(&c, id).unwrap(), "regras": notas_ui::ler(&c, regras).unwrap_or(json!(null)),
    }));
}
