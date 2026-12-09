use cemv_core::{indice::*, quadro_ui};
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn escrever(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

#[test]
fn acoes_do_quadro_gravam_so_no_quadro_e_validam_a_entrada() {
    let base = std::env::temp_dir().join(format!("cemv-qui-{}", std::process::id()));
    let home = base.join("home");
    let v = home.join("dev/app-loja/app-lojaSecondBrain");
    escrever(&v.join("_secondbrain.md"), "---\nschema: 2\npapeis:\n  devtrack: devtrack/\n---\n");
    escrever(&v.join("devtrack/2026-12-08 - S1.md"), "---\ntipo: devtrack\ndata: 2026-12-08\n---\n# Sessão\n\n- [ ] Implementar o carrinho de compras com cupom\n");
    let amb = Ambiente { home: home.clone(), banco: base.join("x.db") };
    let hoje = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
    let ver = || {
        let (c, _) = indexar(&amb, false).unwrap();
        quadro_ui::dados(&amb, &c, Some("app-loja"), hoje).unwrap()
    };
    let agir = |m: Value| {
        let (c, _) = indexar(&amb, false).unwrap();
        quadro_ui::acao(&amb, &c, &m, false, hoje)
    };

    let d = ver();
    assert_eq!(d["semana_hoje"], "2026-W50");
    assert!(d["semanas"].as_array().unwrap().iter().any(|w| w == "2026-W51"), "inclui a próxima semana");
    assert!(d["cartoes"][0].get("sens").is_none(), "o segredo da política não vai para a tela");
    let id = d["cartoes"][0]["id"].as_str().unwrap().to_string();

    assert!(quadro_ui::validar(&json!({"op": "move", "project": "p", "id": "x", "col": "inexistente"})).unwrap().contains("coluna"));
    assert!(quadro_ui::validar(&json!({"op": "apagar"})).is_some());
    assert!(quadro_ui::validar(&json!("texto")).is_some());

    let r = agir(json!({"op": "add", "project": "app-loja", "titulo": "Cartão novo", "col": "a-fazer", "prioridade": "P1"})).unwrap();
    assert_eq!(r["mensagem"], "Cartão criado.");
    let r = agir(json!({"op": "move", "project": "app-loja", "id": id, "col": "fazendo", "prioridade": "P0"})).unwrap();
    assert_eq!(r["mensagem"], "Movido para Fazendo.");
    let r = agir(json!({"op": "plan", "project": "app-loja", "id": id, "semana": "2026-W51"})).unwrap();
    assert!(r["mensagem"].as_str().unwrap().starts_with("Planejado para 2026-W51"));
    let r = agir(json!({"op": "prazo", "project": "app-loja", "id": id, "prazo": "2026-12-20"})).unwrap();
    assert_eq!(r["mensagem"], "Prazo definido: 2026-12-20.");
    assert!(agir(json!({"op": "prazo", "project": "app-loja", "id": id, "prazo": "ontem-talvez"})).is_err());
    assert!(agir(json!({"op": "move", "project": "app-loja", "id": "naoexiste", "col": "feito"})).is_err());

    let d = ver();
    let k = d["cartoes"].as_array().unwrap().iter().find(|k| k["id"] == id.as_str()).unwrap();
    assert_eq!((k["status"].as_str(), k["prioridade"].as_str(), k["prazo"].as_str()), (Some("fazendo"), Some("P0"), Some("2026-12-20")));
    assert!(fs::read_to_string(v.join("quadro.md")).unwrap().contains("Cartão novo"));
    assert_eq!(fs::read_to_string(v.join("devtrack/2026-12-08 - S1.md")).unwrap(), "---\ntipo: devtrack\ndata: 2026-12-08\n---\n# Sessão\n\n- [ ] Implementar o carrinho de compras com cupom\n", "mover para Fazendo não mexe na nota");

    let r = agir(json!({"op": "move", "project": "app-loja", "id": id, "col": "feito"})).unwrap();
    assert_eq!(r["mensagem"], "Movido para Feito.");
    assert!(fs::read_to_string(v.join("devtrack/2026-12-08 - S1.md")).unwrap().contains("[x] Implementar o carrinho"), "concluir marca a caixa de origem");
    let (c, _) = indexar(&amb, false).unwrap();
    assert!(quadro_ui::dados(&amb, &c, None, hoje).unwrap()["resumo"]["app-loja"]["feito"].as_u64().unwrap() >= 1);
    fs::remove_dir_all(base).unwrap();
}
