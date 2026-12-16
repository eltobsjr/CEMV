//! `cemv eval`: mede a qualidade da busca contra casos seus (hit@3, hit@5, MRR), como o antigo `eval_xmem.py`.
//! Os casos ficam FORA do repositório (citam assuntos dos seus projetos): `~/.local/share/cemv/eval_local.json`, ou `--local ARQ`.
//! Formato: `[[consulta, trecho_esperado, projeto_atual|null, descrição, tipo?, extra?], ...]`. `tipo`: "acha" (padrão: a nota esperada
//! está no top 3), "atual" (esperada no top 3 e a superada, em `extra`, fora dele) ou "nenhuma" (nada responde: passa se o primeiro
//! resultado cobrir menos de `ABSTENCAO` dos termos). `--json` sai com as métricas; `--base ARQ` compara com uma saída anterior.
//! A latência é da busca (p95), sem a sincronização do índice. Não portado do Python: `--auto`.

use crate::args::Args;
use crate::busca::{self, Achado, Filtro};
use crate::indice::{self, Ambiente};
use serde_json::{json, Value};

const ABSTENCAO: f64 = busca::COBERTURA_SUFICIENTE;
const MIN_CASOS: usize = 50;

/// Intervalo de confiança de Wilson (95%) para k acertos em n casos.
fn wilson(k: usize, n: usize) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let (z, n, p) = (1.96_f64, n as f64, k as f64 / n as f64);
    let d = 1.0 + z * z / n;
    let centro = (p + z * z / (2.0 * n)) / d;
    let meia = z * ((p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt()) / d;
    ((centro - meia).max(0.0), (centro + meia).min(1.0))
}

fn casa(h: &Achado, trecho: &str) -> bool {
    let t = trecho.to_lowercase();
    !t.is_empty() && (h.row.rel.to_lowercase().contains(&t) || h.row.project.to_lowercase().contains(&t))
}

/// Percentil pelo método do posto mais próximo.
fn percentil(mut v: Vec<f64>, p: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(((p * v.len() as f64).ceil() as usize).saturating_sub(1)).copied().unwrap_or(0.0)
}

/// (passou, posição da esperada, tipo)
fn avaliar(caso: &[Value], res: &[Achado]) -> (bool, Option<usize>, String) {
    let txt = |i: usize| caso.get(i).and_then(Value::as_str).unwrap_or("");
    let tipo = if txt(4).is_empty() { "acha" } else { txt(4) }.to_string();
    if tipo == "nenhuma" {
        return (res.first().is_none_or(|h| !h.suficiente()), None, tipo);
    }
    let pos = res.iter().position(|h| casa(h, txt(1))).map(|i| i + 1);
    let mut ok = pos.is_some_and(|p| p <= 3);
    if tipo == "atual" && !txt(5).is_empty() {
        ok = ok && !res.iter().take(3).any(|h| casa(h, txt(5)));
    }
    (ok, pos, tipo)
}

pub fn rodar(amb: &Ambiente, a: &Args) -> Result<(), String> {
    let e = |x: &dyn std::fmt::Display| x.to_string();
    let arquivo = a.val("--local").map(std::path::PathBuf::from)
        .unwrap_or_else(|| amb.banco.parent().unwrap_or(&amb.home).join("eval_local.json"));
    let texto = std::fs::read_to_string(&arquivo).map_err(|x| format!("eval: sem casos em {} ({x}); veja o formato no cabeçalho de core/src/avaliar.rs", arquivo.display()))?;
    let casos: Vec<Vec<Value>> = serde_json::from_str(&texto).map_err(|x| format!("eval: {} não é um JSON de casos: {x}", arquivo.display()))?;
    let (c, _) = indice::indexar(amb, false).map_err(|x| e(&x))?;
    let (verboso, como_json) = (a.tem("--verbose"), a.tem("--json"));
    let base: Option<Value> = a.val("--base").map(|p| {
        let t = std::fs::read_to_string(p).map_err(|x| format!("eval: {p}: {x}"))?;
        serde_json::from_str(&t).map_err(|x| format!("eval: {p}: {x}"))
    }).transpose()?;
    let mut tempos = Vec::new();
    let mut posicoes = Vec::new();
    let mut sims = Vec::new();
    macro_rules! diga {
        ($($x:tt)*) => { if !como_json { println!($($x)*) } };
    }
    diga!("== LOCAL ({}; fora do git)", arquivo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let (mut h3, mut h5, mut ok_total, mut rr) = (0usize, 0usize, 0usize, 0.0f64);
    let mut por_tipo: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    for caso in &casos {
        let txt = |i: usize| caso.get(i).and_then(Value::as_str).unwrap_or("");
        let atual = caso.get(2).and_then(Value::as_str).filter(|s| !s.is_empty());
        let f = Filtro { menos_projeto: atual.map(String::from), sem_politica: true, ..Default::default() }; // mede a busca do dono
        let inicio = std::time::Instant::now();
        let res = busca::hibrida(&c, txt(0), 8, &f).map_err(|x| e(&x))?;
        tempos.push(inicio.elapsed().as_secs_f64() * 1000.0);
        let (ok, pos, tipo) = avaliar(caso, &res);
        // similaridade do esperado (ou do primeiro, sem esperado), para calibrar os limiares do modelo
        sims.push(json!([tipo, pos.map_or_else(|| res.first(), |p| res.get(p - 1)).and_then(|h| h.sim)]));
        ok_total += ok as usize;
        let t = por_tipo.entry(tipo.clone()).or_default();
        t.0 += 1;
        t.1 += ok as usize;
        if tipo != "nenhuma" {
            h3 += pos.is_some_and(|p| p <= 3) as usize;
            h5 += pos.is_some_and(|p| p <= 5) as usize;
            rr += pos.map_or(0.0, |p| 1.0 / p as f64);
            posicoes.push(pos);
        }
        let marca = if tipo != "acha" { (if ok { "ok" } else { "FALHOU" }).to_string() } else { pos.map_or("NÃO ACHOU".into(), |p| format!("#{p}")) };
        diga!("{marca:>10}  [{tipo}] {}", txt(3));
        if verboso || !ok {
            if tipo == "nenhuma" {
                if let Some(h) = res.first() {
                    diga!("            cobertura do 1º resultado {:.2} (limiar {ABSTENCAO})", h.cover);
                }
            }
            for (i, h) in res.iter().take(4).enumerate() {
                diga!("            {}. {}:{}", i + 1, h.row.project, h.row.rel.chars().take(70).collect::<String>());
            }
        }
    }
    let n = casos.len();
    let n_busca = posicoes.len();
    let taxa = |x: usize, de: usize| (de > 0).then(|| x as f64 / de as f64);
    let (ausentes, certas) = por_tipo.get("nenhuma").copied().unwrap_or_default();
    let resumo = json!({"casos": n, "passou": ok_total, "por_tipo": por_tipo.iter().map(|(k, v)| (k.clone(), json!([v.1, v.0]))).collect::<serde_json::Map<_, _>>(),
        "hit3": taxa(h3, n_busca), "hit5": taxa(h5, n_busca), "mrr": (n_busca > 0).then(|| rr / n_busca as f64),
        "abstencao": taxa(certas, ausentes), "latencia_p95_ms": percentil(tempos, 0.95), "posicoes": posicoes, "similaridades": sims,
        "modelo": crate::vetores::modelo().map(|m| m.config.id())});
    if como_json {
        println!("{resumo}");
        return Ok(());
    }
    if n_busca > 0 {
        println!("hit@3 {h3}/{n_busca}   hit@5 {h5}/{n_busca}   MRR {:.3}", rr / n_busca as f64);
    }
    if let Some(t) = resumo["abstencao"].as_f64() {
        println!("abstenção {:.0}% ({certas}/{ausentes})", 100.0 * t);
    }
    println!("latência p95 da busca: {:.1} ms", resumo["latencia_p95_ms"].as_f64().unwrap_or(0.0));
    let (lo, hi) = wilson(ok_total, n);
    let tipos: Vec<String> = por_tipo.iter().map(|(k, v)| format!("{k} {}/{}", v.1, v.0)).collect();
    println!("passou {ok_total}/{n}  (IC95% {:.0}% a {:.0}%)   por tipo: {}", 100.0 * lo, 100.0 * hi, tipos.join(", "));
    if let Some(antes) = base {
        println!("== contra a base");
        for k in ["passou", "hit3", "hit5", "mrr", "abstencao", "latencia_p95_ms"] {
            if let (Some(x), Some(y)) = (antes[k].as_f64(), resumo[k].as_f64()) {
                println!("  {k}: {x:.3} -> {y:.3} ({:+.3})", y - x);
            }
        }
    }
    if n < MIN_CASOS {
        println!("   ⚠ {n} casos: abaixo de {MIN_CASOS}, o intervalo é largo; só regressão grande aparece. Escreva mais casos à mão, com 'atual' e 'nenhuma'.");
    }
    Ok(())
}
