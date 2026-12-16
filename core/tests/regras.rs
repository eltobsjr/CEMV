use cemv_core::indice::Ambiente;
use cemv_core::regras;
use std::fs;

#[test]
fn regra_vai_para_os_assistentes_sem_tocar_no_resto() {
    let base = std::env::temp_dir().join(format!("cemv-regras-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let home = base.join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    let claude = home.join(".claude/CLAUDE.md");
    fs::write(&claude, "# Minhas\n\n- antiga fica\n").unwrap();
    let a = Ambiente { home: home.clone(), banco: base.join("x.db") };

    regras::mudar(&a, "adicionar", "Rodar os testes antes de propor commit.", "", false).unwrap();
    assert!(regras::listar(&a).unwrap().is_empty(), "sem sim não grava");
    regras::mudar(&a, "adicionar", "Rodar os testes antes de propor commit.", "", true).unwrap();
    let t = fs::read_to_string(&claude).unwrap();
    assert!(t.starts_with("# Minhas\n\n- antiga fica\n") && t.contains("- Rodar os testes"), "{t}");
    assert!(!home.join(".codex").exists(), "não cria assistente que não existe");

    for ruim in ["", "duas\nlinhas", "<!-- x -->", "senha: abcdef123456"] {
        assert!(regras::mudar(&a, "adicionar", ruim, "", true).is_err(), "{ruim}");
    }
    regras::mudar(&a, "trocar", "Rodar os testes antes de propor commit.", "Rodar os testes antes do commit.", true).unwrap();
    assert!(!fs::read_to_string(&claude).unwrap().contains("propor"));
    regras::mudar(&a, "remover", "Rodar os testes antes do commit.", "", true).unwrap();
    assert_eq!(fs::read_to_string(&claude).unwrap().trim_end(), "# Minhas\n\n- antiga fica");

    fs::write(&claude, "<!-- cemv:regras (gerado; edite com `cemv regras` ou na tela Regras) -->\n- sem fim\n").unwrap();
    assert!(regras::mudar(&a, "adicionar", "Outra regra qualquer.", "", true).is_err());
    assert!(regras::listar(&a).unwrap().is_empty(), "bloco quebrado não muda a fonte");
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn candidatas_nao_saem_de_vault_restrito() {
    let base = std::env::temp_dir().join(format!("cemv-candidatas-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let home = base.join("home");
    for (nome, cross, regra) in [("app-loja", "completo", "Escrever os testes antes de entregar."), ("api-entregas", "completo", "Escrever os testes antes de entregar."),
        ("cli-backup", "titulos", "SEGREDOTITULOS regra interna do projeto.")] {
        let p = home.join("dev").join(nome);
        let v = p.join(format!("{nome}SecondBrain"));
        fs::create_dir_all(&v).unwrap();
        fs::write(v.join("_secondbrain.md"), format!("---\nschema: 2\ncrossmem: {cross}\n---\n")).unwrap();
        fs::write(p.join("CLAUDE.md"), format!("- {regra}\n")).unwrap();
    }
    let a = Ambiente { home, banco: base.join("x.db") };
    let c = regras::candidatas(&a, 10).unwrap();
    assert_eq!(c["candidatas"][0]["projetos"].as_array().unwrap().len(), 2, "{c}");
    assert!(!c.to_string().contains("SEGREDOTITULOS"), "{c}");
    fs::remove_dir_all(base).unwrap();
}
