//! Orçamento de contexto das skills: quanto cada uma custa em caracteres e em tokens estimados (caracteres / 4).
//! Porte de `scripts/orcamento.py`; os números de base e de teto têm de acompanhar os de lá.

use crate::args::Args;
use crate::cli::json_bonito;
use regex::Regex;
use serde_json::{json, Value};
use std::path::Path;

const ALIAS: &str = "secondbrain-"; // skills-alias do nome antigo (até a 1.0)
const BASE: (usize, usize) = (10433, 99334);
const TETO: (usize, usize) = (4600, 96000);

fn tokens(n: usize) -> usize {
    n.div_ceil(4)
}

/// (description, corpo) de um SKILL.md.
fn partes(texto: &str) -> (String, &str) {
    let Some(m) = Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---\r?\n?").unwrap().captures(texto) else { return (String::new(), texto) };
    let fm = m.get(1).unwrap().as_str();
    // o bloco vai até a próxima chave do frontmatter ou o fim
    let descricao = Regex::new(r"(?m)^description:[ \t]*\|?[ \t]*\n?").unwrap().find(fm).map_or(String::new(), |d| {
        let resto = &fm[d.end()..];
        let chave = Regex::new(r"(?m)^[A-Za-z][A-Za-z0-9_-]*:").unwrap();
        resto[..chave.find(resto).map_or(resto.len(), |x| x.start())].to_string()
    });
    (descricao, &texto[m.get(0).unwrap().end()..])
}

fn medir(raiz: &Path) -> Result<Value, String> {
    let base = raiz.join("skills");
    let mut nomes: Vec<String> = std::fs::read_dir(&base).map_err(|e| format!("orcamento: {}: {e}", base.display()))?.flatten()
        .map(|x| x.file_name().to_string_lossy().into_owned()).collect();
    nomes.sort();
    let oculta = Regex::new(r"(?m)^disable-model-invocation:\s*true").unwrap();
    let (mut skills, mut aliases, mut td, mut tc) = (Vec::new(), 0, 0, 0);
    for d in nomes {
        let p = base.join(&d).join("SKILL.md");
        if !p.is_file() {
            continue;
        }
        if d.starts_with(ALIAS) {
            aliases += 1;
            continue;
        }
        let texto = crate::nota::ler_arquivo(&p).map_err(|e| e.to_string())?;
        let (desc, corpo) = partes(&texto);
        let (nd, nc) = (desc.chars().count(), corpo.chars().count());
        let no_contexto = !oculta.is_match(texto.split("\n---").next().unwrap_or(""));
        td += if no_contexto { nd } else { 0 };
        tc += nc;
        skills.push(json!({"nome": d, "descricao": nd, "corpo": nc, "linhas": crate::texto::linhas(&texto).len(),
            "no_contexto": no_contexto, "tokens_descricao": tokens(nd), "tokens_corpo": tokens(nc)}));
    }
    Ok(json!({"skills": skills, "aliases": aliases, "descricoes": td, "corpos": tc, "tokens_descricoes": tokens(td), "tokens_corpos": tokens(tc),
        "base": {"descricoes": BASE.0, "corpos": BASE.1}, "teto": {"descricoes": TETO.0, "corpos": TETO.1}}))
}

pub fn rodar(a: &Args, cwd: &Path) -> Result<(), String> {
    // sem `--raiz`, o plugin é o repositório (ou a pasta) onde o comando roda
    let raiz = match a.val("--raiz") {
        Some(r) => cwd.join(r),
        None => cwd.ancestors().find(|p| p.join("skills").is_dir()).ok_or("orcamento: não achei a pasta skills/; use --raiz <pasta do plugin>")?.into(),
    };
    let r = medir(&raiz)?;
    if a.tem("--json") {
        println!("{}", json_bonito(&r));
        return Ok(());
    }
    let n = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    println!("{:28} {:>7} {:>7} {:>6}", "skill", "descr.", "corpo", "linhas");
    let mut skills: Vec<&Value> = r["skills"].as_array().into_iter().flatten().collect();
    skills.sort_by_key(|s| std::cmp::Reverse(n(&s["corpo"])));
    for s in skills {
        println!("{:28} {:7} {:7} {:6}", s["nome"].as_str().unwrap_or(""), n(&s["descricao"]), n(&s["corpo"]), n(&s["linhas"]));
    }
    for (k, rotulo, base, teto) in [("descricoes", "descrições (toda sessão)", BASE.0, TETO.0), ("corpos", "corpos (quando a skill roda)", BASE.1, TETO.1)] {
        let v = n(&r[k]);
        println!("{rotulo}: {v} caracteres ≈ {} tokens; base {base} ({:+}); teto {teto}", tokens(v), v as i64 - base as i64);
    }
    Ok(())
}
