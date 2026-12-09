use cemv_core::{indice::*, specs_ui::{self, Modo}};
use std::fs;
use std::path::Path;

fn escrever(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

#[test]
fn verificar_so_roda_o_que_o_dono_aprovou() {
    let base = std::env::temp_dir().join(format!("cemv-sui-{}", std::process::id()));
    let home = base.join("home");
    let v = home.join("dev/app-loja/app-lojaSecondBrain");
    escrever(&v.join("_secondbrain.md"), "---\nschema: 2\npapeis:\n  features: features/\n---\n");
    escrever(&v.join("features/001 - Carrinho.md"), "# Carrinho\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | roda | `true` | 🔲 |\n| CA02 | olhar | ver na tela | 🔲 |\n");
    let amb = Ambiente { home: home.clone(), banco: base.join("x.db") };
    let (c, _) = indexar(&amb, false).unwrap();

    let d = specs_ui::dados(&amb, &c, Some("app-loja")).unwrap();
    assert_eq!(d["specs"][0]["titulo"], "Carrinho");
    assert!(d["specs"][0].get("path").is_none());

    assert!(specs_ui::caminho_spec(&c, "app-loja", "../../etc/passwd").is_err(), "não sai do vault");
    assert!(specs_ui::caminho_spec(&c, "app-loja", "_secondbrain.md").is_err(), "só spec");
    assert!(specs_ui::caminho_spec(&c, "nao-existe", "features/001 - Carrinho.md").is_err());

    let rel = "features/001 - Carrinho.md";
    let (vault, spec) = specs_ui::caminho_spec(&c, "app-loja", rel).unwrap();
    let pend = specs_ui::pendencias(&amb, &vault, &spec, None).unwrap();
    assert_eq!(pend.len(), 1, "o passo manual não pede aprovação");
    assert!(specs_ui::texto_dialogo(&pend).contains("CA01: true"));

    let mut linhas = 0;
    assert!(specs_ui::verificar(&amb, &c, "app-loja", rel, None, Modo::Normal, &mut |_, _| linhas += 1).is_err(), "sem sim, nada roda");
    let res = specs_ui::verificar(&amb, &c, "app-loja", rel, None, Modo::Aprovar, &mut |_, _| linhas += 1).unwrap();
    assert!(res.iter().any(|r| r["ca"] == "CA01" && r["resultado"] == "passou"));
    assert!(specs_ui::pendencias(&amb, &vault, &spec, None).unwrap().is_empty(), "aprovado fica guardado");
    assert!(specs_ui::verificar(&amb, &c, "app-loja", rel, None, Modo::Normal, &mut |_, _| {}).is_ok());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn notas_buscam_e_leem_sem_gravar() {
    use cemv_core::{notas_ui, painel};
    let base = std::env::temp_dir().join(format!("cemv-nui-{}", std::process::id()));
    let home = base.join("home");
    let v = home.join("dev/app-loja/app-lojaSecondBrain");
    escrever(&v.join("_secondbrain.md"), "---\nschema: 2\n---\n");
    escrever(&v.join("a.md"), "---\ntitulo: x\n---\n# Cupom de desconto\n\nA regra do cupom fica no carrinho. Veja [[b]].\n");
    escrever(&v.join("b.md"), "# Segunda\n\ntexto\n");
    let amb = Ambiente { home: home.clone(), banco: base.join("x.db") };
    let (c, _) = indexar(&amb, false).unwrap();
    let r = notas_ui::buscar(&c, "cupom", "todos", None, false).unwrap();
    assert!(r["total"].as_u64().unwrap() >= 1);
    let id = r["notas"][0]["id"].as_i64().unwrap();
    let n = notas_ui::ler(&c, id).unwrap();
    assert!(n["texto"].as_str().unwrap().contains("regra do cupom") && !n["texto"].as_str().unwrap().contains("titulo: x"));
    assert!(n["links"]["b"].is_i64());
    assert!(notas_ui::buscar(&c, "", "projeto", Some("app-loja"), false).unwrap()["total"].as_u64().unwrap() >= 2);
    assert!(notas_ui::ler(&c, 99999).is_err());
    let i = painel::inicio(&amb, &c, "app-loja").unwrap();
    assert!(!i["agora"]["texto"].as_str().unwrap().is_empty());
    fs::remove_dir_all(base).unwrap();
}
