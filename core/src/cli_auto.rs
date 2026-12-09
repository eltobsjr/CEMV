//! `cemv auto`: rascunhos a partir do git, avisos, revisão semanal e migração com cópia. Só propõe.
//! Porte de `scripts/automacao.py`.

use crate::args::Args;
use crate::cli::{json_bonito, liberar};
use crate::indice::{self, Ambiente};
use crate::{busca, conciliar, painel, quadro, repos, specs};
use chrono::{DateTime, Local, NaiveDate};
use indexmap::IndexSet;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

type R<T> = Result<T, String>;

const DIAS_ESTADO: i64 = 14;
const DIAS_SPEC: i64 = 30;
const NAO_GRAVADO: &str = "\n(rascunho: nada foi gravado; mostre ao usuário e grave só com o sim)";

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

fn t(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn git(cwd: &Path, args: &[&str]) -> String {
    Command::new("git").arg("-C").arg(cwd).args(args).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn vault_de(c: &Connection, projeto: &str) -> R<PathBuf> {
    quadro::vault_de(c, projeto).ok_or_else(|| format!("auto: projeto desconhecido: {projeto}"))
}

fn resumo_spec(x: &Value) -> String {
    x["resumo"].as_object().into_iter().flatten().filter(|(_, v)| v.as_u64() > Some(0)).map(|(k, v)| format!("{v} {k}")).collect::<Vec<_>>().join(", ")
}

fn rascunho_devtrack(a: &Ambiente, c: &Connection, projeto: &str, hoje: NaiveDate) -> R<String> {
    let vault = vault_de(c, projeto)?;
    let proj = specs::pasta_projeto(&vault);
    let ult: Option<String> = c.query_row("select max(data) from notes where project=? and kind='devtrack'", [projeto], |r| r.get(0)).optional().map_err(e)?.flatten();
    let desde: String = ult.unwrap_or_default().chars().take(10).collect();
    let corte = if desde.is_empty() { "-15".to_string() } else { format!("--since={desde} 23:59") };
    let log: Vec<String> = git(&proj, &["log", "--format=%h %s", &corte]).lines().take(30).map(String::from).collect();
    let stat = if log.len() > 1 {
        git(&proj, &["diff", "--stat", "--stat-width=100", &format!("HEAD~{}", log.len()), "HEAD"])
    } else {
        git(&proj, &["show", "--stat", "--format=", "HEAD"])
    };
    let arqs: Vec<&str> = stat.lines().collect();
    let mut out: Vec<String> = vec!["---".into(), "tipo: devtrack".into(), format!("data: {hoje}"),
        "resumo: \"[NEEDS CLARIFICATION: uma frase do que mudou e do que ficou aberto]\"".into(), "origem: rascunho do git (xmem.py auto rascunho-devtrack)".into(),
        "---".into(), String::new(), format!("# {hoje} — [NEEDS CLARIFICATION: título]"), String::new(),
        format!("## Commits desde o último devtrack ({})", if desde.is_empty() { "nenhum" } else { &desde }), String::new()];
    if log.is_empty() {
        out.push("- (nenhum commit)".into());
    }
    out.extend(log.iter().map(|l| format!("- `{l}`")));
    out.extend(["", "## Arquivos tocados", "", "```"].map(String::from));
    out.extend(arqs[arqs.len().saturating_sub(12)..].iter().map(|x| x.to_string()));
    out.extend(["```", "", "## Specs", ""].map(String::from));
    let sit = specs::situacao(a, &vault, None);
    if sit.is_empty() {
        out.push("- (nenhuma spec com critérios)".into());
    }
    out.extend(sit.iter().map(|x| format!("- {}: {}", t(&x["titulo"]), resumo_spec(x))));
    out.extend(["", "## Status", "", "[NEEDS CLARIFICATION: o que ficou aberto; confirme com o usuário antes de gravar]", ""].map(String::from));
    Ok(out.join("\n"))
}

fn rascunho_estado(a: &Ambiente, c: &Connection, projeto: &str, hoje: NaiveDate) -> R<String> {
    let d = painel::dados(a, c, projeto, None)?;
    let (est, q) = (&d["estado"], &d["quadro"]);
    let ou = |v: &Value, p: &str| Some(t(v)).filter(|x| !x.is_empty()).unwrap_or(p).to_string();
    let agora = ou(&est["agora"], "[NEEDS CLARIFICATION: em que ponto o trabalho está]");
    let prox = ou(&est["proximo_passo"], &ou(&q["prontos"][0]["titulo"], "[NEEDS CLARIFICATION: próximo passo]"));
    let bloq: Vec<&str> = q["bloqueado"].as_array().into_iter().flatten().map(t).collect();
    let bloq = if bloq.is_empty() { "nenhum registrado".into() } else { bloq.join("; ") };
    let interroga = |v: &Value| v.as_str().unwrap_or("?").to_string();
    Ok(format!("---\ntipo: estado\natualizado: {hoje}\nstatus: rascunho\n---\n\n# Estado — {projeto}\n\n## Agora\n{agora}\n\n## Próximo passo\n{prox}\n\n## Bloqueios e dependências\n- {bloq}\n\n(Último devtrack: {} — {}. Rascunho: confira antes de gravar.)\n",
        interroga(&d["devtrack"]["data"]), interroga(&d["devtrack"]["titulo"])))
}

/// Fato velho (ESTADO desatualizado com commits depois, revisão vencida) e spec parada.
fn avisos(a: &Ambiente, c: &Connection, projeto: &str, hoje: NaiveDate) -> R<Vec<String>> {
    let vault = vault_de(c, projeto)?;
    let proj = specs::pasta_projeto(&vault);
    let mut out: IndexSet<String> = IndexSet::new();
    let atualizado: String = t(&painel::estado(&vault)["atualizado"]).chars().take(10).collect();
    if let Some(idade) = crate::semana::parse_data(&atualizado).map(|d| (hoje - d).num_days()).filter(|i| *i > DIAS_ESTADO) {
        let n = git(&proj, &["log", "--format=%h", &format!("--since={atualizado} 23:59")]).lines().count();
        if n > 0 {
            out.insert(format!("ESTADO.md tem {idade} dias e o projeto teve {n} commit(s) depois: fato velho, rode /cemv-devtrack."));
        }
    }
    let mut st = c.prepare("select n.rel, m.v from notes n join meta m on m.k='fm:' || n.id where n.project=? and n.inactive=0").map_err(e)?;
    let metas: Vec<(String, String)> = st.query_map([projeto], |r| Ok((r.get(0)?, r.get(1)?))).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    for chave in ["revisar-em", "valido-ate"] {
        for (rel, v) in &metas {
            let fm: Value = serde_json::from_str(v).unwrap_or(Value::Null);
            let v: String = t(&fm[chave]).chars().take(10).collect();
            if crate::semana::parse_data(&v).is_some_and(|d| d < hoje) {
                out.insert(format!("{rel}: {chave} vencido em {v}."));
            }
        }
    }
    let provas = specs::provas(a, &vault);
    for x in specs::situacao(a, &vault, None) {
        let crit = x["criterios"].as_array().cloned().unwrap_or_default();
        let abertos = crit.iter().filter(|c| c["situacao"] == "pendente" || c["situacao"] == "em-progresso").count();
        if abertos == 0 {
            continue;
        }
        let rel = t(&x["rel"]);
        let mudou = std::fs::metadata(vault.join(rel)).and_then(|m| m.modified()).map(|m| DateTime::<Local>::from(m).date_naive().to_string()).unwrap_or_default();
        let ref_ = crit.iter().map(|cr| t(&provas[rel][t(&cr["ca"])]["ultima"]["data"]).chars().take(10).collect::<String>())
            .filter(|d| !d.is_empty()).chain([mudou]).max().unwrap_or_default();
        if let Some(dias) = crate::semana::parse_data(&ref_).map(|d| (hoje - d).num_days()).filter(|d| *d > DIAS_SPEC) {
            let num = x["numero"].as_u64().map_or_else(|| rel.to_string(), |n| format!("{n:03}"));
            out.insert(format!("Spec {num} parada há {dias} dias com {abertos} critério(s) aberto(s): retome ou descarte os critérios."));
        }
    }
    Ok(out.into_iter().collect())
}

/// Pendências que o git confirma (nível A). Sem git ou sem repositório, fica vazio.
fn feito_proposto(a: &Ambiente, c: &Connection, projeto: &str) -> Vec<Value> {
    let Ok(vault) = vault_de(c, projeto) else { return Vec::new() };
    let todos = repos::ler(&vault);
    let ativos: Vec<&repos::Repo> = todos.iter().filter(|r| r.valido && r.papel == "ativo").collect();
    if ativos.is_empty() {
        return Vec::new();
    }
    conciliar::propor(a, c, projeto, &ativos, None).unwrap_or_default().iter().filter(|p| p["nivel"] == "A").take(10)
        .map(|p| json!({"id": p["id"], "titulo": t(&p["titulo"]).chars().take(100).collect::<String>(), "nivel": p["nivel"]})).collect()
}

/// (origem, destino) do que existe na pasta antiga e ainda não existe na nova. `bin` é do instalador, não é dado.
fn plano_dados(antiga: &Path, nova: &Path) -> Vec<(PathBuf, PathBuf)> {
    fn desce(d: &Path, antiga: &Path, nova: &Path, out: &mut Vec<(PathBuf, PathBuf)>) {
        for x in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let Ok(tipo) = x.file_type() else { continue };
            if tipo.is_dir() {
                if x.file_name() != "bin" {
                    desce(&x.path(), antiga, nova, out);
                }
                continue;
            }
            let o = x.path();
            let Ok(rel) = o.strip_prefix(antiga) else { continue };
            let destino = nova.join(rel);
            if !tipo.is_symlink() && destino.symlink_metadata().is_err() {
                out.push((o, destino));
            }
        }
    }
    let mut out = Vec::new();
    desce(antiga, antiga, nova, &mut out);
    out.sort();
    out
}

fn migrar_dados(a: &Ambiente, sim: bool) -> R<()> {
    let (antiga, nova) = (a.home.join(".local/share/secondbrain"), a.home.join(".local/share/cemv"));
    let plano = plano_dados(&antiga, &nova);
    if plano.is_empty() {
        println!("nada a copiar de {} para {}", antiga.display(), nova.display());
        return Ok(());
    }
    if sim {
        for (o, d) in &plano {
            if let Some(p) = d.parent() {
                crate::disco::criar_pasta(p).map_err(e)?;
            }
            std::fs::copy(o, d).map_err(e)?;
        }
    }
    let verbo = if sim { "copiado" } else { "plano (nada foi copiado; confirme com --sim)" };
    println!("{verbo}: {} arquivo(s) de {} para {}. A pasta antiga fica intacta.", plano.len(), antiga.display(), nova.display());
    for (o, _) in plano.iter().take(30) {
        println!("- {}", o.strip_prefix(&antiga).unwrap_or(o).display());
    }
    if plano.len() > 30 {
        println!("- … mais {}", plano.len() - 30);
    }
    Ok(())
}

/// `cp -r` que segue links, como o `shutil.copytree`; o destino não pode existir.
fn copiar_pasta(de: &Path, para: &Path) -> std::io::Result<()> {
    std::fs::create_dir(para)?;
    for x in std::fs::read_dir(de)? {
        let x = x?;
        let destino = para.join(x.file_name());
        if x.path().is_dir() {
            copiar_pasta(&x.path(), &destino)?;
        } else {
            std::fs::copy(x.path(), destino)?;
        }
    }
    Ok(())
}

/// Vault sem manifesto: copia o vault inteiro para fora dele e só então grava o manifesto inferido.
fn migrar(a: &Ambiente, vault: &Path, sim: bool) -> R<()> {
    let vault: PathBuf = std::path::absolute(vault).map_err(e)?.components().collect();
    if vault.join("_secondbrain.md").is_file() {
        return Err("auto migrar: o vault já tem _secondbrain.md; nada a migrar.".into());
    }
    let nome = vault.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let pasta = a.dado("backups/migracao");
    let destino = pasta.join(format!("{nome}-{}", Local::now().format("%Y%m%d-%H%M%S")));
    if !sim {
        println!("Plano: 1) copia completa de {} para {}; 2) inferir o manifesto (infer_manifest.py) e gravar só o _secondbrain.md. Nada é movido, renomeado ou apagado. Confirme com --sim.", vault.display(), destino.display());
        return Ok(());
    }
    if destino.starts_with(&vault) {
        return Err("auto migrar: a pasta de cópias fica dentro do vault".into());
    }
    crate::disco::criar_pasta(&pasta).map_err(e)?;
    copiar_pasta(&vault, &destino).map_err(e)?;
    let manifesto = crate::preparar::gravar_manifesto(&vault).map_err(|x| format!("auto migrar: a inferência falhou (a cópia ficou em {}): {x}", destino.display()))?;
    println!("cópia: {}\nmanifesto gravado: {}", destino.display(), manifesto.display());
    Ok(())
}

pub fn rodar(amb: &Ambiente, a: &Args, cwd: &Path) -> R<()> {
    let sub = a.p(1, "o subcomando de auto")?;
    if sub == "migrar-dados" {
        return migrar_dados(amb, a.tem("--sim"));
    }
    if sub == "migrar" {
        return migrar(amb, &cwd.join(a.p(2, "a pasta do vault")?), a.tem("--sim"));
    }
    if !["rascunho-devtrack", "rascunho-estado", "avisos", "semanal"].contains(&sub) {
        return Err(format!("subcomando de auto desconhecido: {sub}"));
    }
    let (c, _) = indice::indexar(amb, false).map_err(e)?;
    let projeto = match a.pos.get(2) {
        Some(p) => p.clone(),
        None => busca::detectar_projeto(&c, cwd).map_err(e)?.ok_or("auto: não sei qual é o projeto (rode na pasta dele ou passe o nome)")?,
    };
    vault_de(&c, &projeto)?;
    liberar(&c, &projeto, cwd, a.tem("--sem-politica"))?;
    let hoje = Local::now().date_naive();
    match sub {
        "rascunho-devtrack" => println!("{}{NAO_GRAVADO}", rascunho_devtrack(amb, &c, &projeto, hoje)?),
        "rascunho-estado" => println!("{}{NAO_GRAVADO}", rascunho_estado(amb, &c, &projeto, hoje)?),
        _ => {
            let semanal = sub == "semanal";
            let mut d = json!({"projeto": projeto, "avisos": avisos(amb, &c, &projeto, hoje)?});
            if semanal {
                d["feito_proposto"] = Value::Array(feito_proposto(amb, &c, &projeto));
                d["specs"] = painel::dados(amb, &c, &projeto, None)?["specs"].clone();
            }
            if a.tem("--json") {
                println!("{}", json_bonito(&d));
                return Ok(());
            }
            println!("## {} — {projeto}", if semanal { "Revisão semanal" } else { "Avisos" });
            let linhas: Vec<String> = d["avisos"].as_array().into_iter().flatten().map(|x| format!("- {}", t(x))).collect();
            println!("{}", if linhas.is_empty() { "- nenhum aviso".into() } else { linhas.join("\n") });
            if semanal {
                let fp = d["feito_proposto"].as_array().cloned().unwrap_or_default();
                println!("\nO git confirma {} pendência(s) (proposta; feche com `xmem.py reconcile {projeto} --aplicar A --sim`):", fp.len());
                let linhas: Vec<String> = fp.iter().map(|x| format!("- {} {}", t(&x["id"]), t(&x["titulo"]))).collect();
                println!("{}", if linhas.is_empty() { "- nenhuma".into() } else { linhas.join("\n") });
            }
        }
    }
    Ok(())
}
