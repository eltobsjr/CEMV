//! Painel de um projeto numa chamada só. Porte de `scripts/painel.py`. Só lê.

use crate::indice::Ambiente;
use crate::nota;
use crate::quadro::{self, s, Cartao, COLUNAS};
use crate::specs;
use crate::texto::linhas;
use regex::Regex;
use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// `rel` dentro do vault, ou `None` se escapar dele (inclusive por link simbólico).
pub fn dentro_do_vault(vault: &Path, rel: &str) -> Option<PathBuf> {
    let base = std::fs::canonicalize(vault).ok()?;
    let p = std::fs::canonicalize(base.join(rel)).ok()?;
    p.starts_with(&base).then_some(p)
}

pub fn estado_rascunho(fm: &nota::Frontmatter) -> bool {
    let g = |k: &str| fm.get(k).map(|v| v.plano().trim().to_lowercase()).unwrap_or_default();
    g("origem").starts_with("rascunho") || g("status") == "rascunho"
}

fn git(cwd: &Path, args: &[&str]) -> String {
    Command::new("git").arg("-C").arg(cwd).args(args).output().ok().filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn arquivo_estado(vault: &Path) -> Option<PathBuf> {
    let papeis = crate::indice::papeis(vault);
    let rel = papeis.get("estado").map_or("ESTADO.md", String::as_str);
    dentro_do_vault(vault, rel).filter(|p| p.is_file())
}

pub fn estado(vault: &Path) -> Value {
    let Some(p) = arquivo_estado(vault) else { return json!({}) };
    let Ok(texto) = nota::ler_arquivo(&p) else { return json!({}) };
    let (fm, corpo) = nota::ler(&texto);
    let secao = |t: &str| -> String {
        let re = Regex::new(&format!(r"(?m)^## {t}[ \t]*\r?\n(?:[ \t]*\r?\n)*([^#\r\n][^\r\n]*)")).unwrap();
        re.captures(corpo).map(|c| c[1].trim().chars().take(200).collect()).unwrap_or_default()
    };
    let atualizado: String = fm.get("atualizado").map(|v| v.plano()).unwrap_or_default().chars().take(10).collect();
    json!({"atualizado": atualizado, "rascunho": estado_rascunho(&fm), "linhas": linhas(&texto).len(),
           "agora": secao("Agora"), "proximo_passo": secao("Próximo passo")})
}

pub fn dados(a: &Ambiente, c: &Connection, projeto: &str, cwd: Option<&Path>) -> Result<Value, String> {
    let vault = quadro::vault_de(c, projeto).ok_or_else(|| format!("painel: projeto desconhecido: {projeto}"))?;
    let pasta = cwd.map(Path::to_path_buf).unwrap_or_else(|| vault.parent().unwrap_or(&vault).into());
    let dt: Option<(String, Option<String>)> = c.query_row("select title, data from notes where project=? and kind='devtrack' order by data desc, rel desc limit 1",
        [projeto], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(|e| e.to_string())?;
    let cards = quadro::montar(a, c, Some(projeto), Some(projeto), true)?;
    let vis: Vec<Cartao> = cards.iter().filter(|k| s(k, "oculto").is_empty()).cloned().collect();
    let aberto = |k: &Cartao| !["feito", "descartado"].contains(&s(k, "status"));
    let colunas: Map<String, Value> = COLUNAS.iter().map(|(k, _)| (k.to_string(), json!(vis.iter().filter(|c| s(c, "status") == *k).count()))).collect();
    let prazos: Map<String, Value> = ["atrasado", "hoje", "chegando"].iter()
        .map(|f| (f.to_string(), json!(vis.iter().filter(|k| s(k, "flag") == *f && aberto(k)).count()))).collect();
    let sit = specs::situacao(a, &vault, None);
    let mut resumo: Map<String, Value> = specs::SITUACOES.iter()
        .map(|n| (n.to_string(), json!(sit.iter().map(|x| x["resumo"][*n].as_u64().unwrap_or(0)).sum::<u64>()))).collect();
    let mut rec = Vec::new();
    for x in &sit {
        for cr in x["criterios"].as_array().into_iter().flatten().filter(|c| c["situacao"] == "reconferir") {
            let n = x["numero"].as_u64().map(|n| format!("{n:03} ")).unwrap_or_default();
            rec.push(format!("{n}{}", cr["ca"].as_str().unwrap_or("")));
        }
    }
    rec.truncate(6);
    resumo.insert("reconferir_lista".into(), json!(rec));
    let titulos = |col: &str| vis.iter().filter(|k| s(k, "status") == col).take(3).map(|k| s(k, "titulo").chars().take(80).collect::<String>()).collect::<Vec<_>>();
    let prontos: Vec<Value> = quadro::prontos(&vis).iter().take(3).map(|k| json!({"id": s(k, "id"), "titulo": s(k, "titulo").chars().take(80).collect::<String>()})).collect();
    let status = git(&pasta, &["status", "--porcelain"]);
    Ok(json!({
        "projeto": projeto, "vault": vault, "estado": estado(&vault),
        "devtrack": dt.map(|(t, d)| json!({"titulo": t, "data": d.unwrap_or_default().chars().take(10).collect::<String>()})).unwrap_or_else(|| json!({})),
        "git": {"branch": git(&pasta, &["branch", "--show-current"]), "alterados": status.lines().filter(|l| !l.trim().is_empty()).count(),
                "commits": git(&pasta, &["log", "--oneline", "-5"]).lines().collect::<Vec<_>>()},
        "quadro": {"colunas": colunas, "ocultos": cards.len() - vis.len(), "prazos": prazos,
                   "fazendo": titulos("fazendo"), "bloqueado": titulos("bloqueado"), "prontos": prontos},
        "specs": resumo,
    }))
}

pub fn texto(d: &Value) -> String {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    let lista = |v: &Value| v.as_array().map(|a| a.iter().map(t).collect::<Vec<_>>()).unwrap_or_default();
    let (e, g, q, sp) = (&d["estado"], &d["git"], &d["quadro"], &d["specs"]);
    let mut out = vec![format!("## Painel — {}", t(&d["projeto"]))];
    if e.as_object().is_some_and(|o| !o.is_empty()) {
        let data = Some(t(&e["atualizado"])).filter(|x| !x.is_empty()).unwrap_or_else(|| "s/ data".into());
        let mut l = format!("ESTADO.md: {data}");
        if e["rascunho"] == true {
            l += " (RASCUNHO de migração: confirme antes de confiar)";
        }
        if n(&e["linhas"]) > 40 {
            l += &format!(", {} linhas (limite 40)", n(&e["linhas"]));
        }
        out.push(l);
        if !t(&e["agora"]).is_empty() {
            out.push(format!("Agora: {}", t(&e["agora"])));
        }
        if !t(&e["proximo_passo"]).is_empty() {
            out.push(format!("Próximo passo: {}", t(&e["proximo_passo"])));
        }
    } else {
        out.push("ESTADO.md: não existe (o /cemv-devtrack o cria)".into());
    }
    if d["devtrack"].as_object().is_some_and(|o| !o.is_empty()) {
        out.push(format!("Último devtrack: {} — {}", t(&d["devtrack"]["data"]), t(&d["devtrack"]["titulo"])));
    }
    let commits = lista(&g["commits"]);
    if !t(&g["branch"]).is_empty() || !commits.is_empty() {
        let branch = Some(t(&g["branch"])).filter(|x| !x.is_empty()).unwrap_or_else(|| "?".into());
        let ultimo: String = commits.first().map_or("—".into(), |c| c.chars().take(80).collect());
        out.push(format!("Git: {branch}, {} arquivo(s) alterado(s); último commit: {ultimo}", n(&g["alterados"])));
    }
    let cols: Vec<String> = COLUNAS.iter().filter(|(k, _)| !["feito", "descartado"].contains(k) && n(&q["colunas"][*k]) > 0)
        .map(|(k, r)| format!("{r} {}", n(&q["colunas"][*k]))).collect();
    let ocultos = if n(&q["ocultos"]) > 0 { format!(" (+{} ocultos)", n(&q["ocultos"])) } else { String::new() };
    out.push(format!("Quadro: {}{ocultos}", if cols.is_empty() { "nada aberto".into() } else { cols.join(", ") }));
    let pz: Vec<String> = ["atrasado", "hoje", "chegando"].iter().filter(|k| n(&q["prazos"][**k]) > 0).map(|k| format!("{} {k}", n(&q["prazos"][*k]))).collect();
    if !pz.is_empty() {
        out.push(format!("Prazos: {}", pz.join(", ")));
    }
    for (rot, k) in [("Fazendo", "fazendo"), ("Bloqueado", "bloqueado")] {
        let v = lista(&q[k]);
        if !v.is_empty() {
            out.push(format!("{rot}: {}", v.join("; ")));
        }
    }
    let prontos: Vec<String> = q["prontos"].as_array().into_iter().flatten().map(|p| format!("{} ({})", t(&p["titulo"]), t(&p["id"]))).collect();
    if !prontos.is_empty() {
        out.push(format!("Pode começar: {}", prontos.join("; ")));
    }
    let partes: Vec<String> = ["reconferir", "pendente", "em-progresso", "sem-prova", "provado"].iter().filter(|k| n(&sp[**k]) > 0).map(|k| format!("{} {k}", n(&sp[*k]))).collect();
    if !partes.is_empty() {
        let rec = lista(&sp["reconferir_lista"]);
        let cauda = if rec.is_empty() { String::new() } else { format!(" — reconferir: {}", rec.join(", ")) };
        out.push(format!("Specs: {}{cauda}", partes.join(", ")));
    }
    out.truncate(25);
    out.join("\n")
}

/// Uma ação só, na ordem: critério a reconferir > o que já está em Fazendo > próximo passo do ESTADO > primeiro cartão pronto.
pub fn proxima_acao(d: &Value) -> Value {
    let texto_de = |v: &Value| v.as_str().unwrap_or("").to_string();
    if let Some(r) = d["specs"]["reconferir_lista"].as_array().and_then(|l| l.first()) {
        return json!({"texto": format!("Reconferir {}: um arquivo ligado ao critério mudou depois da prova.", texto_de(r)), "pagina": "Specs"});
    }
    if let Some(f) = d["quadro"]["fazendo"].as_array().and_then(|l| l.first()) {
        return json!({"texto": format!("Continuar: {}", texto_de(f)), "pagina": "Quadro"});
    }
    if let Some(p) = d["estado"]["proximo_passo"].as_str().filter(|p| !p.is_empty()) {
        return json!({"texto": p, "pagina": "Notas"});
    }
    if let Some(p) = d["quadro"]["prontos"].as_array().and_then(|l| l.first()) {
        return json!({"texto": texto_de(&p["titulo"]), "pagina": "Quadro"});
    }
    json!({"texto": "Nada registrado como próximo: rode /cemv-context no Claude Code ou crie um cartão.", "pagina": "Quadro"})
}

/// {projeto, onde: [linhas], agora: {texto, pagina}} para a tela Início.
pub fn inicio(a: &Ambiente, c: &Connection, projeto: &str) -> Result<Value, String> {
    let d = dados(a, c, projeto, None)?;
    let onde: Vec<String> = texto(&d).lines().skip(1).filter(|l| !l.trim().is_empty()).map(String::from).collect();
    Ok(json!({"projeto": projeto, "onde": onde, "agora": proxima_acao(&d)}))
}
