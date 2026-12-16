//! Primeira abertura: o que a janela precisa mostrar para o dono configurar o CEMV, e a marca de que já passou.
use crate::indice::Ambiente;
use crate::regras;
use serde_json::{json, Value};
use std::fs;

type R<T> = Result<T, String>;

/// Sugestões de partida. Nenhuma entra sem o dono marcar e confirmar o texto.
const SUGERIDAS: &[&str] = &[
    "Em cada pedido, avalie se alguma skill do CEMV ajuda (recall, decision, learn, feature, devtrack, audit, regras etc.). Se ajudar, pergunte em uma linha \"Posso rodar /cemv:cemv-NOME para ...?\" e só rode depois do meu sim. Se não ajudar, não comente.",
    "Nunca grave segredo (token, senha, chave ou .env) em commit, nota, log ou resposta. Se achar um, avise sem repetir o valor.",
    "Operação destrutiva (apagar arquivos, reset, push forçado) só com pedido explícito e depois de olhar o alvo.",
    "Antes de propor um commit, rode os testes do projeto e mostre o resultado.",
    "Ao achar algo que pareça errado, leia o contexto e entenda o porquê antes de apontar ou mudar.",
    "Ao encerrar uma sessão de trabalho, proponha registrar o estado e o próximo passo com o /cemv-devtrack.",
];

fn marca(amb: &Ambiente) -> std::path::PathBuf {
    amb.dado("boas-vindas.json")
}

/// A maior versão do plugin no cache do Claude Code.
fn versao_do_plugin(amb: &Ambiente) -> Option<String> {
    let numeros = |v: &str| v.split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    fs::read_dir(amb.home.join(".claude/plugins/cache/cemv/cemv")).ok()?.flatten()
        .map(|d| d.file_name().to_string_lossy().into_owned()).max_by_key(|v| numeros(v))
}

pub fn dados(amb: &Ambiente) -> R<Value> {
    let regras = regras::listar(amb)?;
    let candidatas = regras::candidatas(amb, 8)?;
    let sugeridas: Vec<&str> = SUGERIDAS.iter().copied().filter(|s| !regras.iter().any(|r| r == s)).collect();
    Ok(json!({
        "feito": marca(amb).is_file(), "versao": env!("CARGO_PKG_VERSION"), "regras": regras, "sugeridas": sugeridas,
        "candidatas": candidatas["candidatas"],
        "claude": {"instalado": amb.home.join(".claude").is_dir(), "plugin": versao_do_plugin(amb)},
        "codex": {"instalado": amb.home.join(".codex").is_dir(), "skills": amb.home.join(".agents/skills/cemv-context").exists()},
        "vetores_compilado": cfg!(feature = "vetores"), "modelo": amb.dado("modelo/modelo.json").is_file(),
    }))
}

pub fn concluir(amb: &Ambiente) -> R<Value> {
    let p = marca(amb);
    fs::create_dir_all(p.parent().ok_or("caminho sem pasta")?).map_err(|e| e.to_string())?;
    fs::write(p, json!({"versao": env!("CARGO_PKG_VERSION")}).to_string()).map_err(|e| e.to_string())?;
    Ok(json!({"feito": true}))
}
