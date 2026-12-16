//! Contrato das telas: privacidade, caminhos, confirmação e edição concorrente.
use cemv_core::{indice::Ambiente, tela};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn escrever(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

fn vault(home: &Path, nome: &str, crossmem: &str) -> PathBuf {
    let v = home.join(format!("dev/{nome}/{nome}SecondBrain"));
    escrever(&v.join("_secondbrain.md"), &format!("---\nschema: 2\ncrossmem: {crossmem}\npapeis:\n  features: features/\n---\n"));
    v
}

/// `app-loja` (ativo), `api-entregas` (libera tudo), `cli-backup` (só títulos) e `app-reservas` (nada).
fn cenario(nome: &str) -> (Ambiente, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("cemv-tela-{nome}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let home = base.join("home");
    let loja = vault(&home, "app-loja", "completo");
    escrever(&loja.join("carrinho.md"), "# Carrinho\n\nO cupom fica no carrinho.\n");
    escrever(&loja.join("features/001 - Cupom.md"), "# Cupom\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | roda | `true` | 🔲 |\n");
    escrever(&vault(&home, "api-entregas", "completo").join("pedido.md"), "# Pedido duplicado\n\nA idempotencia resolve o pedido duplicado.\n");
    escrever(&vault(&home, "cli-backup", "titulos").join("copia.md"), "# Copia parcial\n\nSEGREDOTITULOS idempotencia do arquivo.\n");
    escrever(&vault(&home, "app-reservas", "nenhum").join("hospede.md"), "# Hospede\n\nSEGREDONADA idempotencia.\n");
    (Ambiente { home, banco: base.join("x.db") }, base, loja)
}

fn chamar(a: &Ambiente, op: &str, mut p: Value) -> Result<Value, String> {
    if p.get("projeto").is_none() {
        p["projeto"] = json!("app-loja");
    }
    tela::chamar(a, op, &p)
}

#[test]
fn corpo_restrito_nunca_sai_e_a_revogacao_vale_na_hora() {
    let (a, base, _) = cenario("priv");
    for (op, p) in [("perguntar", json!({"pergunta": "idempotencia"})), ("buscar", json!({"q": "idempotencia"})), ("grafo", json!({"todos": true})), ("inicio", json!({}))] {
        let r = chamar(&a, op, p).unwrap().to_string();
        assert!(!r.contains("SEGREDOTITULOS") && !r.contains("SEGREDONADA") && !r.contains("Hospede"), "{op}: {r}");
    }
    let g = chamar(&a, "grafo", json!({"todos": true})).unwrap();
    let restrito = g["nos"].as_array().unwrap().iter().find(|n| n["projeto"] == "cli-backup").unwrap().clone();
    assert!(restrito["rel"].is_null() && restrito["tipo"] == "restrito", "{restrito}");
    assert!(chamar(&a, "fonte", json!({"ref": "cli-backup:copia"})).is_err());
    assert!(chamar(&a, "fonte", json!({"ref": "app-reservas:hospede"})).is_err());

    assert!(chamar(&a, "fonte", json!({"ref": "api-entregas:pedido"})).unwrap()["somente_leitura"] == true);
    let previa = chamar(&a, "politica", json!({"projeto": "api-entregas", "crossmem": "titulos"})).unwrap();
    assert_eq!(previa["gravado"], false);
    assert!(chamar(&a, "fonte", json!({"ref": "api-entregas:pedido"})).is_ok(), "a prévia não muda nada");
    chamar(&a, "politica", json!({"projeto": "api-entregas", "crossmem": "titulos", "sim": true})).unwrap();
    assert!(chamar(&a, "fonte", json!({"ref": "api-entregas:pedido"})).is_err());
    assert!(!chamar(&a, "perguntar", json!({"pergunta": "idempotencia"})).unwrap().to_string().contains("resolve o pedido"));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn notas_nao_saem_do_vault_nem_perdem_edicao_de_fora() {
    let (a, base, loja) = cenario("notas");
    for rel in ["../x.md", "/etc/passwd", "a/../../x.md", "carrinho.txt", ".cemv/solucoes.md"] {
        assert!(chamar(&a, "nota", json!({"rel": rel})).is_err(), "{rel}");
    }
    std::os::unix::fs::symlink(base.join("home/dev"), loja.join("atalho")).unwrap();
    assert!(chamar(&a, "nota", json!({"rel": "atalho/app-reservas/app-reservasSecondBrain/hospede.md"})).is_err(), "link simbólico");

    let n = chamar(&a, "nota", json!({"rel": "carrinho.md"})).unwrap();
    fs::write(loja.join("carrinho.md"), "# Carrinho\n\nmudou por fora\n").unwrap();
    let r = chamar(&a, "nota_salvar", json!({"rel": "carrinho.md", "texto": "# meu\n", "base": n["revisao"]})).unwrap();
    assert_eq!(r["conflito"], true);
    assert!(fs::read_to_string(loja.join("carrinho.md")).unwrap().contains("mudou por fora"), "nada sobrescrito");
    let r = chamar(&a, "nota_salvar", json!({"rel": "carrinho.md", "texto": "# meu\n", "base": r["revisao"]})).unwrap();
    assert_eq!(r["gravado"], true);

    assert_eq!(chamar(&a, "nota_nova", json!({"titulo": "../fuga"})).unwrap()["rel"], "fuga.md", "o título não vira caminho");
    assert!(chamar(&a, "nota_nova", json!({"titulo": "fuga"})).is_err(), "não sobrescreve");
    assert!(chamar(&a, "nota_nova", json!({"titulo": "x", "pasta": "../.."})).is_err());
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn comando_so_roda_com_o_texto_exato_confirmado() {
    let (a, base, loja) = cenario("spec");
    let rel = "features/001 - Cupom.md";
    let pedir = chamar(&a, "spec_rodar", json!({"rel": rel})).unwrap();
    assert_eq!(pedir["confirmar"][0]["comando"], "true");
    let outro = chamar(&a, "spec_rodar", json!({"rel": rel, "comandos": ["false"]})).unwrap();
    assert!(outro["confirmar"].is_array(), "texto diferente não roda");
    // o comando muda depois de o dono ver: o sim antigo não vale
    let spec = loja.join(rel);
    fs::write(&spec, fs::read_to_string(&spec).unwrap().replace("`true`", "`echo outro`")).unwrap();
    let r = chamar(&a, "spec_rodar", json!({"rel": rel, "comandos": ["true"]})).unwrap();
    assert!(r["confirmar"].is_array());
    let r = chamar(&a, "spec_rodar", json!({"rel": rel, "comandos": ["echo outro"]})).unwrap();
    assert!(r["resultados"].as_array().unwrap().iter().any(|x| x["resultado"] == "passou"), "{r}");
    assert!(chamar(&a, "spec_rodar", json!({"rel": "carrinho.md"})).is_err(), "só spec");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn a_tela_nao_grava_em_outro_projeto_nem_aceita_operacao_inventada() {
    let (a, base, _) = cenario("outro");
    chamar(&a, "quadro_acao", json!({"mensagem": {"op": "add", "project": "api-entregas", "titulo": "x", "col": "a-fazer"}, "confirmo": true})).unwrap();
    assert!(base.join("home/dev/app-loja/app-lojaSecondBrain/quadro.md").is_file());
    assert!(!base.join("home/dev/api-entregas/api-entregasSecondBrain/quadro.md").exists());
    let antigo = base.join("home/dev/blog-antigo/blog-antigoSecondBrain");
    escrever(&antigo.join("nota.md"), "# Nota\n");
    let l = chamar(&a, "legados", json!({})).unwrap();
    assert_eq!(l.as_array().unwrap().len(), 1);
    assert!(l[0]["manifesto"].as_str().unwrap().contains("schema"), "{l}");
    assert!(!antigo.join("_secondbrain.md").exists(), "a prévia não grava");
    assert!(chamar(&a, "shell", json!({})).is_err());
    assert!(chamar(&a, "nota", json!({"projeto": "nao-existe", "rel": "x.md"})).is_err());
    assert_eq!(chamar(&a, "quadro", json!({"projeto": "app-reservas"})).unwrap()["desligado"], true);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn salvar_preserva_o_arquivo_e_recusa_o_que_nao_le_por_inteiro() {
    let (a, base, loja) = cenario("bytes");
    fs::write(loja.join("win.md"), "# Win\r\n\r\num\r\n").unwrap();
    let n = chamar(&a, "nota", json!({"rel": "win.md"})).unwrap();
    chamar(&a, "nota_salvar", json!({"rel": "win.md", "texto": "# Win\n\ndois\n", "base": n["revisao"]})).unwrap();
    assert_eq!(fs::read(loja.join("win.md")).unwrap(), b"# Win\r\n\r\ndois\r\n");

    let latin1 = b"# Pre\xe7o\n\nedi\xe7\xe3o\n";
    fs::write(loja.join("velha.md"), latin1).unwrap();
    let n = chamar(&a, "nota", json!({"rel": "velha.md"})).unwrap();
    assert_eq!(n["somente_leitura"], true);
    assert!(chamar(&a, "nota_salvar", json!({"rel": "velha.md", "texto": "x", "base": n["revisao"]})).is_err());
    assert_eq!(fs::read(loja.join("velha.md")).unwrap(), latin1, "nenhum byte perdido");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn fontes_de_fora_do_vault_abrem_so_para_leitura() {
    let (a, base, loja) = cenario("fora");
    let projeto = loja.parent().unwrap();
    escrever(&projeto.join("CLAUDE.md"), "# Regras da loja\n");
    escrever(&cemv_core::indice::pasta_memoria(&a, projeto).join("cupom.md"), "# Memoria do cupom\n");
    for rel in ["CLAUDE.md", "memory/cupom.md"] {
        let n = chamar(&a, "nota", json!({"rel": rel})).unwrap();
        assert_eq!(n["somente_leitura"], true, "{rel}");
        assert!(n["corpo"].as_str().unwrap().contains('#'), "{rel}");
        assert!(chamar(&a, "nota_salvar", json!({"rel": rel, "texto": "x", "base": n["revisao"]})).is_err(), "{rel}");
    }
    assert!(chamar(&a, "nota", json!({"rel": "memory/../../x.md"})).is_err());
    assert!(chamar(&a, "fonte", json!({"projeto": "api-entregas", "ref": "app-loja:CLAUDE"})).unwrap()["corpo"].as_str().unwrap().contains("Regras"));
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn mapa_junta_por_projeto_sem_expor_o_que_e_restrito() {
    let (a, base, loja) = cenario("mapa");
    let outra = base.join("home/dev/api-entregas/api-entregasSecondBrain");
    let texto = "# Cupom fiscal\n\nImpressora térmica trava ao imprimir cupom fiscal; reenviar o lote da impressora térmica.\n";
    escrever(&loja.join("cupom.md"), texto);
    escrever(&outra.join("cupom.md"), texto);
    let m = chamar(&a, "mapa", json!({"projeto": "app-loja"})).unwrap();
    assert!(m["projetos"].as_array().unwrap().len() >= 2, "{m}");
    for par in m["pares"].as_array().unwrap() {
        for x in par["exemplos"].as_array().unwrap() {
            for n in [&x["de"], &x["para"]] {
                assert!(n["projeto"] == "app-loja" || m["projetos"].as_array().unwrap().iter()
                    .any(|p| p["nome"] == n["projeto"] && p["fechado"] == false), "vazou {n}");
            }
        }
    }
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn boas_vindas_aparece_so_ate_concluir_e_nao_grava_regra() {
    let (a, base, _) = cenario("boas-vindas");
    let d = chamar(&a, "boas_vindas", json!({})).unwrap();
    assert_eq!(d["feito"], false);
    assert!(d["sugeridas"].as_array().unwrap().len() >= 3);
    assert!(d["regras"].as_array().unwrap().is_empty(), "sugestão não vira regra sozinha");
    chamar(&a, "boas_vindas_concluir", json!({})).unwrap();
    assert_eq!(chamar(&a, "boas_vindas", json!({})).unwrap()["feito"], true);
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn preparar_so_aceita_projeto_sem_vault_dentro_da_casa() {
    let (a, base, loja) = cenario("preparar");
    let novo = base.join("home/dev/blog");
    fs::create_dir_all(novo.join(".git")).unwrap();
    let l = chamar(&a, "sem_cemv", json!({})).unwrap();
    let nomes: Vec<&str> = l["projetos"].as_array().unwrap().iter().map(|p| p["nome"].as_str().unwrap()).collect();
    assert_eq!(nomes, ["blog"]);
    let r = chamar(&a, "preparar", json!({"pasta": "~/dev/blog", "perfil": "essencial"})).unwrap();
    assert!(r["prompt"].as_str().unwrap().contains("perfil essencial"));
    for ruim in [json!({"pasta": "~/dev/nao-existe"}), json!({"pasta": "/"}), json!({"pasta": a.home}),
        json!({"pasta": loja.parent().unwrap()}), json!({"pasta": novo, "perfil": "outro"})] {
        assert!(chamar(&a, "preparar", ruim.clone()).is_err(), "{ruim}");
    }
    assert!(!novo.join("blogSecondBrain").exists(), "a janela não cria nada");
    fs::remove_dir_all(base).unwrap();
}
