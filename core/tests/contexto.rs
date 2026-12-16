use serde_json::Value;
use std::process::Command;
use std::{fs, path::Path};

fn montar(nome: &str) -> std::path::PathBuf {
    let home = std::env::temp_dir().join(format!("cemv-ctx-{nome}-{}", std::process::id()));
    for (p, extra) in [("loja", ""), ("cofre", "crossmem: titulos\n")] {
        let v = home.join(format!("dev/{p}/{p}SecondBrain"));
        fs::create_dir_all(&v).unwrap();
        fs::write(v.join("_secondbrain.md"), format!("---\n{extra}---\n")).unwrap();
    }
    home
}

fn rodar(home: &Path, pasta: &str, args: &[&str], modelo: Option<&str>) -> String {
    let mut c = Command::new(env!("CARGO_BIN_EXE_cemv"));
    c.args(args).current_dir(home.join(pasta)).env_clear().env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", home).env("CEMV_XMEM_DB", home.join("x.db")).env("CEMV_SEM_USO", "1");
    if let Some(m) = modelo {
        c.env("CEMV_MODELO", m);
    }
    let o = c.output().unwrap();
    assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn json(home: &Path, args: &[&str], modelo: Option<&str>) -> Value {
    serde_json::from_str(&rodar(home, "dev/loja", &[args, &["--json"]].concat(), modelo)).unwrap()
}

#[test]
fn cita_secao_e_revisao_declara_insuficiencia_e_explica_omissoes() {
    let home = montar("base");
    let v = home.join("dev/loja/lojaSecondBrain");
    fs::write(v.join("cupom.md"), "# Cupom\n\n## Regra\n\ncupom de desconto vale uma vez por cliente\n").unwrap();
    fs::write(v.join("antiga.md"), "---\nstatus: arquivado\n---\n# Cupom antigo\n\ncupom de desconto sem limite por cliente\n").unwrap();
    fs::write(home.join("dev/cofre/cofreSecondBrain/s.md"), "# Cupom de desconto reservado\n\ngirassol no corpo reservado\n").unwrap();
    let r = json(&home, &["contexto", "cupom de desconto"], None);
    assert_eq!(r["evidencia"], "suficiente", "{r}");
    let texto = r.to_string();
    assert!(!texto.contains("girassol") && !texto.contains("sem limite"), "{texto}");
    let item = r["trechos"].as_array().unwrap().iter().find(|t| t["ref"] == "loja:cupom#Regra").expect("cita a seção");
    assert_eq!(item["revisao"].as_str().unwrap().len(), 8);
    assert!(r["omitidos"].as_array().unwrap().iter().any(|o| o["motivo"] == "substituída ou arquivada"), "{r}");

    let curto = json(&home, &["contexto", "cupom de desconto", "--orcamento", "1"], None);
    assert!(curto["trechos"].as_array().unwrap().is_empty() && curto.to_string().contains("orçamento de tokens"), "{curto}");

    let nada = json(&home, &["contexto", "receita de bolo de fubá"], None);
    assert_eq!(nada["evidencia"], "insuficiente");
    assert!(nada["trechos"].as_array().unwrap().is_empty());
    fs::remove_dir_all(home).unwrap();
}

/// Precisa do binário com `--features vetores` e de um modelo: `CEMV_TEST_MODELO=<pasta>`.
#[test]
fn com_modelo_acha_parafrase_sem_cruzar_o_vault_restrito() {
    let Ok(modelo) = std::env::var("CEMV_TEST_MODELO") else { return };
    let m = Some(modelo.as_str());
    let home = montar("modelo");
    let nota = home.join("dev/loja/lojaSecondBrain/acesso.md");
    fs::write(&nota, "# Acesso\n\nSenhas são guardadas com hash lento e sal individual.\n").unwrap();
    fs::write(home.join("dev/cofre/cofreSecondBrain/s.md"), "# Planejamento\n\nAs credenciais dos usuários ficam protegidas no cofre girassol.\n").unwrap();
    let pergunta = "Como protegemos as credenciais dos usuários no armazenamento?";
    let sem = rodar(&home, "dev/loja", &["search", pergunta], None);
    assert!(!sem.contains("loja:acesso"), "o caso precisa depender do modelo: {sem}");
    let com = rodar(&home, "dev/loja", &["search", pergunta], m);
    assert!(com.contains("loja:acesso") && !com.contains("girassol") && !com.contains("cofre:"), "{com}");
    assert!(rodar(&home, "dev/cofre", &["search", pergunta], m).contains("girassol"), "o dono acha no próprio corpo");
    fs::remove_file(&nota).unwrap();
    assert!(!rodar(&home, "dev/loja", &["search", pergunta], m).contains("loja:acesso"));
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn adaptadores_compartilham_fontes_sem_elevar_permissoes() {
    let h = montar("adaptadores");
    fs::write(h.join("dev/loja/lojaSecondBrain/base.md"), "# Cupom\n\nCupom fiscal para compras").unwrap();
    fs::write(h.join("dev/cofre/cofreSecondBrain/privada.md"), "# Cupom interno\n\nmarcadorprivado").unwrap();
    let c = json(&h, &["assistente","codex","contexto","cupom"], None);
    assert_eq!(c, json(&h, &["assistente","claude","contexto","cupom"], None));
    assert_eq!(c["contrato"],"cemv.v1");
    let md=rodar(&h,"dev/loja",&["assistente","claude","contexto","cupom"],None);
    assert!(!md.contains("marcadorprivado") && !c.to_string().contains("marcadorprivado"));
    assert!(c["trechos"].as_array().unwrap().iter().any(|t|t["restrito"]==true));
    for t in c["trechos"].as_array().unwrap(){assert!(md.contains(t["ref"].as_str().unwrap()));}
    let o=Command::new(env!("CARGO_BIN_EXE_cemv")).env_clear().env("HOME",&h).current_dir(h.join("dev/loja"))
        .args(["assistente","codex","contexto","cupom","--sem-politica"]).output().unwrap();
    assert!(!o.status.success());
}
