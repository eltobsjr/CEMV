//! Comparação local, sem gravar índice nem modificar as fontes.
use crate::{args::Args, nota, sessao, solucoes, texto, vault};
use serde_json::json;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub fn rodar(home: &Path, cwd: &Path, a: &Args) -> Result<(), String> {
    a.validar_opcoes(&["--min", "--limit", "--json"])?;
    if a.pos.len() != 1 {
        return Err("execute duplicatas na pasta do projeto".into());
    }
    let minimo = a.num("--min", 0.75_f64)?;
    let limite = a.num("--limit", 20usize)?;
    if !(0.0..=1.0).contains(&minimo) {
        return Err("--min deve estar entre 0 e 1".into());
    }
    let v = sessao::achar_vault(home, cwd).ok_or("projeto sem manifesto")?;
    let resultados = analisar(&v, minimo, limite)?;
    if a.tem("--json") {
        println!("{}", json!(resultados))
    } else if resultados.is_empty() {
        println!("Nenhuma duplicata provável.")
    } else {
        for x in &resultados {
            let t = |k: &str| x[k].as_str().unwrap_or_default();
            println!("{:.2}  {} ≈ {}\n  {}", x["similaridade"].as_f64().unwrap_or(0.0), t("origem"), t("candidata"), t("sugestao"));
        }
    }
    Ok(())
}

pub(crate) fn analisar(v: &Path, minimo: f64, limite: usize) -> Result<Vec<serde_json::Value>, String> {
    let mut fontes = solucoes::para_comparar(v)?;
    for p in vault::arquivos_md(v) {
        if p.is_symlink() || !p.is_file() {
            continue;
        }
        let raw = nota::ler_arquivo(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let (_, corpo) = nota::ler(&raw);
        fontes.push((
            format!("nota:{}", p.strip_prefix(v).unwrap().display()),
            corpo.trim().to_string(),
        ));
    }
    // Índice invertido transitório. Cada par é avaliado uma única vez.
    let mut indice: HashMap<String, Vec<usize>> = HashMap::new();
    let mut tamanhos = Vec::new();
    let mut pares = Vec::new();
    for (i, (_, corpo)) in fontes.iter().enumerate() {
        // `~prefixo` é recurso da busca; aqui contaria a mesma palavra duas vezes.
        let termos: HashSet<_> = texto::tokens(corpo).into_iter().filter(|t| !t.starts_with('~')).collect();
        let mut comuns = HashMap::new();
        for termo in &termos {
            let lista = indice.entry(termo.clone()).or_default();
            for &j in lista.iter() {
                *comuns.entry(j).or_insert(0usize) += 1;
            }
            lista.push(i);
        }
        for (j, n) in comuns {
            let igual = corpo == &fontes[j].1;
            let score = n as f64 / (termos.len() + tamanhos[j] - n) as f64;
            if score >= minimo && (igual || n >= 4) {
                pares.push((score, j, i, igual));
            }
        }
        tamanhos.push(termos.len());
    }
    pares.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
    let mut resultados = Vec::new();
    for (score, j, i, igual) in pares.into_iter().take(limite) {
        let (x, y) = (&fontes[j].0, &fontes[i].0);
        let sugestao="Conferir versões e restrições. Se equivalentes, manter uma referência principal e vincular a outra.";
        resultados.push(json!({"origem":x,"candidata":y,"similaridade":score,"texto_igual":igual,"sugestao":sugestao}));
    }
    Ok(resultados)
}
