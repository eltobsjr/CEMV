//! `cemv reconcile`: confronta pendências com o git e propõe; só o nível A pode ser aplicado, com `--sim`.
//! Porte de `reconcile.cmd` em `scripts/reconcile.py`.

use crate::args::Args;
use crate::cli::{json_bonito, liberar};
use crate::indice::Ambiente;
use crate::{conciliar, quadro, repos};
use indexmap::IndexMap;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

pub fn rodar(amb: &Ambiente, c: &Connection, a: &Args, cwd: &Path) -> Result<(), String> {
    let proj = a.p(1, "o projeto")?;
    let vault = quadro::vault_de(c, proj).ok_or_else(|| format!("reconcile: projeto desconhecido: {proj}"))?;
    liberar(c, proj, cwd, a.tem("--sem-politica"))?;
    let todos = repos::ler(&vault);
    let validos: Vec<&repos::Repo> = todos.iter().filter(|r| r.valido).collect();
    let usar: Vec<&repos::Repo> = validos.iter().copied().filter(|r| r.papel == "ativo" || a.tem("--incluir-referencias")).collect();
    let avisos: Vec<String> = todos.iter().filter(|r| !r.valido).map(|r| match &r.aviso {
        Some(x) => format!("repositório inválido ({x})"),
        None => format!("repositório inválido (o git não o reconhece): {}", r.caminho.display()),
    }).collect();
    let avisar = || avisos.iter().for_each(|x| println!("  ! {x}"));
    if usar.is_empty() {
        let msg = "nenhum repositório ativo e válido encontrado; declare `repos:` no manifesto do vault (ver references/vault-resolve.md).";
        if a.tem("--json") {
            println!("{}", json_bonito(&json!({"projeto": proj, "erro": msg, "avisos": avisos})));
        } else {
            println!("{proj}: {msg}");
            avisar();
        }
        return Ok(());
    }
    let props = conciliar::propor(amb, c, proj, &usar, a.val("--desde"))?;
    let inex = conciliar::hashes_inexistentes(c, proj, &validos)?;
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let cortar = |v: &Value, n: usize| t(v).chars().take(n).collect::<String>();
    let nivel = |n: &str| props.iter().filter(|p| p["nivel"] == n).collect::<Vec<_>>();
    let (na, nb, nc) = (nivel("A"), nivel("B"), nivel("C"));
    if let Some(x) = a.val("--aplicar").filter(|x| !x.is_empty()) {
        if x != "A" {
            return Err("reconcile: só o nível A pode ser aplicado (B e C são propostas para você decidir).".into());
        }
        if na.is_empty() {
            println!("nada no nível A para aplicar");
            return Ok(());
        }
        if !a.tem("--sim") && !a.tem("--dry-run") {
            return Err(format!("reconcile: {} cartões iriam para Feito em {proj}. Confirme com --sim (ou veja antes com --dry-run). Nada foi gravado.", na.len()));
        }
        let cards = quadro::montar(amb, c, Some(proj), None, true)?;
        let mut ch = Vec::new();
        for p in &na {
            // a data do commit vira `feito-em`: é ela que põe o cartão na semana certa
            let data = p["evidencias"].as_array().into_iter().flatten().map(|e| t(&e["data"])).find(|d| !d.is_empty()).unwrap_or_default();
            let k = quadro::achar_cartao(&cards, &t(&p["id"]))?;
            ch.push(quadro::Mudanca { etiquetas: Some(vec!["ja-feito".into(), "reconciliado".into()]), ..quadro::mudanca(k, "feito", IndexMap::from([("feito-em".to_string(), data)])) });
        }
        let op = quadro::Opcoes { confirmo: a.tem("--confirmo"), simular: a.tem("--dry-run"), ..Default::default() };
        let g = quadro::aplicar(amb, c, proj, &ch, &op)?;
        println!("{}{} cartão(ões) -> Feito em {}", if op.simular { "[simulação] " } else { "" }, ch.len(), g.path.display());
        g.efeitos.iter().take(15).for_each(|e| println!("  {e}"));
        if g.efeitos.len() > 15 {
            println!("  … e mais {}", g.efeitos.len() - 15);
        }
        return Ok(());
    }
    if a.tem("--json") {
        println!("{}", json_bonito(&json!({"projeto": proj, "repos": usar.iter().map(|r| json!({"caminho": r.caminho, "papel": r.papel})).collect::<Vec<_>>(),
            "avisos": avisos, "propostas": props, "hashes_inexistentes": inex.iter().map(|(h, n)| json!({"hash": h, "nota": n})).collect::<Vec<_>>()})));
        return Ok(());
    }
    println!("# Conciliação de {proj}\n");
    let nomes: Vec<String> = usar.iter().map(|r| format!("{} ({})", r.caminho.file_name().unwrap_or_default().to_string_lossy(), r.papel)).collect();
    println!("Repositórios usados: {}", nomes.join(", "));
    avisar();
    println!("\nPropostas: A {} (podem fechar com `--aplicar A --sim`), B {}, C {}. Nada foi gravado.", na.len(), nb.len(), nc.len());
    for (n, rot, lista) in [("A", "Evidência forte", &na), ("B", "Parece tratar do assunto (você decide)", &nb), ("C", "Arquivo citado foi alterado (você decide)", &nc)] {
        if lista.is_empty() {
            continue;
        }
        println!("\n## {n}: {rot}");
        for p in lista.iter().take(if a.tem("--todas") { 60 } else { 12 }) {
            let e = &p["evidencias"][0];
            let det = Some(t(&e["assunto"])).filter(|x| !x.is_empty()).unwrap_or_else(|| t(&e["tipo"]));
            let marca = if p["convergem"] == true && n != "A" { " ★ dois sinais no mesmo commit" } else { "" };
            let linha = format!("- {} {} {}{marca}\n    ← {}: {} {} {det}", t(&p["id"]), t(&p["data"]), cortar(&p["titulo"], 70), t(&e["tipo"]), t(&e["hash"]), t(&e["data"]));
            println!("{}", linha.trim_end());
        }
    }
    if !inex.is_empty() {
        println!("\n## Hashes citados nas notas que não existem em nenhum repositório do disco: {}", inex.len());
        println!("(hash de repositório que saiu do disco, como um clone apagado ou um repo antigo, aparece aqui sem que a nota esteja errada)");
        inex.iter().take(10).for_each(|(h, rel)| println!("- {h}  em {rel}"));
        if inex.len() > 10 {
            println!("- … e mais {}", inex.len() - 10);
        }
    }
    println!("\nCartões em `board show --ocultos` (sem-sinal, repetidos) entram na conciliação; os que o git não confirma ficam para você decidir.");
    Ok(())
}
