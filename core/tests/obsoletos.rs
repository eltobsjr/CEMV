//! Projeto sintético em HOME temporário.
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn aponta_so_o_que_tem_evidencia_e_idade_nao_conta() {
    let home = std::env::temp_dir().join(format!("cemv-obs-{}", std::process::id()));
    let projeto = home.join("dev/app-loja");
    let v = projeto.join("app-lojaSecondBrain");
    fs::create_dir_all(v.join("decisions")).unwrap();
    fs::create_dir_all(projeto.join("core/src")).unwrap();
    fs::write(projeto.join("core/src/existe.rs"), "").unwrap();
    fs::write(projeto.join("core/Cargo.toml"), "[package]\nversion = \"9.0\"\n\n[dependencies]\nserde = { version = \"2.1\" }\n").unwrap();
    fs::write(v.join("_secondbrain.md"), "---\nschema: 2\npapeis:\n  decisoes: decisions/\n---\n").unwrap();
    let nota = |nome: &str, fm: &str, corpo: &str| fs::write(v.join(format!("decisions/{nome}.md")), format!("---\ntipo: decisao\n{fm}---\n# {nome}\n{corpo}\n")).unwrap();
    nota("001 - Antiga e correta", "data: 2001-01-01\nstatus: aceita\n", "Ver `src/existe.rs`.");
    nota("002 - Vencida", "valido-ate: 2001-01-01\n", "");
    nota("003 - Arquivo sumiu", "status: aceita\n", "Em `src/sumiu.rs:10`.");
    nota("004 - Versao", "status: aceita\nescolhas:\n  serde: 1\n", "");
    nota("005 - Superada", "status: substituida\n", "Em `src/sumiu.rs`.");
    nota("006 - Cita superada", "status: aceita\n", "Como em [[005 - Superada]] e [[nota inexistente]].");
    let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(["obsoletos", "--json"]).current_dir(&projeto)
        .env_clear().env("HOME", &home).env("CEMV_XMEM_DB", home.join("x.db")).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let r: Vec<Value> = serde_json::from_slice(&o.stdout).unwrap();
    let vistos: Vec<(&str, &str)> = r.iter().map(|x| (&x["nota"].as_str().unwrap()[10..13], x["motivo"].as_str().unwrap())).collect();
    assert_eq!(vistos, [("002", "validade-vencida"), ("003", "arquivo-ausente"), ("004", "versao"), ("006", "cita-superada"), ("006", "link-quebrado")], "{r:?}");
    assert!(!home.join("x.db").exists());
    fs::remove_dir_all(home).unwrap();
}
