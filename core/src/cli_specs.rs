//! `cemv spec`: situação, aprovação, verificação, relatório e SISTEMA.md. Porte de `specs.cmd` em `scripts/specs.py`.
//! A saída de um vault restrito só sai na pasta do projeto dele.

use crate::args::Args;
use crate::cli::{json_bonito, liberar_vault};
use crate::indice::{self, Ambiente};
use crate::{quadro, sessao, specs};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn t(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn simbolo(r: &str) -> &'static str {
    match r {
        "passou" => "✓",
        "falhou" | "tempo-esgotado" | "erro" => "✗",
        "aguarda-aprovacao" => "?",
        "manual" | "vazia" => "·",
        "descartado" => "-",
        "aviso" => "!",
        _ => "?",
    }
}

fn achar_o_vault(amb: &Ambiente, a: &Args, projeto: Option<&String>, cwd: &Path) -> Option<PathBuf> {
    if let Some(v) = a.val("--vault").filter(|v| !v.is_empty()) {
        return std::path::absolute(v).ok().filter(|v| v.join("_secondbrain.md").is_file());
    }
    projeto.and_then(|p| indice::conectar_leitura(amb).and_then(|c| quadro::vault_de(&c, p))).or_else(|| sessao::achar_vault(&amb.home, cwd))
}

/// Devolve o código de saída.
pub fn rodar(amb: &Ambiente, a: &Args, cwd: &Path) -> Result<i32, String> {
    let sub = a.p(1, "o subcomando de spec")?;
    if !["status", "verificar", "aprovar", "afetados", "relatorio", "sistema"].contains(&sub) {
        return Err(format!("subcomando de spec desconhecido: {sub}"));
    }
    let vault = achar_o_vault(amb, a, a.pos.get(if sub == "afetados" { 3 } else { 2 }), cwd)
        .ok_or("spec: não achei o vault (rode na pasta do projeto ou passe o nome do projeto ou --vault)")?;
    liberar_vault(&vault, cwd, a.tem("--sem-politica"))?;
    let alvo = a.val("--spec").filter(|v| !v.is_empty());
    let spec = match alvo {
        Some(x) => Some(specs::achar(&vault, x).ok_or_else(|| format!("spec: spec não encontrada: {x}"))?),
        None => None,
    };
    match sub {
        "relatorio" => println!("{}", specs::relatorio(amb, &vault)),
        "sistema" => {
            let texto = specs::rascunho_sistema(amb, &vault);
            if !a.tem("--gravar") {
                println!("{texto}\n(rascunho: nada foi gravado; com o sim do usuário, --gravar --sim)");
            } else if !a.tem("--sim") {
                return Err("spec sistema: gravar SISTEMA.md exige o sim do usuário (--sim). Nada foi gravado.".into());
            } else {
                println!("gravado: {}", specs::gravar_sistema(amb, &vault, &texto)?.display());
            }
        }
        "afetados" => {
            let arquivo = std::path::absolute(a.p(2, "o arquivo")?).map_err(|e| e.to_string())?;
            let d = specs::afetados(&vault, &arquivo, &specs::mapa_ligacoes(&vault));
            if a.tem("--json") {
                println!("{}", json_bonito(&d.unwrap_or(Value::Null)));
            } else {
                let aviso = d.map(|d| specs::aviso_edicao(&d)).unwrap_or_default();
                println!("{}", if aviso.is_empty() { "nada ligado a este arquivo" } else { &aviso });
            }
        }
        "status" => {
            let sit = specs::situacao(amb, &vault, spec.as_deref());
            if a.tem("--json") {
                println!("{}", json_bonito(&json!({"vault": vault, "specs": sit})));
                return Ok(0);
            }
            for x in &sit {
                let r: Vec<String> = x["resumo"].as_object().into_iter().flatten().filter(|(_, v)| v.as_u64() > Some(0)).map(|(k, v)| format!("{v} {k}")).collect();
                println!("## {}  ({})", t(&x["titulo"]), if r.is_empty() { "sem critérios".into() } else { r.join(", ") });
                for cr in x["criterios"].as_array().into_iter().flatten().filter(|c| c["situacao"] != "provado" && c["situacao"] != "descartado") {
                    let mud: Vec<&str> = cr["mudaram"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                    let extra = if mud.is_empty() { String::new() } else { format!(" · mudou: {}", mud.join(", ")) };
                    let apr = if t(&cr["aprovacao"]).is_empty() || cr["situacao"] == "manual" { String::new() } else { format!(" · {}", t(&cr["aprovacao"])) };
                    let motivo = if t(&cr["motivo"]).is_empty() { String::new() } else { format!(" ({})", t(&cr["motivo"])) };
                    let criterio: String = t(&cr["criterio"]).chars().take(90).collect();
                    println!("- {} [{}{motivo}] {criterio}{extra}{apr}", t(&cr["ca"]), t(&cr["situacao"]));
                }
            }
        }
        "aprovar" => {
            let spec = spec.ok_or("spec aprovar: diga qual spec (--spec NNN)")?;
            let ca = a.val("--ca").filter(|v| !v.is_empty());
            let pend: Vec<_> = specs::ler_spec(&spec).map_err(|e| e.to_string())?.criterios.into_iter()
                .filter(|c| c.tipo == "comando" && ca.is_none_or(|x| x == c.ca) && c.status != "descartado")
                .filter(|c| !specs::precisa_aprovacao(amb, &vault, &c.comando).is_empty()).collect();
            if pend.is_empty() {
                println!("nada a aprovar: os comandos desta spec já estão aprovados.");
            } else if !a.tem("--sim") {
                println!("Aprovar o TEXTO EXATO destes comandos (rodam na pasta do projeto, {}):", specs::pasta_projeto(&vault).display());
                for c in &pend {
                    println!("- {}: {}\n    ({})", c.ca, c.comando, specs::precisa_aprovacao(amb, &vault, &c.comando));
                }
                println!("Confira e rode de novo com --sim. Comando que altera estado e vault versionado pedem confirmação a cada execução.");
                return Ok(1);
            } else {
                let mut codigo = 0;
                for c in &pend {
                    match specs::aprovar(amb, &vault, &c.comando) {
                        Ok(_) => println!("aprovado {}: {}", c.ca, c.comando),
                        Err(e) => {
                            println!("não aprovado {}: {e}", c.ca);
                            codigo = 1;
                        }
                    }
                }
                return Ok(codigo);
            }
        }
        _ => {
            let tempo = a.num("--timeout", specs::TIMEOUT_PADRAO)?;
            let mut todos = Vec::new();
            for p in spec.map(|p| vec![p]).unwrap_or_else(|| specs::listar(&vault)) {
                let rel = p.strip_prefix(&vault).unwrap_or(&p).to_string_lossy().into_owned();
                let res = specs::verificar(amb, &vault, &p, a.val("--ca").filter(|v| !v.is_empty()), a.tem("--sim"), !a.tem("--sem-gravar"), tempo,
                    &mut |ca, l| eprintln!("{ca}| {l}"))?;
                todos.extend(res.into_iter().map(|mut r| {
                    r["spec"] = json!(rel);
                    r
                }));
            }
            let falhou = |r: &str| ["falhou", "tempo-esgotado", "erro"].contains(&r);
            if a.tem("--json") {
                println!("{}", json_bonito(&json!({"vault": vault, "resultados": todos})));
            } else {
                for r in &todos {
                    let res = t(&r["resultado"]);
                    let mut linha = format!("{} {} {} {res}", simbolo(res), t(&r["spec"]), t(&r["ca"]));
                    if res == "passou" || falhou(res) {
                        linha += &format!(" ({} s)", if r["duracao"].is_null() { json!(0) } else { r["duracao"].clone() });
                    }
                    if res == "aguarda-aprovacao" {
                        linha += &format!(": `{}` ({})", t(&r["comando"]), t(&r["motivo"]));
                    } else if !t(&r["motivo"]).is_empty() {
                        linha += &format!(": {}", t(&r["motivo"]));
                    }
                    println!("{linha}");
                    if falhou(res) {
                        println!("    {}\n    log: {}", t(&r["trecho"]).replace('\n', "\n    "), t(&r["log"]));
                    }
                }
            }
            let ruim = todos.iter().any(|r| falhou(t(&r["resultado"])) || r["resultado"] == "aguarda-aprovacao");
            return Ok(ruim as i32);
        }
    }
    Ok(0)
}
