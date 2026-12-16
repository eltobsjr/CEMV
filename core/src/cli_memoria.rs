//! `status`, `vaults`, `uso`, `continuidade`, `precedentes`, `patterns`, `dups`, `graph`, `global-init` e `session-close`.
//! Porte dos `cmd_*` de `scripts/xmem.py`.

use crate::args::Args;
use crate::busca::{self, Filtro};
use crate::cli::{json_bonito, liberar};
use crate::indice::{self, Ambiente};
use crate::{consultas, grafo, quadro, sessao, texto, vault};
use chrono::Local;
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

type R<T> = Result<T, String>;

fn e<T: std::fmt::Display>(x: T) -> String {
    x.to_string()
}

pub fn vaults(a: &Ambiente) {
    for v in indice::vaults(a) {
        let Ok(m) = indice::ler_manifesto(&v) else { continue };
        let nome = v.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
        println!("{nome:26} sens={:7} crossmem={:9} {}", m.sens, vault::politica(&m.sens, &m.crossmem), v.display());
    }
}

struct Projeto {
    nome: String,
    vault: String,
    sens: String,
    policy: String,
    n: i64,
    devtrack: String,
}

fn projetos(c: &Connection) -> R<Vec<Projeto>> {
    let mut st = c.prepare("select project, vault, sens, policy, count(*) n, max(case when kind='devtrack' then data end) from notes group by project order by project").map_err(e)?;
    let out = st.query_map([], |r| {
        let t = |i| -> rusqlite::Result<String> { Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default()) };
        Ok(Projeto { nome: t(0)?, vault: t(1)?, sens: t(2)?, policy: t(3)?, n: r.get(4)?, devtrack: t(5)? })
    }).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    Ok(out)
}

fn ou_traco(t: &str) -> &str {
    if t.is_empty() { "—" } else { t }
}

fn status(a: &Ambiente, c: &Connection) -> R<()> {
    let n = |t: &str| c.query_row(&format!("select count(*) from {t}"), [], |r| r.get::<_, i64>(0)).map_err(e);
    println!("índice: {}\nesquema: v{}; notas: {}; trechos: {}; arestas: {}", a.banco.display(), indice::ESQUEMA, n("notes")?, n("chunks")?, n("edges")?);
    for p in projetos(c)? {
        println!("  {:24} {:4} notas  último devtrack {}  sens={} crossmem={}", p.nome, p.n, ou_traco(&p.devtrack), p.sens, p.policy);
    }
    Ok(())
}

fn uso(a: &Ambiente, c: &Connection) -> R<()> {
    let d = consultas::uso_resumo(a, c)?;
    if d.is_null() {
        println!("(sem registro de uso ainda: o log nasce na primeira busca, digest ou abertura de sessão)");
        return Ok(());
    }
    let lista = |v: &Value| v.as_object().into_iter().flatten().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ");
    let log = indice::env("USO").map(PathBuf::from).unwrap_or_else(|| a.dado("uso.jsonl"));
    println!("{} consultas registradas em {}", d["registros"], log.display());
    println!("por comando: {}", lista(&d["por_comando"]));
    println!("por projeto: {}", lista(&d["por_projeto"]));
    if d["buscas"].as_u64() > Some(0) {
        println!("buscas (search/recall) que voltaram vazias: {} de {} ({}%) — vazia é só um piso: uma busca com resultado ainda pode não ter achado nota útil",
            d["buscas_vazias"], d["buscas"], d["pct_vazias"]);
    }
    println!("notas ativas (com mais de {} dias) que nunca voltaram: {} de {} ({}%)", d["carencia_dias"], d["nunca_voltaram"], d["ativas"], d["pct_nunca"]);
    Ok(())
}

fn continuidade(c: &Connection, a: &Args) -> R<()> {
    let mut v = quadro::continuidade(c, a.pos.get(1).map(String::as_str))?;
    let (itens, volta) = v.iter().fold((0, 0), |t, x| (t.0 + x.1, t.1 + x.2));
    let par = |i: u64, r: u64| json!({"itens": i, "reaparecem": r, "nunca": i - r});
    if a.tem("--json") {
        let m: Map<String, Value> = v.iter().map(|x| (x.0.clone(), par(x.1, x.2))).collect();
        println!("{}", json_bonito(&json!({"projetos": m, "total": par(itens, volta)})));
        return Ok(());
    }
    println!("Caixas abertas num devtrack, com o projeto seguindo 14+ dias depois: quantas reaparecem (feitas ou reescritas) e quantas nunca mais.");
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (p, i, r) in v {
        println!("  {p:24} {i:4} itens  reaparecem {r:4}  nunca {:4} ({}%)", i - r, 100 * (i - r) / i);
    }
    if itens > 0 {
        println!("TOTAL {itens} itens: nunca reaparecem {} ({}%)", itens - volta, 100 * (itens - volta) / itens);
    }
    Ok(())
}

/// Soluções de OUTROS projetos: título e link sempre; trecho e caminho só de vault `completo`.
fn precedentes(amb: &Ambiente, c: &Connection, a: &Args, cwd: &Path) -> R<()> {
    let tema = a.p(1, "o tema")?;
    let dentro = busca::detectar_projeto(c, cwd).map_err(e)?;
    let atual = a.val("--project-atual").map(String::from).or_else(|| dentro.clone());
    let f = Filtro { menos_projeto: atual.clone(), cobertura_minima: 0.34,
        leitor: dentro.clone(), sem_politica: a.tem("--sem-politica"), ..Default::default() };
    let hits = busca::hibrida(c, tema, a.num("--limit", 5)?, &f).map_err(e)?;
    let refs: Vec<Value> = hits.iter().map(|h| json!(busca::referencia(&h.row))).collect();
    sessao::registrar_uso(amb, "precedentes", atual.as_deref().unwrap_or(""), &refs);
    let d: Vec<Value> = hits.iter().map(|h| {
        let r = &h.row;
        let aberto = busca::visivel(r, dentro.as_deref(), a.tem("--sem-politica")) == "completo";
        json!({"titulo": r.title, "ref": busca::referencia(r), "projeto": r.project, "tipo": r.tipo, "data": r.data.chars().take(10).collect::<String>(),
               "status": r.status, "restrito": !aberto, "trecho": if aberto { texto::trecho(&r.text, tema, 160) } else { String::new() },
               "path": if aberto { r.path.as_str() } else { "" }})
    }).collect();
    if a.tem("--json") {
        println!("{}", json_bonito(&Value::Array(d)));
        return Ok(());
    }
    if d.is_empty() {
        println!("(nenhum precedente em outros projetos)");
        return Ok(());
    }
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    for p in &d {
        let data = Some(t(&p["data"])).filter(|x| !x.is_empty()).unwrap_or_else(|| "s/ data".into());
        println!("- {}  `{}`  ({}, {data})", t(&p["titulo"]), t(&p["ref"]), t(&p["tipo"]));
        let trecho = t(&p["trecho"]);
        println!("    {}", if trecho.is_empty() { "(restrito: só título e link; abra só se o usuário pedir)" } else { &trecho });
    }
    println!("Usou um? Cite na spec: `referencia: <ref>` no frontmatter. Confirme que o contexto é o mesmo antes de aplicar.");
    Ok(())
}

/// Monta o vault global: um cartão por projeto (nunca sobrescreve), o INDEX.md (gerado) e o manifesto (se faltar).
fn global_init(a: &Ambiente, c: &Connection, args: &Args, cwd: &Path) -> R<()> {
    let pedido = args.val("--path").unwrap_or("~/GlobalSecondBrain");
    let root = match pedido.strip_prefix("~/") {
        Some(r) => a.home.join(r),
        None => cwd.join(pedido),
    };
    let root: PathBuf = std::path::absolute(root).map_err(e)?.components().collect();
    for d in ["projetos", "padroes", "licoes"] {
        std::fs::create_dir_all(root.join(d)).map_err(e)?;
    }
    let hoje = Local::now().date_naive();
    let rows = projetos(c)?;
    let mut tabela = vec!["| Projeto | Sensibilidade | Memória cruzada | Notas | Último devtrack | Vault |".to_string(), "|---|---|---|---|---|---|".into()];
    for p in &rows {
        let Projeto { nome, vault, sens, policy, n, devtrack } = p;
        let cartao = root.join("projetos").join(format!("{nome}.md"));
        if !cartao.exists() {
            std::fs::write(cartao, format!("---\ntipo: projeto\nprojeto: {nome}\nsensibilidade: {sens}\ncrossmem: {policy}\ngerado: {hoje}\n---\n\n# {nome}\n\nVault: `{vault}`\n\nEstado: abra `ESTADO.md` do vault. Cartão apenas aponta; o conteúdo vive no vault do projeto.\n")).map_err(e)?;
        }
        tabela.push(format!("| [[projetos/{nome}\\|{nome}]] | {sens} | {policy} | {n} | {} | `{vault}` |", ou_traco(devtrack)));
    }
    std::fs::write(root.join("INDEX.md"), format!("---\ntipo: indice-global\ngerado: {hoje}\ngerado-por: cemv global-init\n---\n\n# Índice global — memória cruzada\n\n> Gerado; não edite. Pastas: `projetos/` (cartões), `padroes/` (padrões consolidados entre projetos), `licoes/` (lições promovidas).\n> Buscar: `python3 -I scripts/xmem.py search \"...\"` · problema já resolvido em outro projeto: `... recall \"...\"`.\n\n{}\n", tabela.join("\n"))).map_err(e)?;
    let manifesto = root.join("_secondbrain.md");
    if !manifesto.exists() {
        std::fs::write(manifesto, format!("---\nschema: 2\ntipo-vault: global\nversionado: false\nsensibilidade: normal   # só ponteiros e padrões consolidados; nunca copie trechos de vaults 🔒 para cá\ncrossmem: completo\nbackup: true\nhooks: false\npapeis:\n  indice: INDEX.md\nextras:\n  - {{ path: projetos/, descricao: \"Cartões dos projetos (apontam para os vaults)\" }}\n  - {{ path: padroes/, descricao: \"Padrões consolidados entre projetos\" }}\n  - {{ path: licoes/, descricao: \"Lições promovidas de um projeto para todos\" }}\ncriado: {hoje}\n---\n\n# Vault global\n\nMemória cruzada dos projetos. O índice de busca fica fora do vault (`{}`) e é reconstruível.\n", a.banco.display())).map_err(e)?;
    }
    println!("vault global em {}: {} cartões de projeto, INDEX.md", root.display(), rows.len());
    Ok(())
}

/// Parte mecânica do /cemv-devtrack, só leitura: último devtrack e lacuna, git da sessão, quadro, conciliação e agenda.
fn session_close(c: &Connection, a: &Args, cwd: &Path) -> R<()> {
    let cur = match a.pos.get(1) {
        Some(p) => p.clone(),
        None => busca::detectar_projeto(c, cwd).map_err(e)?.ok_or("session-close: projeto não detectado; passe o nome do projeto.")?,
    };
    liberar(c, &cur, cwd, a.tem("--sem-politica"))?;
    let hoje = Local::now().date_naive();
    println!("# Fechamento de sessão: {cur} ({hoje})");
    let mut devs: Vec<String> = c.prepare("select rel from notes where project=? and kind='devtrack'").map_err(e)?
        .query_map([&cur], |r| r.get(0)).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    devs.sort();
    let nome = |d: &str| d.rsplit('/').next().unwrap_or(d).to_string();
    match devs.last() {
        Some(ult) => {
            let gap = crate::semana::parse_data(&nome(ult)).map(|d| (hoje - d).num_days());
            println!("Último devtrack: {ult}{}", gap.map(|g| format!(" ({g} dias atrás)")).unwrap_or_default());
            if let Some(g) = gap.filter(|g| *g > 3) {
                println!("⚠ lacuna de {g} dias: avise o usuário e ofereça um devtrack do período (git log como fonte).");
            }
            if let Some(d) = devs.iter().rfind(|d| nome(d).contains(&hoje.to_string())) {
                println!("⚠ já existe devtrack de hoje ({d}): acrescente a ele em vez de criar outro.");
            }
        }
        None => println!("Nenhum devtrack ainda neste projeto."),
    }
    let base = quadro::vault_de(c, &cur).and_then(|v| v.parent().map(Path::to_path_buf)).unwrap_or_else(|| cwd.into());
    let rodar = |titulo: &str, mut cmd: Command| -> R<()> {
        let o = cmd.current_dir(cwd).output().map_err(e)?;
        let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        let out: String = out.trim().chars().take(2500).collect();
        println!("\n## {titulo}\n{}", if out.is_empty() { "(nada)" } else { &out });
        Ok(())
    };
    if base.join(".git").is_dir() {
        for (titulo, args) in [("Git: arquivos alterados", &["status", "--short"][..]), ("Git: commits nas últimas 10 h", &["log", "--oneline", "--since=10 hours ago"])] {
            let mut g = Command::new("git");
            g.arg("-C").arg(&base).args(args);
            rodar(titulo, g)?;
        }
    }
    let eu = std::env::current_exe().map_err(e)?;
    for (titulo, args) in [("Quadro: abertos", vec!["board", "show", "--project", &cur, "--status", "a-fazer,fazendo,bloqueado"]),
        ("Conciliação com o git", vec!["reconcile", &cur]), ("Revisão semanal", vec!["board", "revisao", "--project", &cur]),
        ("Agenda", vec!["board", "agenda", "--project", &cur])] {
        let mut x = Command::new(&eu);
        x.args(crate::cli_main::prefixo_do_executavel()).args(args);
        if a.tem("--sem-politica") {
            x.arg("--sem-politica");
        }
        rodar(titulo, x)?;
    }
    println!("\nAgora: pergunte, em lote, o destino das pendências (feito, segue, descartado), escreva o devtrack e atualize o ESTADO.md.");
    Ok(())
}

pub const COMANDOS: &[&str] = &["status", "uso", "continuidade", "precedentes", "patterns", "dups", "graph", "global-init", "session-close"];

/// `c` já vem com o índice sincronizado.
pub fn rodar(amb: &Ambiente, c: &Connection, a: &Args, cwd: &Path) -> R<()> {
    let dentro = busca::detectar_projeto(c, cwd).map_err(e)?;
    let quem = consultas::Quem { atual: dentro.as_deref(), sem_politica: a.tem("--sem-politica") };
    match a.pos[0].as_str() {
        "status" => status(amb, c)?,
        "uso" => uso(amb, c)?,
        "continuidade" => continuidade(c, a)?,
        "precedentes" => precedentes(amb, c, a, cwd)?,
        "patterns" => println!("{}", grafo::padroes(c, a.num("--min-projects", 2)?, a.num("--min-score", 0.30)?, a.num("--limit", 12)?, quem)?),
        "dups" => {
            let padrao = std::env::var("XMEM_T_DUP").ok().and_then(|v| v.parse().ok()).unwrap_or(0.80);
            println!("{}", grafo::duplicatas(c, a.num("--min", padrao)?, a.num("--limit", 20)?, quem)?);
        }
        "graph" => {
            let o = grafo::Opcoes { projeto: a.val("--project"), min_score: a.num("--min-score", 0.0)?, layout: a.tem("--layout"),
                recalcular: a.tem("--recompute"), tarefas: a.tem("--tarefas"), atual: dentro.as_deref(), sem_politica: a.tem("--sem-politica") };
            println!("{}", grafo::grafo(amb, c, &o)?);
        }
        "global-init" => global_init(amb, c, a, cwd)?,
        _ => session_close(c, a, cwd)?,
    }
    Ok(())
}
