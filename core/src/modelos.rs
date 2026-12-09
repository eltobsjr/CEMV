//! Modelos do setup, embutidos no binário. Porte de `scripts/modelos.py`: nunca sobrescreve arquivo existente e um modelo
//! do próprio vault (`templates/{papel}.md`) vence o embutido.

use crate::args::Args;
use crate::cli::json_bonito;
use indexmap::{IndexMap, IndexSet};
use regex::Regex;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

struct Modelo {
    id: &'static str,
    arquivo: &'static str,
    papel: Option<&'static str>,
    descricao: &'static str,
    texto: &'static str,
}

macro_rules! modelo {
    ($id:expr, $arq:expr, $papel:expr, $desc:expr) => {
        Modelo { id: $id, arquivo: $arq, papel: $papel, descricao: $desc, texto: include_str!(concat!("../../modelos/", $arq)) }
    };
}

const CATALOGO: &[Modelo] = &[
    modelo!("app/mobile/estrutura", "app/mobile/estrutura.md", None, "estrutura de pastas sugerida (mobile)"),
    modelo!("app/mobile/spec-inicial", "app/mobile/spec-inicial.md", Some("feature"), "spec inicial com critérios e verificação (mobile)"),
    modelo!("app/mobile/teste", "app/mobile/teste-esqueleto.dart", None, "esqueleto de teste (mobile)"),
    modelo!("app/mobile/verificacao", "app/mobile/verificacao.md", None, "comandos de verificação (mobile)"),
    modelo!("app/web-banco/estrutura", "app/web-banco/estrutura.md", None, "estrutura de pastas sugerida (web-banco)"),
    modelo!("app/web-banco/spec-inicial", "app/web-banco/spec-inicial.md", Some("feature"), "spec inicial com critérios e verificação (web-banco)"),
    modelo!("app/web-banco/teste", "app/web-banco/teste-esqueleto.test.ts", None, "esqueleto de teste (web-banco)"),
    modelo!("app/web-banco/verificacao", "app/web-banco/verificacao.md", None, "comandos de verificação (web-banco)"),
    modelo!("app/cli/estrutura", "app/cli/estrutura.md", None, "estrutura de pastas sugerida (cli)"),
    modelo!("app/cli/spec-inicial", "app/cli/spec-inicial.md", Some("feature"), "spec inicial com critérios e verificação (cli)"),
    modelo!("app/cli/teste", "app/cli/test_esqueleto.py", None, "esqueleto de teste (cli)"),
    modelo!("app/cli/verificacao", "app/cli/verificacao.md", None, "comandos de verificação (cli)"),
    modelo!("doc/readme", "doc/readme.md", Some("readme"), "README do projeto"),
    modelo!("doc/visao-geral", "doc/visao-geral.md", Some("visao"), "visão geral"),
    modelo!("doc/decisao", "doc/decisao.md", Some("decisao"), "decisão (MADR)"),
    modelo!("doc/rfc", "doc/rfc.md", Some("rfc"), "RFC com contrato e fatias"),
    modelo!("doc/onboarding", "doc/onboarding.md", Some("onboarding"), "onboarding de quem chega"),
    modelo!("doc/runbook", "doc/runbook.md", Some("runbook"), "runbook de operação"),
    modelo!("doc/api", "doc/api.md", Some("api"), "referência de API"),
    modelo!("doc/changelog", "doc/changelog.md", Some("changelog"), "changelog"),
];

static CHAVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{\s*([a-z0-9_]+)\s*\}\}").unwrap());

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

fn listar(json: bool) {
    if json {
        let v: Vec<Value> = CATALOGO.iter().map(|m| json!({"id": m.id, "arquivo": format!("modelos/{}", m.arquivo), "papel": m.papel, "descricao": m.descricao})).collect();
        println!("{}", json_bonito(&Value::Array(v)));
    } else {
        CATALOGO.iter().for_each(|m| println!("{:28} {}", m.id, m.descricao));
    }
}

/// Devolve o código de saída.
fn preencher(a: &Args, cwd: &Path) -> Result<i32, String> {
    let uso = "uso: cemv modelos preencher <id> --respostas <arquivo.json|-> --destino <arquivo> [--vault V]";
    let (id, destino) = a.pos.get(2).zip(a.val("--destino")).ok_or(uso)?;
    let dados: Value = match a.val("--respostas") {
        Some("-") => {
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t).map_err(e)?;
            serde_json::from_str(&t).map_err(e)?
        }
        Some(f) => serde_json::from_str(&std::fs::read_to_string(cwd.join(f)).map_err(e)?).map_err(e)?,
        None => json!({}),
    };
    let alvo = cwd.join(destino);
    let ja_existe = || {
        println!("já existe, nada foi gravado: {destino}");
        Ok(1)
    };
    if alvo.exists() {
        return ja_existe();
    }
    let m = CATALOGO.iter().find(|m| m.id == id).ok_or_else(|| format!("modelos: modelo desconhecido: {id} (veja `cemv modelos listar`)"))?;
    let proprio: Option<PathBuf> = a.val("--vault").zip(m.papel).map(|(v, p)| cwd.join(v).join("templates").join(format!("{p}.md"))).filter(|p| p.is_file());
    let texto = match &proprio {
        Some(p) => crate::nota::ler_arquivo(p).map_err(e)?,
        None => m.texto.to_string(),
    };
    let mut valores: IndexMap<String, String> = IndexMap::from([("data".to_string(), chrono::Local::now().date_naive().to_string())]);
    for (k, v) in dados.as_object().into_iter().flatten() {
        let v = match v {
            Value::Null => continue,
            Value::String(s) => s.clone(),
            Value::Bool(b) => (if *b { "True" } else { "False" }).into(),
            x => x.to_string(),
        };
        if !v.trim().is_empty() {
            valores.insert(k.clone(), v);
        }
    }
    let mut faltando = IndexSet::new();
    let saida = CHAVE.replace_all(&texto, |c: &regex::Captures| {
        valores.get(&c[1]).cloned().unwrap_or_else(|| {
            faltando.insert(c[1].to_string());
            format!("[NEEDS CLARIFICATION: {}]", &c[1])
        })
    }).into_owned();
    if let Some(p) = alvo.parent() {
        std::fs::create_dir_all(p).map_err(e)?;
    }
    // `create_new`: falha se alguém criou o arquivo no meio do caminho
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&alvo) {
        Ok(mut f) => f.write_all(saida.as_bytes()).map_err(e)?,
        Err(x) if x.kind() == std::io::ErrorKind::AlreadyExists => return ja_existe(),
        Err(x) => return Err(x.to_string()),
    }
    println!("gravado: {destino}{}", if proprio.is_some() { " (modelo do vault)" } else { "" });
    if !faltando.is_empty() {
        faltando.sort();
        println!("sem resposta (ficou [NEEDS CLARIFICATION]): {}", faltando.into_iter().collect::<Vec<_>>().join(", "));
    }
    Ok(0)
}

fn arquivos(d: &Path, nome: &str, out: &mut Vec<(String, PathBuf)>) {
    let (mut dirs, mut arqs) = (Vec::new(), Vec::new());
    for x in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = x.file_name().to_string_lossy().into_owned();
        if x.path().is_dir() {
            if x.file_type().is_ok_and(|t| t.is_dir()) && !n.starts_with('.') {
                dirs.push(n);
            }
        } else if n.ends_with(".md") {
            arqs.push(n);
        }
    }
    arqs.sort();
    let junta = |n: &str| format!("{}/{n}", nome.trim_end_matches('/'));
    out.extend(arqs.iter().map(|f| (junta(f), d.join(f))));
    for x in dirs {
        arquivos(&d.join(&x), &junta(&x), out);
    }
}

/// Chave sem preencher, `[NEEDS CLARIFICATION` aberto e, com `--documentos`, falta de fonte e data no frontmatter.
fn conferir(a: &Args, cwd: &Path) -> i32 {
    let mut arqs: Vec<(String, PathBuf)> = Vec::new();
    for c in &a.pos[2..] {
        let p = cwd.join(c);
        if p.is_dir() {
            arquivos(&p, c, &mut arqs);
        } else {
            arqs.push((c.clone(), p));
        }
    }
    let arqs: IndexMap<String, PathBuf> = arqs.into_iter().collect();
    let mut ruins = 0;
    for (nome, p) in &arqs {
        let achados: Vec<String> = match crate::nota::ler_arquivo(p) {
            Err(x) => vec![format!("não consegui ler: {x}")],
            Ok(t) => {
                let mut v: Vec<String> = CHAVE.find_iter(&t).map(|m| format!("chave sem preencher: {}", m.as_str())).collect();
                let n = t.matches("[NEEDS CLARIFICATION").count();
                if n > 0 {
                    v.push(format!("{n} [NEEDS CLARIFICATION] em aberto"));
                }
                if a.tem("--documentos") {
                    let fm = Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---").unwrap().captures(&t).map_or("", |c| c.get(1).unwrap().as_str());
                    v.extend(["fonte-de-verdade", "conferido-em"].iter().filter(|k| !Regex::new(&format!(r"(?m)^{k}:\s*\S")).unwrap().is_match(fm))
                        .map(|k| format!("sem `{k}:` no frontmatter")));
                }
                v
            }
        };
        if !achados.is_empty() {
            ruins += 1;
            println!("{nome}:\n  - {}", achados.join("\n  - "));
        }
    }
    println!("{} de {} arquivo(s) sem pendência", arqs.len() - ruins, arqs.len());
    (ruins > 0) as i32
}

/// Devolve o código de saída.
pub fn rodar(a: &Args, cwd: &Path) -> Result<i32, String> {
    match a.pos.get(1).map(String::as_str) {
        Some("listar") => listar(a.tem("--json")),
        Some("preencher") => return preencher(a, cwd),
        Some("conferir") => return Ok(conferir(a, cwd)),
        _ => return Err("uso: cemv modelos listar [--json] | preencher <id> --respostas <arq|-> --destino <arq> [--vault V] | conferir <arq|pasta>... [--documentos]".into()),
    }
    Ok(0)
}
