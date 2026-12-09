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

fn segundo_projeto(m: &Mundo) {
    let v = m.home.join("dev/cofre/cofreSecondBrain");
    fs::create_dir_all(v.join("decisions")).unwrap();
    fs::write(v.join("_secondbrain.md"), "---\nschema: 2\nsensibilidade: alta\npapeis:\n  decisoes: decisions/\n---\n").unwrap();
    fs::write(v.join("decisions/001 - Segredo de fila.md"), "---\ntipo: decisao\ndata: 2026-11-01\nstatus: aceita\nresumo: fila de pedidos com chave rotativa\n---\n\n# 001 — Segredo de fila\n\n## Contexto\n\nCORPO-SIGILOSO-DO-COFRE sobre a fila de pedidos.\n").unwrap();
}

#[test]
fn busca_entre_projetos_nao_vaza_corpo_de_vault_restrito() {
    let m = Mundo::novo("f");
    segundo_projeto(&m);
    m.ok(&["index"]);
    let out = m.ok(&["recall", "fila de pedidos"]);
    assert!(out.contains("Segredo de fila"), "o título aparece: {out}");
    assert!(!out.contains("CORPO-SIGILOSO-DO-COFRE"), "o corpo do vault restrito não sai fora dele: {out}");
    let json = m.ok(&["precedentes", "fila de pedidos"]);
    assert!(!json.contains("CORPO-SIGILOSO-DO-COFRE"), "{json}");
}

#[test]
fn hooks_nao_mandam_rodar_comando_que_nao_existe() {
    let m = Mundo::novo("g");
    m.ok(&["index"]);
    let cwd = m.home.join("dev/app-loja");
    let out = m.ok(&["hook-context", "--cwd", cwd.to_str().unwrap()]);
    for proibido in ["xmem.py", "python3", ".py`"] {
        assert!(!out.contains(proibido), "o hook citou {proibido}: {out}");
    }
}

#[test]
fn consultas_e_relatorios_rodam() {
    let m = Mundo::novo("h");
    m.ok(&["index"]);
    for args in [
        &["status"][..], &["vaults"], &["uso"], &["patterns"], &["dups"], &["graph"], &["painel", "app-loja"], &["continuidade", "app-loja"],
        &["insights", "--period", "30d"], &["digest", "fila", "--project", "app-loja"], &["absorb-check", "Usar fila para pedidos", "--project", "app-loja"],
        &["board", "semana"], &["board", "agenda"], &["board", "propose", "app-loja"], &["reconcile", "app-loja"], &["spec", "relatorio"],
        &["auto", "avisos", "app-loja"], &["auto", "semanal", "app-loja"], &["auto", "rascunho-estado", "app-loja"], &["session-close", "app-loja"],
    ] {
        let (c, s) = m.rodar(args);
        assert_eq!(c, 0, "cemv {args:?}: {s}");
        assert!(!s.contains("panicked"), "cemv {args:?}: {s}");
    }
    let j = m.ok(&["insights", "--json"]);
    serde_json::from_str::<serde_json::Value>(j.trim()).expect("insights --json devolve JSON");
}

#[test]
fn comando_desconhecido_e_help_nao_executam() {
    let m = Mundo::novo("i");
    let (c, s) = m.rodar(&["inexistente"]);
    assert_ne!(c, 0);
    assert!(s.contains("desconhecido"), "{s}");
    let (c, s) = m.rodar(&["board", "add", "app-loja", "nao-deve-gravar", "--help"]);
    assert_eq!(c, 0);
    assert!(s.contains("cemv"), "{s}");
    assert!(!m.vault().join("quadro.md").exists(), "--help não executa o comando");
}

#[test]
fn guarda_barra_caminho_pessoal_e_deixa_texto_limpo_passar() {
    let m = Mundo::novo("j");
    let repo = m.home.join("repo");
    fs::create_dir_all(&repo).unwrap();
    let git = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&repo).env("HOME", &m.home).output().unwrap().status.success(), "{a:?}");
    git(&["init", "-q"]);
    fs::write(repo.join("limpo.md"), "Exemplo com app-loja e projeto-exemplo.\n").unwrap();
    git(&["add", "limpo.md"]);
    let rodar = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).current_dir(&repo).env_clear().env("PATH", std::env::var("PATH").unwrap())
            .env("HOME", &m.home).env("GUARD_REPO", &repo).env("CEMV_SEM_USO", "1").output().unwrap();
        (o.status.code().unwrap_or(-1), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
    };
    assert_eq!(rodar(&["guard", "--staged"]).0, 0, "texto limpo passa");
    let pessoal = format!("{}/{}/{}/notas\n", "", "home", "alguem");
    fs::write(repo.join("sujo.md"), pessoal).unwrap();
    git(&["add", "sujo.md"]);
    let (c, s) = rodar(&["guard", "--staged"]);
    assert_ne!(c, 0, "caminho da pasta pessoal é barrado: {s}");
}

#[test]
fn eval_mede_acha_atual_e_nenhuma() {
    let m = Mundo::novo("k");
    let casos = m.home.join("casos.json");
    fs::write(&casos, r#"[
        ["fila para pedidos no checkout", "decisions/001", null, "acha a decisão"],
        ["receita de bolo de cenoura com cobertura", "", null, "nada responde", "nenhuma"]
    ]"#).unwrap();
    let out = m.ok(&["eval", "--local", casos.to_str().unwrap()]);
    assert!(out.contains("#1") || out.contains("#2") || out.contains("#3"), "a decisão esperada aparece no top 3: {out}");
    assert!(out.contains("hit@3 1/1"), "{out}");
    assert!(out.contains("nenhuma 1/1"), "o motor sabe que não sabe: {out}");
    let (c, s) = m.rodar(&["eval", "--local", "/nao/existe.json"]);
    assert_ne!(c, 0);
    assert!(s.contains("sem casos"), "{s}");
}
