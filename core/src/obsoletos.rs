//! Conteúdo que pede revisão no vault atual. Só leitura. Idade sozinha nunca é motivo: cada apontamento
//! traz uma evidência local (validade vencida, nota superada, arquivo que sumiu ou versão que mudou).
use crate::{args::Args, checagem, contradicoes, nota, sessao, solucoes, vault};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::LazyLock,
};

const PULAR: &[&str] = &["node_modules", "target", "build", "dist", "venv", "vendor", "__pycache__"];
const MAX_ARQUIVOS: usize = 20_000;

/// Arquivos do projeto, como caminho relativo (sem dependências, build e pastas ocultas).
fn arquivos(raiz: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut fila = vec![raiz.to_path_buf()];
    while let Some(d) = fila.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() && !n.starts_with('.') && !PULAR.contains(&n.as_str()) && !n.ends_with("SecondBrain") {
                fila.push(e.path());
            } else if t.is_file() && out.len() < MAX_ARQUIVOS {
                out.push(e.path().strip_prefix(raiz).unwrap_or(&e.path()).to_string_lossy().into_owned());
            }
        }
    }
    out
}

/// Versão declarada de cada dependência, na raiz e um nível abaixo. Nome com versões diferentes fica de fora.
fn dependencias(projeto: &Path) -> BTreeMap<String, String> {
    static TOML: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?m)^([A-Za-z0-9_-]+)\s*=\s*(?:"|\{[^}\n]*?\bversion\s*=\s*")[\^~=>\s]*(\d[0-9.]*)"#).unwrap()
    });
    static REQ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^([A-Za-z0-9_.-]+)\s*==\s*(\d[0-9.]*)").unwrap());
    static PUB: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^  ([a-z0-9_]+):\s*[\^>=]*(\d[0-9.]*)").unwrap());
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\^~=v>\s]*(\d[0-9.]*)").unwrap());
    let mut pastas = vec![projeto.to_path_buf()];
    pastas.extend(std::fs::read_dir(projeto).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| !PULAR.contains(&n.to_string_lossy().as_ref()))));
    let mut todas: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut por = |nome: &str, v: &str| {
        todas.entry(nome.to_lowercase()).or_default().insert(v.trim_end_matches('.').to_string());
    };
    for p in pastas {
        let ler = |f: &str| std::fs::read_to_string(p.join(f)).unwrap_or_default();
        if let Ok(j) = serde_json::from_str::<Value>(&ler("package.json")) {
            for secao in ["dependencies", "devDependencies"] {
                for (nome, v) in j[secao].as_object().into_iter().flatten() {
                    if let Some(c) = v.as_str().and_then(|v| NUM.captures(v)) {
                        por(nome, &c[1]);
                    }
                }
            }
        }
        // só as seções de dependências do Cargo.toml: `version` do próprio pacote não é dependência
        let cargo = ler("Cargo.toml");
        for bloco in cargo.split("\n[").filter(|b| b.lines().next().is_some_and(|l| l.contains("dependencies"))) {
            for c in TOML.captures_iter(bloco) {
                por(&c[1], &c[2]);
            }
        }
        for c in REQ.captures_iter(&ler("requirements.txt")) {
            por(&c[1], &c[2]);
        }
        for c in PUB.captures_iter(&ler("pubspec.yaml")) {
            por(&c[1], &c[2]);
        }
    }
    todas.into_iter().filter(|(_, v)| v.len() == 1).map(|(k, v)| (k, v.into_iter().next().unwrap())).collect()
}

pub(crate) fn analisar(v: &Path) -> Result<Vec<Value>, String> {
    static CAMINHO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"`((?:[\w.-]+/)+[\w.-]+\.(?:rs|py|js|ts|tsx|jsx|java|go|dart|rb|php|sql|sh|toml|yaml|yml))(?::\d+)?`").unwrap()
    });
    static VERSAO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:(.*?)\s+)?v?(\d+(?:\.\d+)*)$").unwrap());
    let projeto = v.parent().unwrap_or(v);
    let (existentes, deps) = (arquivos(projeto), dependencias(projeto));
    let mut achados = checagem::sinais_de_revisao(v);
    let versao_mudou = |alvo: &str, nome: &str, citada: &str| -> Option<Value> {
        let nome = nome.trim().to_lowercase();
        let (atual, c) = (deps.get(&nome)?, VERSAO.captures(citada.trim())?);
        (!contradicoes::versoes_compativeis(&c[2], atual))
            .then(|| json!({"nota": alvo, "motivo": "versao", "detalhe": format!("cita {nome} {}, o projeto usa {atual}", &c[2])}))
    };
    for p in vault::arquivos_md(v) {
        if p.is_symlink() || !p.is_file() {
            continue;
        }
        let rel = p.strip_prefix(v).unwrap().to_string_lossy().into_owned();
        let raw = nota::ler_arquivo(&p).map_err(|e| format!("{rel}: {e}"))?;
        let (fm, corpo) = nota::ler(&raw);
        let campo = |k: &str| fm.get(k).map(nota::Valor::plano).unwrap_or_default();
        // histórico (devtrack, commits) descreve o passado: não envelhece
        if !["decisao", "feature", "rfc", "padrao", "nota"].contains(&campo("tipo").as_str())
            || checagem::inativa(&campo("status"), &campo("substituida-por"))
        {
            continue;
        }
        if let Some(nota::Valor::Mapa(m)) = fm.get("escolhas") {
            for (chave, valor) in m {
                let valor = valor.plano();
                if let Some(c) = VERSAO.captures(valor.trim()) {
                    let nome = c.get(1).map_or(chave.as_str(), |x| x.as_str()).to_string();
                    achados.extend(versao_mudou(&rel, &nome, &valor));
                }
            }
        }
        for c in CAMINHO.captures_iter(corpo) {
            let citado = &c[1];
            let sufixo = format!("/{citado}");
            if !citado.contains("..") && !existentes.iter().any(|f| f == citado || f.ends_with(&sufixo)) && !v.join(citado).exists() {
                achados.push(json!({"nota": rel, "motivo": "arquivo-ausente", "detalhe": citado}));
            }
        }
    }
    for (id, stack, versao) in solucoes::versoes(v)? {
        achados.extend(versao_mudou(&format!("solucao:{id}"), &stack, &versao));
    }
    achados.sort_by_key(|a| (a["nota"].to_string(), a["motivo"].to_string(), a["detalhe"].to_string()));
    achados.dedup();
    Ok(achados)
}

pub fn rodar(home: &Path, cwd: &Path, a: &Args) -> Result<(), String> {
    a.validar_opcoes(&["--json"])?;
    if a.pos.len() != 1 {
        return Err("execute obsoletos na pasta do projeto".into());
    }
    let v = sessao::achar_vault(home, cwd).ok_or("projeto sem manifesto")?;
    let achados = analisar(&v)?;
    if a.tem("--json") {
        println!("{}", json!(achados));
    } else if achados.is_empty() {
        println!("Nada a revisar pelas evidências locais.");
    } else {
        for x in &achados {
            let t = |k: &str| x[k].as_str().unwrap_or_default().to_string();
            println!("[{}] {}: {}", t("motivo"), t("nota"), t("detalhe"));
        }
        println!("Revisar não é apagar: confirme e, se superou, use `cemv versao substituir`.");
    }
    Ok(())
}
