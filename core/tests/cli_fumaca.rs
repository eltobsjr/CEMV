//! Fumaça do binário: os comandos que as skills e os hooks chamam, contra um vault fictício, num HOME temporário.
//! Substitui, em parte, as comparações com o motor em Python (na tag git `python-final`).
use std::path::PathBuf;
use std::process::Command;
use std::fs;

struct Mundo {
    home: PathBuf,
}

impl Mundo {
    fn novo(nome: &str) -> Mundo {
        let home = std::env::temp_dir().join(format!("cemv-fumaca-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&home);
        let v = home.join("dev/app-loja/app-lojaSecondBrain");
        for d in ["devtrack", "decisions", "features"] {
            fs::create_dir_all(v.join(d)).unwrap();
        }
        let w = |rel: &str, txt: &str| fs::write(v.join(rel), txt).unwrap();
        w("_secondbrain.md", "---\nschema: 2\nquadro: derivado\npapeis:\n  devtrack: devtrack/\n  decisoes: decisions/\n  features: features/\n  estado: ESTADO.md\n---\n");
        w("devtrack/2026-12-01 - Sessão um.md", "---\ntipo: devtrack\ndata: 2026-12-01\n---\n\n# Sessão um\n\n- [ ] Implementar o cupom de desconto\n- [ ] Revisar o checkout\n- [x] Criar a tela de login\n");
        w("decisions/001 - Usar fila para pedidos.md", "---\ntipo: decisao\ndata: 2026-11-20\nstatus: aceita\nresumo: Pedidos entram numa fila para não travar o checkout\n---\n\n# 001 — Usar fila para pedidos\n\n## Contexto\n\nO checkout travava em pico.\n");
        w("features/001 - Cupom.md", "---\ndata: 2026-12-01\nstatus: planejada\nresumo: cupom de desconto\n---\n\n# 001 — Cupom\n\n## Critérios de aceitação\n\n| # | Critério | Verificação | Status |\n|---|---|---|---|\n| CA01 | Aplica o desconto | `true` | 🔲 Pendente |\n");
        w("ESTADO.md", "---\ntipo: estado\n---\n\n# Estado\n\n## Agora\n\nCupom em andamento.\n\n## Próximo passo\n\n1. Implementar o cupom de desconto\n");
        Mundo { home }
    }
    fn vault(&self) -> PathBuf {
        self.home.join("dev/app-loja/app-lojaSecondBrain")
    }
    fn rodar(&self, args: &[&str]) -> (i32, String) {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).current_dir(self.home.join("dev/app-loja")).env_clear()
            .env("PATH", std::env::var("PATH").unwrap()).env("HOME", &self.home).env("CEMV_XMEM_DB", self.home.join("x.db")).env("CEMV_SEM_USO", "1")
            .output().unwrap();
        (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    }
    fn ok(&self, args: &[&str]) -> String {
        let (c, s) = self.rodar(args);
        assert_eq!(c, 0, "cemv {args:?} saiu com {c}: {s}");
        s
    }
}

impl Drop for Mundo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}

#[test]
fn indice_busca_e_proximo_numero() {
    let m = Mundo::novo("a");
    m.ok(&["index"]);
    assert!(m.ok(&["search", "fila pedidos", "--project", "app-loja"]).contains("Usar fila para pedidos"));
    let v = m.vault();
    assert!(m.ok(&["proximo", "decisoes", "--vault", v.to_str().unwrap()]).contains("002"), "maior número + 1");
    assert!(m.ok(&["proximo", "features", "--vault", v.to_str().unwrap()]).contains("002"));
}

#[test]
fn quadro_deriva_cria_e_move() {
    let m = Mundo::novo("b");
    m.ok(&["index"]);
    let s = m.ok(&["board", "summary"]);
    assert!(s.contains("app-loja"), "{s}");
    assert!(m.ok(&["board", "show", "--project", "app-loja"]).contains("Implementar o cupom de desconto"));
    m.ok(&["board", "add", "app-loja", "Escrever o manual do lojista"]);
    assert!(m.ok(&["board", "show", "--project", "app-loja"]).contains("Escrever o manual do lojista"));
    assert!(m.vault().join("quadro.md").is_file(), "o quadro só nasce quando alguém mexe");
}

#[test]
fn spec_status_e_verificar_pedem_aprovacao() {
    let m = Mundo::novo("c");
    let s = m.ok(&["spec", "status", "--spec", "001"]);
    assert!(s.contains("CA01"), "{s}");
    // sem aprovação do dono, o comando da coluna Verificação não roda
    let (_, out) = m.rodar(&["spec", "verificar", "--spec", "001"]);
    assert!(out.contains("aprov"), "{out}");
    assert!(!m.vault().join("features/001 - Cupom.md").metadata().unwrap().permissions().readonly());
    let texto = fs::read_to_string(m.vault().join("features/001 - Cupom.md")).unwrap();
    assert!(texto.contains("🔲 Pendente"), "nada vira ✅ sem prova");
}

#[test]
fn check_indice_detectar_e_hooks() {
    let m = Mundo::novo("d");
    let v = m.vault();
    let (c, s) = m.rodar(&["check", v.to_str().unwrap()]);
    assert!(c == 0 || c == 1, "check: {s}");
    assert!(m.ok(&["build-index", v.to_str().unwrap(), "--stdout"]).contains("Usar fila para pedidos"));
    let j = m.ok(&["detectar", ".", "--json"]);
    serde_json::from_str::<serde_json::Value>(j.trim()).expect("detectar --json devolve JSON");
    m.ok(&["hook-context", "--cwd", m.home.join("dev/app-loja").to_str().unwrap()]);
    m.ok(&["session-end", "--cwd", m.home.join("dev/app-loja").to_str().unwrap()]);
}

#[test]
fn modelos_embutidos_e_orcamento() {
    let m = Mundo::novo("e");
    assert!(m.ok(&["modelos", "listar"]).contains("doc/runbook"), "os modelos vêm dentro do binário");
    assert!(m.ok(&["orcamento", "--raiz", concat!(env!("CARGO_MANIFEST_DIR"), "/..")]).contains("teto"));
}
