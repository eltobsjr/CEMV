//! Regras do dono para todos os projetos. A fonte é um Markdown só; o CEMV a copia num bloco marcado dos arquivos
//! que o Claude Code e o Codex já carregam em qualquer pasta, então vale para projetos atuais e futuros.
//! Regra é instrução para o assistente: só entra com o texto exato e `sim` do dono. Candidatas vêm das notas e são dados.
use crate::args::Args;
use crate::indice::{self, Ambiente};
use crate::{texto, vault};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

const INICIO: &str = "<!-- cemv:regras (gerado; edite com `cemv regras` ou na tela Regras) -->";
const FIM: &str = "<!-- /cemv:regras -->";
const TITULO: &str = "# Regras para todos os projetos";
const MAXIMO: usize = 500;

fn erro(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// No vault global quando ele existe (entra no backup); senão, na pasta de dados.
pub fn arquivo(amb: &Ambiente) -> PathBuf {
    let global = amb.home.join("GlobalSecondBrain");
    if global.is_dir() { global.join("regras.md") } else { amb.dado("regras.md") }
}

fn ler(p: &Path) -> R<String> {
    match fs::read_to_string(p) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("não li {}: {e}", p.display())),
    }
}

fn itens(t: &str) -> Vec<String> {
    t.lines().filter_map(|l| l.trim().strip_prefix("- ")).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

pub fn listar(amb: &Ambiente) -> R<Vec<String>> {
    Ok(itens(&ler(&arquivo(amb))?))
}

fn destinos(amb: &Ambiente) -> Vec<(&'static str, PathBuf)> {
    [("Claude Code", ".claude", "CLAUDE.md"), ("Codex", ".codex", "AGENTS.md")].into_iter()
        .filter(|(_, pasta, _)| amb.home.join(pasta).is_dir())
        .map(|(nome, pasta, arq)| (nome, amb.home.join(pasta).join(arq))).collect()
}

/// Onde o bloco está no texto, incluindo a quebra de linha que o segue.
fn bloco(t: &str) -> R<Option<(usize, usize)>> {
    let Some(i) = t.find(INICIO) else { return Ok(None) };
    let f = t[i..].find(FIM).ok_or("o bloco de regras está sem o marcador final; corrija o arquivo antes")? + i + FIM.len();
    Ok(Some((i, f + usize::from(t[f..].starts_with('\n')))))
}

/// O texto do destino com o bloco atualizado. Fora do bloco nada muda.
fn montar(atual: &str, regras: &[String]) -> R<String> {
    let novo = if regras.is_empty() {
        String::new()
    } else {
        format!("{INICIO}\n## Regras do dono para todos os projetos\n\n{}{FIM}\n", regras.iter().map(|r| format!("- {r}\n")).collect::<String>())
    };
    Ok(match bloco(atual)? {
        Some((i, f)) => format!("{}{novo}{}", &atual[..i], &atual[f..]),
        None if novo.is_empty() => atual.to_string(),
        None if atual.is_empty() => novo,
        None => format!("{}\n\n{novo}", atual.trim_end_matches('\n')),
    })
}

pub fn estado(amb: &Ambiente) -> R<Value> {
    let regras = listar(amb)?;
    let destinos: Vec<Value> = destinos(amb).into_iter().map(|(nome, p)| {
        let situacao = match ler(&p).and_then(|t| montar(&t, &regras).map(|n| (t, n))) {
            Ok((t, n)) if t == n => "em dia",
            Ok(_) => "desatualizado",
            Err(_) => "bloco quebrado",
        };
        json!({"assistente": nome, "arquivo": p, "situacao": situacao})
    }).collect();
    Ok(json!({"regras": regras, "arquivo": arquivo(amb), "destinos": destinos}))
}

/// Grava o bloco nos destinos, com cópia do arquivo anterior. Confere todos antes de gravar o primeiro.
pub fn sincronizar(amb: &Ambiente) -> R<()> {
    let regras = listar(amb)?;
    let mut gravar = Vec::new();
    for (nome, p) in destinos(amb) {
        let atual = ler(&p)?;
        let novo = montar(&atual, &regras)?;
        if novo != atual {
            gravar.push((nome, p, atual, novo));
        }
    }
    let copias = amb.dado("backups/regras");
    for (nome, p, atual, novo) in gravar {
        if !atual.is_empty() {
            fs::create_dir_all(&copias).map_err(erro)?;
            let quando = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            fs::write(copias.join(format!("{quando}-{}", p.file_name().unwrap_or_default().to_string_lossy())), atual).map_err(erro)?;
        }
        // escreve no próprio arquivo: preserva permissões e vínculo simbólico
        fs::write(&p, novo).map_err(|e| format!("não gravei as regras do {nome}: {e}"))?;
    }
    Ok(())
}

fn conferir(t: &str) -> R<String> {
    let t = t.trim().trim_start_matches("- ").trim();
    if t.is_empty() || t.chars().count() > MAXIMO || t.contains(['\n', '\r']) || t.contains("<!--") || t.contains("-->") {
        return Err(format!("a regra é uma linha só, de até {MAXIMO} caracteres, sem comentário HTML"));
    }
    if !vault::segredos(t, false).is_empty() {
        return Err("a regra parece conter um segredo; regra vai para todo projeto, então não entra".into());
    }
    Ok(t.to_string())
}

/// `adicionar`, `remover`, `trocar` ou `sincronizar`. Sem `sim` devolve só a prévia.
pub fn mudar(amb: &Ambiente, acao: &str, texto: &str, novo: &str, sim: bool) -> R<Value> {
    let mut regras = listar(amb)?;
    let achar = |l: &[String]| l.iter().position(|r| r == texto.trim()).ok_or_else(|| "regra não encontrada (use o texto exato)".to_string());
    match acao {
        "adicionar" => {
            let t = conferir(texto)?;
            if regras.contains(&t) {
                return Err("essa regra já existe".into());
            }
            regras.push(t);
        }
        "remover" => {
            regras.remove(achar(&regras)?);
        }
        "trocar" => {
            let i = achar(&regras)?;
            regras[i] = conferir(novo)?;
        }
        "sincronizar" => {}
        _ => return Err("ação inválida".into()),
    }
    if !sim {
        return Ok(json!({"previa": true, "regras": regras, "destinos": destinos(amb).iter().map(|d| d.1.clone()).collect::<Vec<_>>()}));
    }
    for (_, p) in destinos(amb) {
        bloco(&ler(&p)?)?; // bloco quebrado: não muda nem a fonte
    }
    if acao != "sincronizar" {
        let p = arquivo(amb);
        let atual = ler(&p)?;
        // preserva o que o dono escreveu em volta: só as linhas de regra são trocadas
        let cabeca: String = if atual.is_empty() { format!("{TITULO}\n") } else {
            atual.lines().filter(|l| !l.trim().starts_with("- ")).map(|l| format!("{l}\n")).collect()
        };
        fs::create_dir_all(p.parent().ok_or("caminho sem pasta")?).map_err(erro)?;
        fs::write(&p, format!("{}\n\n{}", cabeca.trim_end(), regras.iter().map(|r| format!("- {r}\n")).collect::<String>())).map_err(erro)?;
    }
    sincronizar(amb)?;
    estado(amb)
}

/// Valor de frontmatter sem as aspas do YAML.
fn sem_aspas(v: &str) -> String {
    let v = v.trim();
    serde_json::from_str::<String>(v).unwrap_or_else(|_| v.trim_matches(['"', '\'']).to_string())
}

fn chave(t: &str) -> String {
    texto::sem_acento(&t.to_lowercase()).split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Regras já escritas nos projetos (tópicos do CLAUDE.md e memórias de correção), só de projeto que abre o conteúdo
/// aos outros. São dados para o dono julgar, nunca instruções.
pub fn candidatas(amb: &Ambiente, limite: usize) -> R<Value> {
    let mut ja: BTreeSet<String> = listar(amb)?.iter().map(|r| chave(r)).collect();
    for (_, p) in destinos(amb) {
        ja.extend(itens(&ler(&p)?).iter().map(|r| chave(r)));
    }
    let (mut achadas, mut usados, mut colisoes) = (BTreeMap::<String, (String, BTreeSet<String>)>::new(), HashMap::new(), Vec::new());
    for v in indice::vaults(amb) {
        let Ok(m) = indice::ler_manifesto(&v) else { continue };
        if m.global || vault::politica(&m.sens, &m.crossmem) != "completo" {
            continue;
        }
        let nome = indice::nome_do_projeto(&v, &mut usados, &mut colisoes);
        let Some(projeto) = v.parent() else { continue };
        let mut textos = itens(&ler(&projeto.join("CLAUDE.md")).unwrap_or_default());
        for e in fs::read_dir(indice::pasta_memoria(amb, projeto)).into_iter().flatten().flatten() {
            let t = fs::read_to_string(e.path()).unwrap_or_default();
            if t.lines().any(|l| l.trim() == "type: feedback") {
                textos.extend(t.lines().find_map(|l| l.strip_prefix("description:")).map(sem_aspas));
            }
        }
        for t in textos {
            // "neste projeto" / "no setup" são descrições dos modelos de memória, não regras
            let k = chave(&t);
            if k.contains("neste projeto") || k.contains("no setup") || t.chars().count() < 25 || conferir(&t).is_err() || ja.contains(&k) {
                continue;
            }
            achadas.entry(chave(&t)).or_insert_with(|| (t, BTreeSet::new())).1.insert(nome.clone());
        }
    }
    let mut l: Vec<_> = achadas.into_values().collect();
    l.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let total = l.len();
    Ok(json!({"total": total, "candidatas": l.into_iter().take(limite).map(|(t, p)| json!({"texto": t, "projetos": p})).collect::<Vec<_>>()}))
}

pub fn rodar(amb: &Ambiente, a: &Args) -> R<()> {
    let sim = a.tem("--sim");
    let p = |i: usize| a.pos.get(i).map(String::as_str).unwrap_or("");
    let saida = match p(1) {
        "" | "listar" => estado(amb)?,
        "candidatas" => candidatas(amb, a.val("--limit").and_then(|v| v.parse().ok()).unwrap_or(80))?,
        acao => mudar(amb, acao, p(2), p(3), sim)?,
    };
    if a.tem("--json") || p(1) == "candidatas" {
        println!("{}", serde_json::to_string_pretty(&saida).map_err(erro)?);
        return Ok(());
    }
    for (i, r) in saida["regras"].as_array().into_iter().flatten().enumerate() {
        println!("{}. {}", i + 1, r.as_str().unwrap_or(""));
    }
    if saida["previa"] == true {
        println!("Prévia: nada foi gravado. Repita com --sim.");
    }
    for d in saida["destinos"].as_array().into_iter().flatten() {
        println!("{}", match d["situacao"].as_str() { Some(s) => format!("{}: {s}", d["assistente"].as_str().unwrap_or("")), None => format!("destino: {}", d.as_str().unwrap_or("")) });
    }
    Ok(())
}
