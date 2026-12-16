//! Fluxos reais da CLI, sempre em projeto temporário.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

struct Projeto(PathBuf);
impl Projeto {
    fn novo(nome: &str) -> Self {
        let p = std::env::temp_dir().join(format!("cemv perfil {}-{nome}", std::process::id()));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn vault(&self) -> PathBuf {
        self.0.join("LojaSecondBrain")
    }
    fn mf(&self) -> PathBuf {
        self.vault().join("_secondbrain.md")
    }
    fn executar(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_cemv"))
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", &self.0)
            .env("PATH", std::env::var("PATH").unwrap())
            .args(["perfil", "LojaSecondBrain", "--json"])
            .args(args)
            .output()
            .unwrap()
    }
    fn plano(&self, args: &[&str]) -> Value {
        let o = self.executar(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn definir(&self, perfil: &str) -> Value {
        self.plano(&["--definir", perfil, "--sim"])
    }
}
impl Drop for Projeto {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn essencial_so_dois_arquivos_e_risco_independente() {
    let p = Projeto::novo("essencial");
    assert_eq!(p.plano(&[])["sugerido"], "essencial");
    assert!(!p.vault().exists());
    p.definir("essencial");
    assert_eq!(fs::read_dir(p.vault()).unwrap().count(), 2);
    let r = p.plano(&["--risco", "alto", "--tarefa", "ajuste"]);
    assert_eq!(r["perfil"], "essencial");
    assert_eq!(r["spec"], "grande");
    assert!(r["prova"].as_str().unwrap().contains("reversão"));
    assert_eq!(p.definir("essencial")["alteracoes"], serde_json::json!([]));
}
#[test]
fn sugestao_explicavel_e_escolha_manual() {
    let p = Projeto::novo("detectar");
    fs::write(
        p.0.join("package.json"),
        r#"{"dependencies":{"react":"18"}}"#,
    )
    .unwrap();
    assert_eq!(p.plano(&[])["sugerido"], "estruturado");
    assert_eq!(p.plano(&["--equipe", "6"])["sugerido"], "completo");
    assert_eq!(p.plano(&["--integracoes", "2"])["sugerido"], "completo");
    assert_eq!(p.plano(&["--equipe", "2"])["spec"], "mini");
    assert_eq!(p.plano(&["--risco", "medio"])["spec"], "padrao");
    assert_eq!(p.plano(&["--tarefa", "arquitetura"])["spec"], "grande");
    assert!(!p.executar(&["--sim"]).status.success());
    assert!(!p
        .executar(&["--definir", "completo", "--risoc", "alto", "--sim"])
        .status
        .success());
    assert!(!p.vault().exists());
}
#[test]
fn promover_e_reduzir_preserva_conteudo() {
    let p = Projeto::novo("promover");
    p.definir("estruturado");
    assert!(!p.vault().join("features").exists());
    p.plano(&["--ativar", "features", "--sim"]);
    let nota = p.vault().join("features/001 - Teste.md");
    fs::write(&nota, "[[origem]]").unwrap();
    p.definir("completo");
    for d in [
        "contratos",
        "rfcs",
        "evidencias",
        "postmortems",
        "solucoes",
        "decisions",
    ] {
        assert!(p.vault().join(d).is_dir(), "{d}");
    }
    assert_eq!(p.plano(&["--tarefa", "ajuste"])["spec"], "mini");
    assert_eq!(p.definir("completo")["alteracoes"], serde_json::json!([]));
    p.definir("essencial");
    assert_eq!(fs::read_to_string(nota).unwrap(), "[[origem]]");
    assert!(p.vault().join("contratos").exists());
}
#[test]
fn legado_mantem_mapa_privacidade_comentarios_e_corpo() {
    let p = Projeto::novo("legado");
    fs::create_dir_all(p.vault().join("ADR")).unwrap();
    fs::create_dir_all(p.vault().join("docs")).unwrap();
    let original="---\r\nschema: 2\r\ncrossmem: nenhum # privado\r\nmodulos: [estado]\r\npapeis:\r\n  estado: docs/Hoje.md\r\n  features: historias/\r\n---\r\n# Mapa\r\nperfil: exemplo\r\n";
    fs::write(p.mf(), original).unwrap();
    fs::write(p.vault().join("docs/Hoje.md"), "histórico").unwrap();
    assert_eq!(p.plano(&[])["perfil"], "legado");
    let plano = p.plano(&["--definir", "completo"]);
    assert_eq!(plano["papeis"]["decisoes"], "ADR/");
    assert_eq!(fs::read_to_string(p.mf()).unwrap(), original);
    let r = p.definir("completo");
    assert_eq!(
        fs::read_to_string(r["backup"].as_str().unwrap()).unwrap(),
        original
    );
    assert_eq!(
        fs::read_to_string(p.mf())
            .unwrap()
            .replace("perfil: completo\r\n", ""),
        original
    );
    assert!(p.vault().join("historias").is_dir());
    assert!(!p.vault().join("ESTADO.md").exists());
    assert!(!p.vault().join("decisions").exists());
    assert_eq!(p.definir("completo")["alteracoes"], serde_json::json!([]));
}
#[test]
fn recusa_mapa_inseguro_antes_de_escrever() {
    let p = Projeto::novo("invalido");
    fs::create_dir(p.vault()).unwrap();
    for fm in [
        "perfil: desconhecido",
        "perfil: essencial\nperfil: completo",
        "papeis:\n  estado: ../fora.md",
        "papeis:\n  features: /tmp/fora",
        "schema: 99",
    ] {
        let t = format!("---\nschema: 2\n{fm}\n---\n");
        fs::write(p.mf(), &t).unwrap();
        assert!(
            !p.executar(&["--definir", "completo", "--sim"])
                .status
                .success(),
            "{fm}"
        );
        assert_eq!(fs::read_to_string(p.mf()).unwrap(), t);
        assert_eq!(fs::read_dir(p.vault()).unwrap().count(), 1);
    }
    fs::write(p.mf(), "---\nschema: 2\n---\n").unwrap();
    std::os::unix::fs::symlink(&p.0, p.vault().join("rfcs")).unwrap();
    assert!(!p
        .executar(&["--definir", "completo", "--sim"])
        .status
        .success());
    assert!(!p.vault().join("ESTADO.md").exists());
}

#[test]
fn aceita_mapa_yaml_compacto_sem_duplicar_pastas() {
    let p = Projeto::novo("compacto");
    fs::create_dir(p.vault()).unwrap();
    fs::write(
        p.mf(),
        "---\nschema: 2\npapeis: {estado: 'Hoje.md', features: 'Meu roteiro/'}\n---\n",
    )
    .unwrap();
    p.definir("completo");
    assert!(p.vault().join("Hoje.md").exists());
    assert!(p.vault().join("Meu roteiro").is_dir());
    assert_eq!(
        cemv_core::indice::papeis(&p.vault())["features"],
        "Meu roteiro/"
    );
}
#[test]
fn vault_antigo_sem_manifesto_requer_migracao() {
    let p = Projeto::novo("antigo");
    fs::create_dir_all(p.vault().join("HUs")).unwrap();
    assert_eq!(p.plano(&[])["papeis"]["features"], "HUs/");
    assert!(!p
        .executar(&["--definir", "essencial", "--sim"])
        .status
        .success());
    assert!(!p.mf().exists());
}
#[test]
fn compartilhamento_so_na_criacao() {
    let p = Projeto::novo("politica");
    p.plano(&["--definir", "essencial", "--crossmem", "titulos", "--sim"]);
    assert!(!p
        .executar(&["--definir", "completo", "--crossmem", "completo", "--sim"])
        .status
        .success());
    p.definir("estruturado");
    assert_eq!(
        cemv_core::indice::ler_manifesto(&p.vault())
            .unwrap()
            .crossmem,
        "titulos"
    );
}
#[test]
fn recusa_conflito_antes_da_primeira_pasta() {
    let p = Projeto::novo("conflito");
    fs::create_dir(p.vault()).unwrap();
    fs::write(
        p.mf(),
        "---\nschema: 2\npapeis:\n  features: ESTADO.md/\n---\n",
    )
    .unwrap();
    assert!(!p
        .executar(&["--definir", "completo", "--sim"])
        .status
        .success());
    assert_eq!(fs::read_dir(p.vault()).unwrap().count(), 1);
}

#[test]
fn estado_personalizado_alimenta_painel_e_indice() {
    let p = Projeto::novo("painel");
    fs::create_dir(p.vault()).unwrap();
    fs::write(
        p.mf(),
        "---\nschema: 2\npapeis:\n  estado: docs/Agora.md\n---\n",
    )
    .unwrap();
    p.definir("essencial");
    fs::write(
        p.vault().join("docs/Agora.md"),
        "# Projeto\n\n## Agora\n\nConferir lote\n",
    )
    .unwrap();
    assert_eq!(
        cemv_core::painel::estado(&p.vault())["agora"],
        "Conferir lote"
    );
    let (texto, _) = cemv_core::preparar::indice_do_vault(&p.vault()).unwrap();
    assert!(texto.contains("[[docs/Agora]]"));
}

#[test]
fn perfil_novo_nao_confunde_titulos_com_conteudo() {
    let p = Projeto::novo("estado");
    p.definir("essencial");
    let estado = cemv_core::painel::estado(&p.vault());
    assert_eq!(estado["agora"], "");
    assert_eq!(estado["proximo_passo"], "");
    assert_eq!(
        cemv_core::indice::ler_manifesto(&p.vault())
            .unwrap()
            .crossmem,
        "nenhum"
    );
}
