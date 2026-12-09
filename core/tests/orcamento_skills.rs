//! Orçamento de contexto das skills do repositório: cresceu além do teto, o teste falha.
//! (Era `tests/test_orcamento.py`; o motor em Python está na tag git `python-final`.)
use serde_json::Value;
use std::process::Command;

const TETO_DESCRICOES: u64 = 4600;
const TETO_CORPOS: u64 = 96000;
const TETO_SKILL_DESCRICAO: u64 = 400;
const TETO_SKILL_CORPO: u64 = 11000;

fn medir() -> Value {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(["orcamento", "--json", "--raiz"]).arg(raiz).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&o.stdout).unwrap()
}

#[test]
fn mede_todas_as_skills_e_aliases() {
    let r = medir();
    let skills = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("skills");
    let pastas: Vec<String> = std::fs::read_dir(skills.clone()).unwrap().flatten()
        .filter(|d| d.path().join("SKILL.md").is_file()).map(|d| d.file_name().to_string_lossy().into_owned()).collect();
    let cemv = pastas.iter().filter(|p| p.starts_with("cemv-")).count();
    let alias = pastas.iter().filter(|p| p.starts_with("secondbrain-")).count();
    assert_eq!(r["skills"].as_array().unwrap().len(), cemv);
    assert_eq!(r["aliases"].as_u64().unwrap() as usize, alias);
    assert_eq!(cemv + alias, pastas.len(), "toda pasta de skill é skill ou alias");
    assert!(r["skills"].as_array().unwrap().iter().all(|s| s["descricao"].as_u64().unwrap() > 0 && s["corpo"].as_u64().unwrap() > 0));
}

#[test]
fn total_e_cada_skill_dentro_do_teto() {
    let r = medir();
    assert!(r["descricoes"].as_u64().unwrap() <= TETO_DESCRICOES, "descrições cresceram: encurte o gatilho; a lista de frases vai para evals/");
    assert!(r["corpos"].as_u64().unwrap() <= TETO_CORPOS, "corpos cresceram: mova o mecânico para um comando do motor ou para references/");
    for s in r["skills"].as_array().unwrap() {
        let nome = s["nome"].as_str().unwrap();
        assert!(s["descricao"].as_u64().unwrap() <= TETO_SKILL_DESCRICAO, "{nome}: gatilho em 1 ou 2 frases");
        assert!(s["corpo"].as_u64().unwrap() <= TETO_SKILL_CORPO, "{nome}: mova o mecânico para o motor ou para references/");
    }
}
