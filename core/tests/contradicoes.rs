//! Vault sintético em HOME temporário.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

struct Mundo(PathBuf);
impl Mundo {
    fn novo(nome: &str) -> Self {
        let m = Self(std::env::temp_dir().join(format!("cemv-contra-{nome}-{}", std::process::id())));
        fs::create_dir_all(m.vault().join("decisions")).unwrap();
        fs::write(m.vault().join("_secondbrain.md"), "---\nschema: 2\n---\n").unwrap();
        m
    }
    fn vault(&self) -> PathBuf {
        self.0.join("dev/app-loja/app-lojaSecondBrain")
    }
    fn decisao(&self, nome: &str, fm: &str, escolha: &str) {
        let texto = format!("---\ntipo: decisao\n{fm}---\n# {nome}\n\n## Alternativas\nPostgreSQL, MySQL e MongoDB.\n\n## Decisão\n\n**{escolha}**\n");
        fs::write(self.vault().join(format!("decisions/{nome}.md")), texto).unwrap();
    }
    fn rodar(&self) -> Value {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv"))
            .args(["contradicoes", "--json"])
            .current_dir(self.vault().parent().unwrap())
            .env_clear()
            .env("HOME", &self.0)
            .env("CEMV_XMEM_DB", self.0.join("x.db"))
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
}
impl Drop for Mundo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn motivos(r: &Value) -> Vec<&str> {
    r["descartados"].as_array().unwrap().iter().map(|d| d["motivo"].as_str().unwrap()).collect()
}

#[test]
fn texto_divergente_aponta_os_dois_documentos_sem_tocar_neles() {
    let m = Mundo::novo("texto");
    m.decisao("001 - Banco", "status: aceita\ndata: 2026-01-10\n", "Usar PostgreSQL.");
    m.decisao("002 - Armazenamento", "status: aceita\ndata: 2026-03-10\n", "Usar SQLite.");
    m.decisao("003 - Reforco", "status: aceita\n", "Manter SQLite em vez de PostgreSQL.");
    let antes = fs::read_to_string(m.vault().join("decisions/001 - Banco.md")).unwrap();
    let r = m.rodar();
    let c = r["conflitos"].as_array().unwrap();
    assert_eq!(c.len(), 2, "{r}");
    assert!(c.iter().all(|x| x["nivel"] == "possivel" && x["a"]["nota"] == "decisions/001 - Banco.md"), "{r}");
    assert_eq!(antes, fs::read_to_string(m.vault().join("decisions/001 - Banco.md")).unwrap());
    assert!(!m.0.join("x.db").exists(), "não cria índice");
}

#[test]
fn evolucao_proposta_excecao_e_outro_componente_nao_sao_contradicao() {
    for (nome, fm_a, fm_b, motivo) in [
        ("substitui", "status: aceita\n", "status: aceita\nsubstitui: \"[[001 - A]]\"\n", "decisão substituída ou inativa"),
        ("status", "status: substituida\n", "status: aceita\n", "decisão substituída ou inativa"),
        ("proposta", "status: aceita\n", "status: proposta\nsubstitui: \"[[001 - A]]\"\n", "alternativa em avaliação"),
        ("componente", "componente: api\n", "componente: app\n", "componentes diferentes"),
        ("tema", "tema: cache\n", "tema: relatorios\n", "temas diferentes"),
        ("excecao", "status: aceita\n", "excecao-de: \"[[001 - A]]\"\n", "exceção declarada"),
        ("periodos", "valido-ate: 2099-01-31\n", "valido-desde: 2099-02-01\n", "períodos de validade separados"),
        ("vencida", "valido-ate: 2000-01-01\n", "status: aceita\n", "validade encerrada"),
    ] {
        let m = Mundo::novo(nome);
        m.decisao("001 - A", fm_a, "Usar PostgreSQL.");
        m.decisao("002 - B", fm_b, "Usar SQLite.");
        let r = m.rodar();
        assert!(r["conflitos"].as_array().unwrap().is_empty(), "{nome}: {r}");
        assert_eq!(motivos(&r), [motivo], "{nome}");
    }
}

#[test]
fn proposta_nao_derruba_a_vigente() {
    let m = Mundo::novo("vigente");
    m.decisao("001 - A", "status: aceita\n", "Usar PostgreSQL.");
    m.decisao("002 - B", "status: aceita\n", "Usar SQLite.");
    m.decisao("003 - C", "status: proposta\nsubstitui: 001\n", "Avaliar.");
    assert_eq!(m.rodar()["conflitos"].as_array().unwrap().len(), 1);
}

#[test]
fn campos_estruturados_e_relacao_declarada() {
    let m = Mundo::novo("campos");
    m.decisao("001 - A", "componente: api\nescolhas:\n  serializacao: serde 1\n", "Fixar a biblioteca.");
    m.decisao("002 - B", "componente: api\nescolhas:\n  serializacao: serde 2\n", "Atualizar a biblioteca.");
    m.decisao("003 - C", "componente: app\ncontradiz: \"[[001 - A]]\"\n", "Outra direção.");
    let r = m.rodar();
    let niveis: Vec<_> = r["conflitos"].as_array().unwrap().iter().map(|c| c["nivel"].as_str().unwrap()).collect();
    assert_eq!(niveis, ["declarada", "divergente"], "{r}");
}
