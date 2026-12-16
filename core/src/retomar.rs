//! Retomar o trabalho num terminal: o prompt vem do `ESTADO.md` e o agente é escolhido na hora.
//! Nada passa por shell: o prompt é um argumento só, e só os agentes e terminais listados aqui rodam.
use crate::indice::Ambiente;
use crate::{indice, nota};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const AGENTES: [(&str, &str); 3] = [("claude", "Claude Code"), ("codex", "Codex"), ("opencode", "OpenCode")];
const TERMINAIS: [&str; 9] = ["ptyxis", "kitty", "gnome-terminal", "konsole", "alacritty", "foot", "wezterm", "ghostty", "xterm"];
const MAX_PROMPT: usize = 8000;

/// Procura no PATH e nas pastas de usuário: a janela aberta pelo menu nem sempre herda o PATH do terminal.
fn achar(home: &Path, nome: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").iter().flat_map(std::env::split_paths)
        .chain([".local/bin", ".opencode/bin", ".npm-global/bin", ".bun/bin", ".cargo/bin"].map(|d| home.join(d)))
        .map(|d| d.join(nome)).find(|p| p.is_file())
}

/// A seção `## Prompt de retomada` do estado, sem as cercas de código.
pub fn secao(texto: &str) -> Option<String> {
    let mut dentro = false;
    let mut linhas = Vec::new();
    for l in texto.lines() {
        if l.starts_with("## ") {
            dentro = l[3..].trim().eq_ignore_ascii_case("prompt de retomada");
        } else if dentro && !l.trim_start().starts_with("```") {
            linhas.push(l);
        }
    }
    Some(linhas.join("\n").trim().to_string()).filter(|x| !x.is_empty())
}

fn prompt(nome: &str, vault: &Path) -> (String, &'static str) {
    let rel = indice::papeis(vault).get("estado").cloned().unwrap_or_else(|| "ESTADO.md".into());
    if let Some(p) = nota::ler_arquivo(&vault.join(&rel)).ok().and_then(|t| secao(&t)) {
        return (p, "estado");
    }
    let pasta_vault = vault.file_name().unwrap_or_default().to_string_lossy();
    let proximo = crate::painel::estado(vault)["proximo_passo"].as_str().map(str::to_string)
        .map(|p| format!("\nPróximo passo registrado: {p}")).unwrap_or_default();
    (format!("Retome o trabalho no projeto {nome}. Leia {pasta_vault}/{rel} antes de agir.{proximo}\nConfirme comigo antes de alterar arquivos."), "automatico")
}

/// Argumentos do agente. O `--` impede que um prompt começando com `-` vire opção.
fn do_agente(id: &str, prompt: &str) -> Vec<String> {
    match id {
        "opencode" => vec![format!("--prompt={prompt}")],
        _ => vec!["--".into(), prompt.into()],
    }
}

/// Como cada terminal abre uma janela numa pasta rodando um comando.
pub fn no_terminal(terminal: &str, pasta: &str, comando: &[String]) -> Vec<String> {
    let antes: Vec<String> = match terminal {
        "ptyxis" => vec!["--new-window".into(), format!("--working-directory={pasta}"), "--".into()],
        "kitty" => vec![format!("--directory={pasta}")],
        "gnome-terminal" => vec![format!("--working-directory={pasta}"), "--".into()],
        "konsole" => vec!["--workdir".into(), pasta.into(), "-e".into()],
        "alacritty" => vec!["--working-directory".into(), pasta.into(), "-e".into()],
        "foot" => vec![format!("--working-directory={pasta}")],
        "wezterm" => vec!["start".into(), "--cwd".into(), pasta.into(), "--".into()],
        "ghostty" => vec![format!("--working-directory={pasta}"), "-e".into()],
        _ => vec!["-e".into()],
    };
    antes.into_iter().chain(comando.iter().cloned()).collect()
}

/// Sem `sim`, devolve o que será aberto. Com `sim`, abre o terminal com o agente e o prompt confirmados.
pub(crate) fn executar(amb: &Ambiente, nome: &str, vault: &Path, pasta: &Path, p: &Value) -> Result<Value, String> {
    let agentes: Vec<(&str, &str, PathBuf)> = AGENTES.iter().filter_map(|(id, n)| achar(&amb.home, id).map(|c| (*id, *n, c))).collect();
    let terminal = TERMINAIS.iter().find_map(|t| achar(&amb.home, t).map(|c| (*t, c)));
    if p["sim"] != true {
        let (texto, origem) = prompt(nome, vault);
        return Ok(json!({"pasta": pasta, "prompt": texto, "origem": origem, "terminal": terminal.map(|t| t.0),
            "agentes": agentes.iter().map(|(id, n, _)| json!([id, n])).collect::<Vec<_>>()}));
    }
    abrir(amb, pasta, p)
}

/// Agentes encontrados nesta máquina e o terminal que abriria.
pub(crate) fn disponiveis(amb: &Ambiente) -> Value {
    let agentes: Vec<Value> = AGENTES.iter().filter(|(id, _)| achar(&amb.home, id).is_some()).map(|(id, n)| json!([id, n])).collect();
    json!({"agentes": agentes, "terminal": TERMINAIS.iter().find(|t| achar(&amb.home, t).is_some())})
}

/// Abre o terminal na pasta com o agente e o prompt de `p`, já confirmados pelo dono.
pub(crate) fn abrir(amb: &Ambiente, pasta: &Path, p: &Value) -> Result<Value, String> {
    let texto = p["prompt"].as_str().map(str::trim).unwrap_or("");
    if texto.is_empty() || texto.len() > MAX_PROMPT || texto.contains('\0') {
        return Err("prompt vazio ou longo demais".into());
    }
    let (id, binario) = AGENTES.iter().filter(|a| Some(a.0) == p["agente"].as_str()).find_map(|(id, _)| achar(&amb.home, id).map(|c| (*id, c))).ok_or("agente indisponível nesta máquina")?;
    let (nome_terminal, caminho) = TERMINAIS.iter().find_map(|t| achar(&amb.home, t).map(|c| (*t, c))).ok_or("não achei um terminal conhecido")?;
    let comando: Vec<String> = std::iter::once(binario.to_string_lossy().into_owned()).chain(do_agente(id, texto)).collect();
    let mut filho = Command::new(caminho).args(no_terminal(nome_terminal, &pasta.to_string_lossy(), &comando)).current_dir(pasta)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|e| format!("o terminal não abriu: {e}"))?;
    std::thread::spawn(move || filho.wait());
    Ok(json!({"aberto": nome_terminal, "agente": id}))
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn prompt_e_um_argumento_so_e_nunca_vira_opcao() {
        let malicioso = "--dangerously-skip-permissions; rm -rf ~ $(id)";
        let mut c = vec!["/bin/claude".to_string()];
        c.extend(do_agente("claude", malicioso));
        let a = no_terminal("ptyxis", "/p com espaço", &c);
        assert_eq!(a[1], "--working-directory=/p com espaço");
        assert_eq!(a[a.len() - 2..], ["--".to_string(), malicioso.to_string()]);
    }

    #[test]
    fn le_so_a_secao_do_prompt() {
        let t = "# Estado\n## Agora\nx\n## Prompt de retomada\n```\nContinue o cupom.\n```\n## Fatos voláteis\ny\n";
        assert_eq!(secao(t).as_deref(), Some("Continue o cupom."));
        assert_eq!(secao("## Agora\nx\n"), None);
    }
}
