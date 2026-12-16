//! O que o setup e a migração fazem num vault: manifesto inferido, rascunho do ESTADO, INDEX.md e frontmatter.
//! Porte de `infer_manifest.py`, `gen_estado.py`, `build_index.py` e `add_frontmatter.py`. Nada é movido nem apagado.

use crate::args::Args;
use crate::cli::liberar_vault;
use crate::indice::{self, tipo_por_caminho};
use crate::nota::{self, Valor};
use crate::texto::linhas;
use crate::{repos, vault};
use chrono::Local;
use indexmap::IndexMap;
use regex::Regex;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;

type R<T> = Result<T, String>;

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

fn nome_de(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn rel_de(p: &Path, base: &Path) -> String {
    p.strip_prefix(base).unwrap_or(p).to_string_lossy().into_owned()
}

/// Como o `os.walk`: os arquivos da pasta e depois cada subpasta (link para pasta não é seguido).
fn andar(d: &Path, pular: &[&str], ocultas: bool, out: &mut Vec<PathBuf>) {
    let mut dirs = Vec::new();
    for x in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let n = x.file_name().to_string_lossy().into_owned();
        if x.path().is_dir() {
            if x.file_type().is_ok_and(|t| t.is_dir()) && !pular.contains(&n.as_str()) && (ocultas || !n.starts_with('.')) {
                dirs.push(x.path());
            }
        } else {
            out.push(x.path());
        }
    }
    for x in dirs {
        andar(&x, pular, ocultas, out);
    }
}

/// `(papeis, extras)` do manifesto.
fn manifesto(v: &Path) -> R<(IndexMap<String, String>, Vec<(String, String)>)> {
    let t = nota::ler_arquivo(&v.join("_secondbrain.md")).map_err(e)?;
    let fm = re(r"(?s)\A---\r?\n(.*?)\r?\n---").captures(&t).ok_or("manifesto sem frontmatter")?;
    let item = re(r#"path:\s*([^,}]+),\s*descricao:\s*"([^"]*)""#);
    let (mut extras, mut dentro) = (Vec::new(), false);
    for ln in linhas(&fm[1]) {
        if ln.starts_with("extras:") || ln.starts_with("papeis:") {
            dentro = ln.starts_with("extras:");
        } else if !ln.is_empty() && !ln.starts_with([' ', '\t']) {
            dentro = false;
        } else if let Some(c) = dentro.then(|| item.captures(ln)).flatten() {
            extras.push((c[1].trim().to_string(), c[2].to_string()));
        }
    }
    Ok((indice::papeis(v), extras))
}

/// Frontmatter só com texto (leitor simples, sem YAML) e o corpo.
fn texto_e_corpo(t: &str) -> (IndexMap<String, String>, &str) {
    let Some(c) = re(r"(?s)\A---\r?\n(.*?)\r?\n---\r?\n?").captures(t) else { return (IndexMap::new(), t) };
    let fm = nota::frontmatter_simples(c.get(1).unwrap().as_str()).into_iter().map(|(k, v)| {
        let v = match v {
            Valor::Logico(b) => b.to_string(),
            Valor::Mapa(_) => String::new(),
            x => x.plano(),
        };
        (k, v)
    }).collect();
    (fm, &t[c.get(0).unwrap().end()..])
}

// ------------------------------------------------------------------ INDEX.md

fn entrada(v: &Path, p: &Path) -> Option<String> {
    let rel = rel_de(p, v);
    let stem = rel.strip_suffix(".md").unwrap_or(&rel);
    let t: String = nota::ler_arquivo(p).ok()?.chars().take(6000).collect();
    let (fm, corpo) = texto_e_corpo(&t);
    let base = stem.rsplit('/').next().unwrap_or(stem);
    let titulo = nota::primeiro_h1(corpo).filter(|x| !x.is_empty()).unwrap_or_else(|| base.to_string());
    let meta: Vec<&str> = ["tipo", "data", "status"].iter().filter_map(|k| fm.get(*k)).filter(|x| !x.is_empty()).map(String::as_str).collect();
    let norm = |x: &str| re(r"\W+").replace_all(&x.to_lowercase(), "").into_owned();
    let redundante = norm(base).contains(&norm(&titulo)) || norm(base).contains(&norm(titulo.split_once(':').map_or(titulo.as_str(), |x| x.1)));
    let mut linha = format!("- [[{stem}]]");
    if !redundante {
        let curto: String = titulo.chars().take(90).collect();
        linha += &format!(" — {curto}{}", if titulo.chars().count() > 90 { "…" } else { "" });
    }
    if !meta.is_empty() {
        linha += &format!(" · {}", meta.join(" · "));
    }
    Some(linha.replace('|', "\\|"))
}

fn secao(v: &Path, titulo: &str, caminho: &str, papel: &str) -> Vec<String> {
    let cheio = v.join(caminho);
    let mut arqs = if cheio.is_file() { vec![cheio] } else { vault::arquivos_md(&cheio) };
    if arqs.is_empty() {
        return Vec::new();
    }
    let recentes = papel == "devtrack";
    arqs.sort_by_key(|p| rel_de(p, v));
    if recentes {
        arqs.reverse();
    }
    let limite = match papel {
        "devtrack" => 12,
        "commits" => 8,
        _ => 40,
    };
    let mut out = vec![format!("## {titulo} ({})", arqs.len()), format!("`{caminho}`"), String::new()];
    out.extend(arqs.iter().take(limite).filter_map(|p| entrada(v, p)));
    if arqs.len() > limite {
        let dica = if recentes { "as mais recentes acima" } else { "liste a pasta para ver todas" };
        out.push(format!("- … mais {} notas em `{caminho}` ({dica})", arqs.len() - limite));
    }
    out.push(String::new());
    out
}

/// (texto do INDEX.md, número de entradas).
pub fn indice_do_vault(v: &Path) -> R<(String, usize)> {
    let (papeis, extras) = manifesto(v)?;
    let nome = Some(nome_de(v).replace("SecondBrain", "")).filter(|x| !x.is_empty()).unwrap_or_else(|| "projeto".into());
    let (mut corpo, mut vistos) = (Vec::new(), HashSet::new());
    for (papel, caminho) in &papeis {
        if papel == "estado" || papel == "indice" {
            continue;
        }
        let titulo = match papel.as_str() {
            "devtrack" => "Devtracks".into(),
            "decisoes" => "Decisões".into(),
            "features" => "Features".into(),
            "rfcs" => "RFCs".into(),
            "postmortems" => "Postmortems".into(),
            "releases" => "Releases".into(),
            "commits" => "Commits".into(),
            "prioridade" => "Prioridades".into(),
            "analise" => "Análises".into(),
            x => {
                let mut c = x.chars();
                c.next().map(|p| p.to_uppercase().collect::<String>() + &c.as_str().to_lowercase()).unwrap_or_default()
            }
        };
        corpo.extend(secao(v, &String::from(titulo), caminho, papel));
        vistos.insert(caminho.trim_end_matches('/').split('/').next().unwrap_or("").to_string());
    }
    for (caminho, desc) in &extras {
        let topo = caminho.trim_end_matches('/');
        if vistos.contains(topo) {
            continue;
        }
        let titulo = if desc.is_empty() { topo.to_string() } else { format!("{topo} — {desc}") };
        corpo.extend(secao(v, &titulo, caminho, ""));
    }
    let mut raiz: Vec<String> = std::fs::read_dir(v).map_err(e)?.flatten().map(|x| x.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".md") && !["INDEX.md", "_secondbrain.md", "README.md"].contains(&f.as_str())).collect();
    raiz.sort();
    let mut cabeca = Vec::new();
    if !raiz.is_empty() {
        cabeca = vec!["## Raiz do vault".to_string(), String::new()];
        cabeca.extend(raiz.iter().map(|f| format!("- [[{}]]", &f[..f.len() - 3])));
        cabeca.push(String::new());
    }
    let total = cabeca.iter().chain(&corpo).filter(|l| l.starts_with("- [[")).count();
    let estado = papeis.get("estado").map_or("ESTADO.md", String::as_str);
    let retrato = if crate::painel::arquivo_estado(v).is_some() {
        format!(" Retrato atual: [[{}]].", estado.trim_end_matches(".md"))
    } else { String::new() };
    let mut out = vec!["---".to_string(), "tipo: indice".into(), format!("gerado: {}", Local::now().date_naive()), "gerado-por: cemv build-index".into(), "---".into(), String::new(),
        format!("# Índice — {nome}"), String::new(), "> Gerado automaticamente. **Não edite**; rode `cemv build-index` (o `/cemv-devtrack` já faz isso).".into(),
        format!("> Mapa de pastas e regras do vault: [[_secondbrain]].{retrato}"), String::new()];
    out.extend(cabeca);
    out.extend(corpo);
    Ok((format!("{}\n", out.join("\n").trim_end()), total))
}

// ------------------------------------------------------------------ rascunho do ESTADO.md

fn secao_do_texto(corpo: &str, padrao: &str) -> String {
    let Some(m) = re(&format!(r"(?mi)^##+\s+(?:{padrao})[^\n]*\n")).find(corpo) else { return String::new() };
    let resto = &corpo[m.end()..];
    let fim = re(r"(?m)^##+\s").find(resto).map_or(resto.len(), |x| x.start());
    resto[..fim].trim().to_string()
}

fn limpar(s: &str, n: usize) -> String {
    let t = re(r"\s+").replace_all(&re(r"[`*_>#]").replace_all(s, ""), " ").trim().to_string();
    if t.chars().count() > n { t.chars().take(n - 1).chain(['…']).collect() } else { t }
}

/// Rascunho determinístico a partir do devtrack mais recente; `None` se não há devtrack.
pub fn rascunho_do_estado(v: &Path) -> R<Option<String>> {
    let (papeis, _) = manifesto(v)?;
    let pasta = papeis.get("devtrack").map_or("devtrack/", String::as_str);
    let data_no_nome = re(r"^\d{4}-\d{2}-\d{2}");
    let ultimo = std::fs::read_dir(v.join(pasta)).into_iter().flatten().flatten().map(|x| x.file_name().to_string_lossy().into_owned())
        .filter(|f| f.ends_with(".md") && data_no_nome.is_match(f)).max();
    let Some(ultimo) = ultimo else { return Ok(None) };
    let stem = &ultimo[..ultimo.len() - 3];
    let nome = Some(nome_de(v).replace("SecondBrain", "")).filter(|x| !x.is_empty()).unwrap_or_else(|| "projeto".into());
    let hoje = Local::now().date_naive();
    let dt = crate::semana::parse_data(stem).ok_or_else(|| format!("data inválida no nome do devtrack: {stem}"))?;
    let dias = (hoje - dt).num_days();
    let texto = nota::ler_arquivo(&v.join(pasta).join(&ultimo)).map_err(e)?;
    let (_, corpo) = texto_e_corpo(&texto);
    let titulo = nota::primeiro_h1(corpo).filter(|x| !x.is_empty()).unwrap_or_else(|| stem.to_string());
    let mut feito = secao_do_texto(corpo, "o que foi feito|resumo|contexto|visão geral");
    if feito.is_empty() {
        let sem_titulos = re(r"(?m)^#.*$").replace_all(corpo, "").into_owned();
        feito = re(r"\n\s*\n").split(&sem_titulos).find(|p| !p.trim().is_empty()).unwrap_or("").to_string();
    }
    let pend: Vec<String> = re(r"(?m)^\s*[-*]\s*\[ \]\s*(.+)$").captures_iter(corpo).map(|c| c[1].to_string()).collect();
    let prox = secao_do_texto(corpo, "pr[óo]ximos? passos?|pr[óo]xima a[çc][ãa]o|pend[êe]ncias");
    let (item, marca) = (re(r"^\s*(\d+[.)]|[-*])\s+"), re(r"^\s*(\d+[.)]|[-*])\s*(\[ \])?\s*"));
    let proximo = linhas(&prox).into_iter().find(|l| item.is_match(l)).map(|l| limpar(&marca.replace(l, ""), 160))
        .or_else(|| pend.first().map(|p| limpar(p, 160))).unwrap_or_else(|| "(definir no próximo /cemv-devtrack)".into());
    let mut out: Vec<String> = vec!["---".into(), "tipo: estado".into(), format!("atualizado: {hoje}"), format!("ultimo-devtrack: \"{stem}\""),
        "origem: rascunho gerado na migração a partir do último devtrack (o /cemv-devtrack reescreve)".into(), "---".into(), String::new(),
        format!("# Estado — {nome}"), String::new(), "## Agora".into(), format!("Último trabalho registrado: **{}** ({dt}).", limpar(&titulo, 120)),
        if feito.is_empty() { String::new() } else { limpar(&feito, 320) }];
    if dias > 30 {
        out.push(String::new());
        out.push(format!("Atenção: sem devtrack há {dias} dias (em {hoje}); confirme se o estado ainda vale."));
    }
    out.extend(["", "## Próximo passo", &proximo, "", "## Bloqueios e dependências", "- (não inferido; revise)", "", "## Pendências abertas no último devtrack"].map(String::from));
    out.extend(pend.iter().take(7).map(|p| format!("- {}", limpar(p, 160))));
    if pend.is_empty() {
        out.push("- nenhuma registrada".into());
    }
    if pend.len() > 7 {
        out.push(format!("- … e mais {} em `{pasta}{stem}.md`", pend.len() - 7));
    }
    out.push(String::new());
    out.push("## Fatos voláteis".into());
    out.push(format!("- Este estado reflete o devtrack de {dt} (em {}) — fonte: `{pasta}{stem}.md`", &hoje.to_string()[..7]));
    Ok(Some(out.join("\n").replace("\n\n\n", "\n\n") + "\n"))
}

// ------------------------------------------------------------------ frontmatter (aditivo)

fn chaves_do_frontmatter(fm: &str) -> HashSet<&str> {
    linhas(fm).into_iter().filter(|l| l.contains(':') && !l.starts_with([' ', '-', '#'])).map(|l| l.split(':').next().unwrap_or("").trim()).collect()
}

struct Ajuste {
    caminho: PathBuf,
    rel: String,
    acrescenta: Vec<String>,
    novo: String,
}

/// Acrescenta `tipo` (e `data`, quando o nome tem data). Nunca altera o corpo nem um campo existente.
fn plano_de_frontmatter(v: &Path, papeis: &IndexMap<String, String>) -> Vec<Ajuste> {
    let mut arqs = Vec::new();
    andar(v, &[".obsidian", ".git", ".trash", "node_modules", "imports"], false, &mut arqs);
    let data_no_nome = re(r"^(\d{4}-\d{2}-\d{2})\b");
    let cabecalho = re(r"(?s)\A---\r?\n(.*?)\r?\n---(\r?\n|$)");
    let mut out = Vec::new();
    for p in arqs {
        let f = nome_de(&p);
        if !f.ends_with(".md") || f == "README.md" || f == "_secondbrain.md" || std::fs::metadata(&p).map_or(true, |m| m.len() > 1_000_000) {
            continue;
        }
        let Some(texto) = std::fs::read(&p).ok().and_then(|b| String::from_utf8(b).ok()) else { continue };
        if texto.starts_with('\u{feff}') {
            continue;
        }
        let nl = if texto.chars().take(500).collect::<String>().contains("\r\n") { "\r\n" } else { "\n" };
        let rel = rel_de(&p, v);
        let mut tipo = tipo_por_caminho(&rel, papeis);
        if rel == "quadro.md" || ["padroes/", "licoes/", "projetos/"].iter().any(|x| rel.starts_with(x)) {
            // o índice tem tipos próprios para estes; aqui vale a regra dos papéis
            tipo = tipo_por_caminho(&format!("x/{f}"), papeis);
        }
        if papeis.get("indice").is_some_and(|i| i.contains('/') && rel.starts_with(i.rsplit_once('/').unwrap().0)) {
            tipo = "indice".into();
        }
        let data = data_no_nome.captures(&f).map(|c| c[1].to_string());
        let fm = cabecalho.captures(&texto);
        if texto.starts_with("---") && fm.is_none() {
            continue; // frontmatter malformado: não mexer
        }
        let (acrescenta, novo) = match fm {
            Some(fm) => {
                let chaves = chaves_do_frontmatter(fm.get(1).unwrap().as_str());
                let mut add = Vec::new();
                if !chaves.contains("tipo") {
                    add.push(format!("tipo: {tipo}"));
                }
                if let Some(d) = data.filter(|_| !["data", "date", "criado", "created"].iter().any(|k| chaves.contains(k))) {
                    add.push(format!("data: {d}"));
                }
                if add.is_empty() {
                    continue;
                }
                let novo = format!("{}{nl}{}{}", &texto[..3], add.join(nl), &texto[3..]);
                (add, novo)
            }
            None => {
                let mut add = vec![format!("tipo: {tipo}")];
                add.extend(data.map(|d| format!("data: {d}")));
                let novo = format!("---{nl}{}{nl}---{nl}{nl}{texto}", add.join(nl));
                (add, novo)
            }
        };
        out.push(Ajuste { caminho: p, rel, acrescenta, novo });
    }
    out
}

// ------------------------------------------------------------------ manifesto inferido

pub(crate) const APELIDOS: &[(&str, &[&str])] = &[("devtrack", &["devtrack"]), ("decisoes", &["decisions", "decisoes", "decisões", "adr"]), ("features", &["features", "hus", "hu", "docs/hu"]),
    ("rfcs", &["rfcs", "rfc"]), ("postmortems", &["postmortems", "postmortem"]), ("releases", &["releases"]), ("commits", &["commits"]),
    ("analise", &["analise", "análise"]), ("prioridade", &["prioridade", "prioridades"])];

fn descricao_conhecida(d: &str) -> Option<&'static str> {
    Some(match d {
        "telas" => "Mapa de telas e rotas",
        "api" => "Contrato e notas da API",
        "components" => "Notas de componentes",
        "docs" => "Documentação de apoio",
        "análise" | "analise" => "Relatórios gerados pelo /cemv-analyze",
        "auditorias" => "Auditorias e revisões",
        "metodos" => "Como gerar as notas e os artefatos",
        "arquitetura" => "Arquitetura, modelo de dados e diagramas",
        "requisitos" => "Requisitos, casos de uso e histórias",
        "entregas" | "entrega" => "O que saiu do projeto para terceiros",
        "imports" => "Dumps e pacotes importados (retratos de data fixa)",
        "diagramas" => "Diagramas",
        _ => return None,
    })
}

fn notas_em(p: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    andar(p, &[], true, &mut v);
    v.retain(|f| nome_de(f).ends_with(".md") && nome_de(f) != "README.md");
    v
}

fn formato_dos_nomes(arqs: &[PathBuf]) -> Option<&'static str> {
    let nomes: Vec<String> = arqs.iter().map(|p| nome_de(p)).collect();
    if nomes.is_empty() {
        return None;
    }
    [(r"^\d{4}-\d{2}-\d{2} - ", "AAAA-MM-DD - Título"), (r"^\d{3,4} - ", "NNN - Título"), (r"^\d{4}-\d{2}-\d{2}\.md$", "AAAA-MM-DD")].into_iter().find(|(p, _)| {
        let r = re(p);
        nomes.iter().filter(|n| r.is_match(n)).count() as f64 >= (nomes.len() as f64 * 0.6).max(1.0)
    }).map(|x| x.1)
}

fn descricoes_dos_leiames(v: &Path) -> IndexMap<String, String> {
    let linha = re(r"`([\w\-./áéíóúãõç]+?)/?`\s*[|:\-–]+\s*(.+)");
    let (barra, corte) = (re(r"[|`]"), re(r"\s{2,}|\s\|\s"));
    let mut out = IndexMap::new();
    for c in ["README.md", "00 - Índice.md", "Convenções.md"] {
        let Ok(t) = nota::ler_arquivo(&v.join(c)) else { continue };
        for ln in t.lines() {
            let Some(m) = linha.captures(ln) else { continue };
            let chave = m[1].trim_matches('/').to_string();
            let limpo = barra.replace_all(&m[2], " ").trim().to_string();
            let d: String = corte.split(&limpo).next().unwrap_or("").trim().chars().take(90).collect();
            if !chave.is_empty() && !d.is_empty() {
                out.entry(chave).or_insert(d);
            }
        }
    }
    out
}

/// `None` quando a pasta do vault não está num repositório git.
fn versionado(v: &Path) -> Option<bool> {
    let pai = v.parent()?;
    let git = |args: &[&str]| Command::new("git").arg("-C").arg(pai).args(args).output().ok().map(|o| o.status.success());
    if !git(&["rev-parse", "--is-inside-work-tree"])? {
        return None;
    }
    git(&["check-ignore", "-q", &nome_de(v)]).map(|ignorado| !ignorado)
}

/// O texto do `_secondbrain.md` proposto para um vault que ainda não tem um. Só lê.
pub fn inferir_manifesto(v: &Path) -> R<String> {
    let nome = nome_de(v);
    let mut topo: Vec<String> = std::fs::read_dir(v).map_err(e)?.flatten().filter(|x| x.path().is_dir()).map(|x| x.file_name().to_string_lossy().into_owned())
        .filter(|d| ![".obsidian", ".git", ".trash", "node_modules"].contains(&d.as_str()) && !d.starts_with('.')).collect();
    topo.sort();
    let mut papeis: IndexMap<&str, String> = IndexMap::new();
    let mut usados = HashSet::new();
    for (papel, apelidos) in APELIDOS {
        if let Some(d) = topo.iter().find(|d| apelidos.contains(&d.to_lowercase().as_str())) {
            papeis.insert(papel, format!("{d}/"));
            usados.insert(d.clone());
        } else if let Some(a) = apelidos.iter().find(|a| a.contains('/') && v.join(a).is_dir()) {
            papeis.insert(papel, format!("{a}/"));
        }
    }
    if let Some(p) = papeis.get_mut("prioridade") {
        // o /cemv-board (prioridades) grava sempre em <pasta>/atual.md
        if ["prioridade", "prioridades"].contains(&p.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_lowercase().as_str()) {
            p.push_str("atual.md");
        }
    }
    if v.join("ESTADO.md").is_file() {
        papeis.insert("estado", "ESTADO.md".into());
    }
    let descs = descricoes_dos_leiames(v);
    let extras: Vec<(String, String)> = topo.iter().filter(|d| !usados.contains(*d) && d.as_str() != "prioridade").map(|d| {
        let desc = descs.get(d).cloned().or_else(|| descricao_conhecida(&d.to_lowercase()).map(String::from)).unwrap_or_else(|| "(descrever)".into());
        (format!("{d}/"), desc)
    }).collect();
    papeis.entry("estado").or_insert_with(|| "ESTADO.md".into());
    papeis.entry("indice").or_insert_with(|| "INDEX.md".into());
    let modulos: Vec<&str> = papeis.iter().filter(|(papel, caminho)| {
        **papel != "indice" && (**papel == "estado" || !(v.join(caminho).is_dir() && notas_em(&v.join(caminho)).is_empty()))
    }).map(|x| *x.0).collect();
    let (mut nomes, mut campos) = (Vec::new(), Vec::new());
    let cabecalho = re(r"(?s)\A---\n(.*?)\n---");
    for papel in ["devtrack", "decisoes", "features", "rfcs"] {
        let Some(pasta) = papeis.get(papel).map(|p| v.join(p)).filter(|p| p.is_dir()) else { continue };
        let arqs = notas_em(&pasta);
        if let Some(n) = formato_dos_nomes(&arqs) {
            nomes.push(format!("  {papel}: \"{n}\""));
        }
        let mut conta: BTreeMap<String, usize> = BTreeMap::new();
        for f in &arqs {
            let t: String = nota::ler_arquivo(f).unwrap_or_default().chars().take(4000).collect();
            let Some(c) = cabecalho.captures(&t) else { continue };
            for k in chaves_do_frontmatter(&c[1]) {
                *conta.entry(k.to_string()).or_default() += 1;
            }
        }
        let extra: Vec<String> = conta.into_iter().filter(|(k, n)| *n as f64 >= arqs.len() as f64 * 0.5 && !["tipo", "data", "status", "atualizado"].contains(&k.as_str())).map(|x| x.0).collect();
        if !arqs.is_empty() && !extra.is_empty() {
            campos.push(format!("  {papel}: [{}]", extra.join(", ")));
        }
    }
    let vers = versionado(v);
    let mut out: Vec<String> = vec!["---".into(), "schema: 2".into(),
        format!("versionado: {}{}", vers == Some(true), if vers.is_none() { "   # não é repositório git: confirme" } else { "" }),
        "sensibilidade: normal   # normal | alta (alta = dados de startup/institucional; nunca vai para o git)".into(),
        "backup: true            # false = fora do backup para HD externo".into(), "hooks: false".into(),
        "quadro: derivado   # vault que já existia: as caixas continuam virando cartões; manual = só com o sim".into(), "tdd-hook: false".into(), "diataxis: false".into(),
        format!("modulos: [{}]", modulos.join(", ")), "papeis:".into()];
    out.extend(papeis.iter().map(|(r, p)| format!("  {r}: {p}")));
    if !extras.is_empty() {
        out.push("extras:".into());
        out.extend(extras.iter().map(|(p, d)| format!("  - {{ path: {p}, descricao: \"{d}\" }}")));
    }
    if !nomes.is_empty() {
        out.push("nomes:".into());
        out.extend(nomes);
    }
    if !campos.is_empty() {
        out.push("campos-extra:".into());
        out.extend(campos);
    }
    let pasta_projeto = v.parent().unwrap_or(v);
    let espaco = re(r"\s");
    let repositorios: Vec<String> = repos::detectar(pasta_projeto, v).iter().filter(|r| r.valido).filter_map(|r| {
        let rel = Some(rel_de(&r.caminho, pasta_projeto)).map(|x| if x.is_empty() { ".".to_string() } else { x })?;
        (!espaco.is_match(&rel)).then(|| format!("  - {rel} {}", r.papel))
    }).collect();
    if !repositorios.is_empty() {
        out.push("repos:   # repositórios git do projeto (ativo = conciliação; referencia = só se consulta sob pedido)".into());
        out.extend(repositorios);
    }
    out.extend([format!("criado: {}", Local::now().date_naive()), "migrado-de: legado".into(), "---".into(), String::new(),
        format!("# {} — Manifesto do vault", nome.replace("SecondBrain", "")), String::new(),
        "Mapa humano do vault. Edite livremente; as skills leem o frontmatter acima.".into(), String::new()]);
    Ok(out.join("\n"))
}

/// Grava o manifesto inferido, só se ainda não existir.
pub fn gravar_manifesto(v: &Path) -> R<PathBuf> {
    use std::io::Write;
    let texto = inferir_manifesto(v)?;
    let alvo = v.join("_secondbrain.md");
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&alvo).map_err(e)?;
    f.write_all(texto.as_bytes()).map_err(e)?;
    Ok(alvo)
}

pub const COMANDOS: &[&str] = &["infer-manifest", "gen-estado", "build-index", "add-frontmatter"];

pub fn rodar(a: &Args, cwd: &Path) -> R<()> {
    let cmd = a.pos[0].as_str();
    let uso = match cmd {
        "infer-manifest" => "uso: cemv infer-manifest <pasta-do-vault> [--write]",
        "build-index" => "uso: cemv build-index <vault com _secondbrain.md> [--stdout]",
        "gen-estado" => "uso: cemv gen-estado <vault com _secondbrain.md> [--write]",
        _ => "uso: cemv add-frontmatter <vault com _secondbrain.md> [--write]",
    };
    let v: PathBuf = std::path::absolute(cwd.join(a.pos.get(1).ok_or(uso)?)).map_err(e)?.components().collect();
    let tem_manifesto = v.join("_secondbrain.md").is_file();
    if cmd == "infer-manifest" {
        if !v.is_dir() {
            return Err(uso.into());
        }
        if v.join("_secondbrain.md").exists() {
            return Err("_secondbrain.md já existe; nada a inferir.".into());
        }
        if !a.tem("--write") {
            liberar_vault(&v, cwd, a.tem("--sem-politica"))?;
        }
        if a.tem("--write") {
            gravar_manifesto(&v)?;
            println!("gravado: {}", Path::new(&a.pos[1]).join("_secondbrain.md").display());
        } else {
            println!("{}", inferir_manifesto(&v)?);
            eprintln!("\n# (dry-run: nada foi gravado; use --write após confirmar)");
        }
        return Ok(());
    }
    if !tem_manifesto {
        return Err(uso.into());
    }
    let nome = nome_de(&v);
    match cmd {
        "build-index" => {
            if a.tem("--stdout") {
                liberar_vault(&v, cwd, a.tem("--sem-politica"))?;
                println!("{}", indice_do_vault(&v)?.0);
            } else {
                let (texto, n) = indice_do_vault(&v)?;
                std::fs::write(v.join("INDEX.md"), &texto).map_err(e)?;
                println!("{nome}: INDEX.md ({n} entradas, {} KB)", texto.len() / 1024);
            }
        }
        "gen-estado" => {
            let (papeis, _) = manifesto(&v)?;
            let alvo = v.join(papeis.get("estado").map_or("ESTADO.md", String::as_str));
            if alvo.exists() {
                println!("{nome}: ESTADO.md já existe; mantido.");
                return Ok(());
            }
            let Some(texto) = rascunho_do_estado(&v)? else {
                println!("{nome}: sem devtrack; ESTADO.md não gerado.");
                return Ok(());
            };
            if a.tem("--write") {
                std::fs::write(alvo, texto).map_err(e)?;
                println!("{nome}: ESTADO.md criado (rascunho).");
            } else {
                liberar_vault(&v, cwd, a.tem("--sem-politica"))?;
                println!("=== {nome}\n{texto}");
            }
        }
        _ => {
            let ajustes = plano_de_frontmatter(&v, &manifesto(&v)?.0);
            let mut por: BTreeMap<&str, usize> = BTreeMap::new();
            for x in &ajustes {
                *por.entry(&x.acrescenta[0]).or_default() += 1;
            }
            let resumo: Vec<String> = por.iter().map(|(k, n)| format!("'{k}': {n}")).collect();
            println!("{nome}: {} nota(s) a ajustar {{{}}}", ajustes.len(), resumo.join(", "));
            if a.tem("--write") {
                for x in &ajustes {
                    std::fs::write(&x.caminho, &x.novo).map_err(e)?;
                }
                println!("  gravado.");
            } else if let Some(x) = ajustes.first() {
                println!("  exemplo: {} -> {}", x.rel, x.acrescenta.join(" | "));
            }
        }
    }
    Ok(())
}
