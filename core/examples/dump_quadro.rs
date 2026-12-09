//! Monta o quadro, aplica um roteiro de mudanças e imprime em JSON (tests/paridade_quadro.py).
use cemv_core::{indice::*, quadro::*};
use indexmap::IndexMap;
use serde_json::{json, Value};

fn main() {
    let a = Ambiente::do_sistema();
    let (c, _) = indexar(&a, false).unwrap();
    let todos = montar(&a, &c, None, None, true).unwrap();
    let outro = montar(&a, &c, None, Some("proj_a"), false).unwrap();
    let mut passos = Vec::new();
    for passo in ["mover", "mover2", "descartar", "manual", "sensivel", "simular"] {
        let proj = if passo == "sensivel" { "proj_res" } else { "proj_a" };
        let cards = montar(&a, &c, Some(proj), None, false).unwrap();
        let abertos: Vec<&Cartao> = cards.iter().filter(|k| s(k, "tipo") == "todo" && s(k, "status") != "feito").collect();
        let mut op = Opcoes::default();
        let m = match passo {
            "mover" => {
                let mut campos = campos_ao_mover(abertos[0], "feito");
                campos.insert("bloqueado-por".into(), "cabc".into());
                let mut m = mudanca(abertos[0], "feito", campos);
                m.prioridade = Some("P1".into());
                m.etiquetas = Some(vec!["api".into()]);
                vec![m]
            }
            "mover2" => vec![mudanca(abertos[0], "fazendo", IndexMap::from([("prazo".to_string(), "2026-12-20".to_string())]))],
            "descartar" => vec![mudanca(abertos[1], "descartado", IndexMap::new())],
            "manual" => vec![Mudanca { id: "m123456".into(), titulo: "Cartão à mão".into(), col: "a-fazer".into(), ..Default::default() }],
            "sensivel" => vec![mudanca(abertos[0], "feito", IndexMap::new())],
            _ => {
                op.simular = true;
                vec![mudanca(abertos[0], "feito", IndexMap::new())]
            }
        };
        passos.push(match aplicar(&a, &c, proj, &m, &op) {
            Ok(g) => json!({"texto": g.texto, "efeitos": g.efeitos}),
            Err(e) => json!({"erro": e}),
        });
    }
    let fim = montar(&a, &c, None, None, false).unwrap();
    let ready: Vec<&str> = prontos(&fim).iter().map(|k| s(k, "id")).collect();
    let fmt: Vec<String> = fim.iter().map(formatar).collect();
    println!("{}", json!({"todos": todos, "outro": outro, "passos": passos, "fim": fim, "prontos": ready, "fmt": fmt}));
    let _: Value = json!(null);
}
