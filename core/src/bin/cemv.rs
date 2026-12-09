//! O comando `cemv`. Por enquanto só os comandos já portados; os demais ainda são do `xmem.py`.

use cemv_core::{busca, checagem, conciliar, consultas, indice, mapa, painel, quadro, repos, sessao, specs};
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

const AJUDA: &str = "cemv (porte em andamento)
  index [--full] | search <consulta> [--project P] | recall <problema> [--todos-projetos]
  mapa [pasta]   (grafo entre projetos: só títulos e ligações)
  painel [projeto] [--json] | reconcile <projeto> [--json]
  board show [--project P] [--status a,b] | board ready | board move <projeto> <id> <coluna>
  hook-context [--json] [--cwd D] | session-end [--cwd D] | hook-edicao (lê o JSON do hook) | proximo <papel> [--vault V]
  digest <tema> [--project P] | related <nota> | insights [--period 30d] [--json] | absorb-check <texto> [--project P]
  check <vault> [--json] | check --nota <arquivo.md>
  board propose <projeto> [--dias N] [--json]
  spec status [--vault V] [--json] | spec verificar --spec NNN [--vault V] [--ca CA01] [--sim] | spec aprovar --vault V --comando C";

struct Args {
    pos: Vec<String>,
    op: IndexMap<String, Vec<String>>,
}

impl Args {
    fn novo(v: impl Iterator<Item = String>) -> Self {
        let (mut pos, mut op) = (Vec::new(), IndexMap::<String, Vec<String>>::new());
        let mut it = v.peekable();
        const SEM_VALOR: &[&str] = &["--full", "--json", "--sim", "--todos", "--todos-projetos", "--all", "--confirmo", "--dry-run", "--sem-politica", "--incluir-referencias"];
        while let Some(a) = it.next() {
            if SEM_VALOR.contains(&a.as_str()) {
                op.entry(a).or_default();
            } else if a.starts_with("--") {
                op.entry(a).or_default().push(it.next().unwrap_or_default());
            } else {
                pos.push(a);
            }
        }
        Args { pos, op }
    }
    fn tem(&self, n: &str) -> bool {
        self.op.contains_key(n)
    }
    fn val(&self, n: &str) -> Option<&str> {
        self.op.get(n).and_then(|v| v.last()).map(String::as_str)
    }
    /// Opção repetível (`--tambem`, `--etiqueta`).
    fn varios(&self, n: &str) -> Vec<String> {
        self.op.get(n).cloned().unwrap_or_default()
    }
    fn p(&self, i: usize, nome: &str) -> Result<&str, String> {
        self.pos.get(i).map(String::as_str).ok_or_else(|| format!("falta {nome}\n{AJUDA}"))
    }
}

fn s<T>(r: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

fn json_bonito(v: &Value) -> String {
    let mut buf = Vec::new();
    let f = serde_json::ser::PrettyFormatter::with_indent(b" ");
    serde::Serialize::serialize(v, &mut serde_json::Serializer::with_formatter(&mut buf, f)).unwrap();
    String::from_utf8(buf).unwrap()
}

/// Texto de projeto restrito só sai quando se está na pasta dele (ou o dono pede `--sem-politica`).
fn liberar(c: &rusqlite::Connection, projeto: &str, cwd: &std::path::Path, a: &Args) -> Result<(), String> {
    if a.tem("--sem-politica") || s(busca::detectar_projeto(c, cwd))?.as_deref() == Some(projeto) {
        return Ok(());
    }
    let restrito: bool = s(c.query_row("select exists(select 1 from notes where project=?1 and policy!='completo')", [projeto], |r| r.get(0)))?;
    if restrito {
        return Err(format!("`{projeto}` é um vault restrito: rode na pasta dele (ou, se for você, acrescente --sem-politica)"));
    }
    Ok(())
}

/// `search` e `recall`: sincroniza o índice, busca e registra o uso, como o `xmem.py`.
/// Quem vê o corpo de vault restrito é decidido só pela pasta atual; `--project-atual` só muda o que o `recall` exclui.
fn buscar(amb: &indice::Ambiente, a: &Args, cwd: &Path, recall: bool) -> Result<(), String> {
    let consulta = a.p(1, "a consulta")?;
    let (c, _) = s(indice::indexar(amb, false))?;
    let dentro = s(busca::detectar_projeto(&c, cwd))?;
    let atual = a.val("--project-atual").map(String::from).or_else(|| dentro.clone());
    let sem = a.tem("--sem-politica");
    let f = busca::Filtro {
        projeto: if recall { None } else { a.val("--project").map(String::from) },
        menos_projeto: if recall && !a.tem("--todos-projetos") { atual.clone() } else { a.val("--exclude-project").map(String::from) },
        tipo: a.val("--tipo").map(String::from),
        desde: a.val("--since").map(busca::desde),
        com_inativas: a.tem("--all"),
        kinds: a.val("--kind").map(|k| k.split(',').map(String::from).collect()),
        ..Default::default()
    };
    let k = a.val("--limit").and_then(|v| v.parse().ok()).unwrap_or(if recall { 6 } else { 8 });
    let extras = a.varios("--tambem");
    let consultas: Vec<String> = std::iter::once(consulta.to_string()).chain(extras.iter().cloned()).collect();
    let hits = s(busca::hibrida_multi(&c, &consultas, k, &f))?;
    let ids: Vec<Value> = hits.iter().map(|h| json!(h.row.id)).collect();
    sessao::registrar_uso_topo(amb, if recall { "recall" } else { "search" }, atual.as_deref().unwrap_or(""), &ids, hits.first().map(|h| h.score));
    if a.tem("--json") {
        let v: Vec<Value> = hits.iter().map(|h| json!({"ref": busca::referencia(&h.row), "title": h.row.title, "score": h.score, "project": h.row.project,
            "tipo": h.row.tipo, "data": h.row.data, "path": h.row.path, "restrito": busca::visivel(&h.row, dentro.as_deref(), sem) != "completo"})).collect();
        println!("{}", json_bonito(&Value::Array(v)));
        return Ok(());
    }
    if hits.is_empty() {
        println!("{}", if a.tem("--all") { "(nenhum resultado)" } else { "(nenhum resultado ativo; use --all para incluir notas substituídas)" });
        return Ok(());
    }
    let titulo = if recall { "Resultados em outros projetos" } else { "Resultados" };
    let mais = if extras.is_empty() { String::new() } else { format!(" (+ {} reformulação(ões), fundidas por RRF)", extras.len()) };
    println!("## {titulo} para: {consulta}{mais}  (projeto atual: {})\n", atual.as_deref().unwrap_or("nenhum"));
    for (i, h) in hits.iter().enumerate() {
        println!("{}", busca::formatar(h, h.consulta.as_deref().unwrap_or(consulta), dentro.as_deref(), sem, a.tem("--full"), i + 1));
    }
    println!("\nAbra a nota completa com Read no caminho: `xmem.py search ... --json` mostra o `path`.");
    if recall {
        println!("Antes de aplicar: confirme que o contexto é o mesmo (stack, versão, restrição) e NÃO copie trechos de 🔒 para arquivos versionados ou públicos.");
    }
    Ok(())
}

fn rodar() -> Result<(), String> {
    let a = Args::novo(std::env::args().skip(1));
    let amb = indice::Ambiente::do_sistema();
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let cmd = a.pos.first().map(String::as_str).unwrap_or("");
    if cmd.is_empty() {
        println!("{AJUDA}");
        return Ok(());
    }
    if cmd == "index" {
        let (_, r) = s(indice::indexar(&amb, a.tem("--full")))?;
        println!("xmem: {} notas, {} trechos, {} projetos ({} reindexadas, {} removidas) -> {}", r.notas, r.trechos, r.projetos, r.reindexadas, r.removidas, amb.banco.display());
        for (v, n) in r.colisoes {
            println!("xmem: ⚠ dois vaults na mesma pasta-mãe; {} entrou como projeto `{n}`.", v.display());
        }
        return Ok(());
    }
    // hooks e `proximo`: não sincronizam o índice, e os hooks nunca falham alto
    let onde = a.val("--cwd").map(PathBuf::from).unwrap_or_else(|| cwd.clone());
    match cmd {
        "check" => {
            if let Some(nota) = a.val("--nota") {
                let (erros, avisos) = checagem::validar_nota(Path::new(nota));
                erros.iter().for_each(|e| println!("ERRO: {e}"));
                avisos.iter().for_each(|x| println!("AVISO: {x}"));
                if erros.is_empty() && avisos.is_empty() {
                    println!("ok");
                }
                if !erros.is_empty() {
                    std::process::exit(1);
                }
                return Ok(());
            }
            let uso = "uso: cemv check <vault> [--json] | cemv check --nota <arquivo.md>";
            let vault = a.pos.get(1).map(PathBuf::from).filter(|v| v.is_dir()).ok_or(uso)?;
            let r = checagem::checar(&amb, &vault)?;
            println!("{}", if a.tem("--json") { json_bonito(&r) } else { checagem::texto(&r) });
            if !r["estado_rascunho_antigo"].is_null() {
                std::process::exit(1);
            }
            return Ok(());
        }
        "hook-edicao" => {
            let mut entrada = String::new();
            if std::io::stdin().read_to_string(&mut entrada).is_ok() {
                if let Some(saida) = sessao::hook_edicao(&amb, &entrada, &cwd) {
                    println!("{saida}");
                }
            }
            return Ok(());
        }
        "session-end" => {
            sessao::fim_de_sessao(&amb, &onde);
            return Ok(());
        }
        "proximo" => {
            let papel = a.p(1, "o papel (decisoes, features, rfcs, postmortems)")?;
            println!("{}", sessao::proximo(&amb, papel, a.val("--vault").map(Path::new), &onde)?);
            return Ok(());
        }
        "hook-context" => {
            let Some(c) = indice::conectar_leitura(&amb) else { return Ok(()) };
            let max = a.val("--max-chars").and_then(|v| v.parse().ok()).unwrap_or(1500);
            if let Some(texto) = sessao::contexto(&amb, &c, &onde, max)? {
                if a.tem("--json") {
                    println!("{}", sessao::saida_de_hook("SessionStart", &texto));
                } else {
                    println!("{texto}");
                }
            }
            return Ok(());
        }
        _ => {}
    }
    if cmd == "search" || cmd == "recall" {
        return buscar(&amb, &a, &cwd, cmd == "recall");
    }
    // como o `xmem.py`, estes sincronizam o índice antes de consultar
    if ["digest", "related", "insights", "absorb-check"].contains(&cmd) {
        let (c, _) = s(indice::indexar(&amb, false))?;
        let atual = s(busca::detectar_projeto(&c, &cwd))?;
        let quem = consultas::Quem { atual: atual.as_deref(), sem_politica: a.tem("--sem-politica") };
        let saida = match cmd {
            "digest" => {
                let k = a.val("--k").and_then(|v| v.parse().ok()).unwrap_or(8);
                let saltos = a.val("--hops").and_then(|v| v.parse().ok()).unwrap_or(1);
                consultas::digest(&amb, &c, a.p(1, "o tema")?, a.val("--project"), k, saltos, quem)?
            }
            "related" => consultas::relacionadas(&c, a.p(1, "a nota")?)?,
            "insights" => {
                let parado = a.val("--stale").and_then(|v| v.parse().ok()).unwrap_or(sessao::PARADO_DIAS);
                let d = consultas::insights(&amb, &c, a.val("--period").unwrap_or("30d"), parado, quem)?;
                if a.tem("--json") { json_bonito(&d) } else { consultas::insights_texto(&d) }
            }
            _ => {
                let texto = match a.val("--file") {
                    Some(f) => s(std::fs::read_to_string(f))?,
                    None => a.pos.get(1).cloned().unwrap_or_default(),
                };
                consultas::absorver(&c, &texto, a.val("--project"), quem)?
            }
        };
        println!("{saida}");
        return Ok(());
    }
    let c = s(indice::conectar(&amb))?;
    match cmd {
        "mapa" => {
            let destino = a.pos.get(1).map(PathBuf::from).unwrap_or_else(|| amb.dado("mapa"));
            let r = mapa::exportar(&c, &destino)?;
            println!("{} notas de {} projetos, {} ligações ({} entre projetos) -> {}", r.notas, r.projetos, r.ligacoes, r.entre_projetos, destino.display());
        }
        "painel" => {
            let onde = a.val("--cwd").map(PathBuf::from);
            let projeto = a.pos.get(1).cloned().or(s(busca::detectar_projeto(&c, onde.as_deref().unwrap_or(&cwd)))?)
                .ok_or("painel: não sei qual é o projeto (rode na pasta dele ou passe o nome)")?;
            liberar(&c, &projeto, onde.as_deref().unwrap_or(&cwd), &a)?;
            let d = painel::dados(&amb, &c, &projeto, onde.as_deref())?;
            println!("{}", if a.tem("--json") { json_bonito(&d) } else { painel::texto(&d) });
        }
        "reconcile" => {
            let proj = a.p(1, "o projeto")?;
            let vault = quadro::vault_de(&c, proj).ok_or_else(|| format!("reconcile: projeto desconhecido: {proj}"))?;
            liberar(&c, proj, &cwd, &a)?;
            let todos = repos::ler(&vault);
            let validos: Vec<&repos::Repo> = todos.iter().filter(|r| r.valido).collect();
            let usar: Vec<&repos::Repo> = validos.iter().copied().filter(|r| r.papel == "ativo" || a.tem("--incluir-referencias")).collect();
            let props = conciliar::propor(&amb, &c, proj, &usar, a.val("--desde"))?;
            let inex = conciliar::hashes_inexistentes(&c, proj, &validos)?;
            println!("{}", json_bonito(&json!({"propostas": props, "hashes_inexistentes": inex.iter().map(|(h, n)| json!({"hash": h, "nota": n})).collect::<Vec<_>>()})));
        }
        "board" => {
            let sub = a.p(1, "o subcomando do quadro")?;
            let atual = a.val("--project-atual").map(String::from).unwrap_or_else(|| quadro::projeto_atual(&c, &cwd));
            let atual = (!a.tem("--sem-politica")).then_some(atual.as_str());
            match sub {
                "show" | "ready" => {
                    let cards = quadro::montar(&amb, &c, a.val("--project"), atual, false)?;
                    if sub == "ready" {
                        let sel = quadro::prontos(&cards);
                        for k in &sel {
                            println!("{}", quadro::formatar(k));
                        }
                        println!("\n{} cartão(ões) pronto(s) para começar (em A fazer e sem bloqueio aberto).", sel.len());
                        return Ok(());
                    }
                    let quer: Option<Vec<&str>> = a.val("--status").map(|v| v.split(',').map(str::trim).collect());
                    for (chave, rotulo) in quadro::COLUNAS {
                        let grupo: Vec<_> = cards.iter().filter(|k| quadro::s(k, "status") == *chave)
                            .filter(|_| quer.as_ref().map_or(a.tem("--todos") || !["feito", "descartado"].contains(chave), |q| q.contains(chave))).collect();
                        if !grupo.is_empty() {
                            println!("\n## {rotulo} ({})", grupo.len());
                            grupo.iter().for_each(|k| println!("{}", quadro::formatar(k)));
                        }
                    }
                }
                "move" => {
                    let (proj, id, col) = (a.p(2, "o projeto")?, a.p(3, "o id")?, a.p(4, "a coluna")?);
                    if !quadro::COLUNAS.iter().any(|x| x.0 == col) {
                        return Err(format!("coluna inválida: {col}"));
                    }
                    let cards = quadro::montar(&amb, &c, Some(proj), None, false)?;
                    let k = quadro::achar_cartao(&cards, id)?;
                    let m = quadro::mudanca(k, col, quadro::campos_ao_mover(k, col));
                    let op = quadro::Opcoes { confirmo: a.tem("--confirmo"), simular: a.tem("--dry-run"), ..Default::default() };
                    let g = quadro::aplicar(&amb, &c, proj, &[m], &op)?;
                    println!("{}1 cartão(ões) -> {}", if op.simular { "[simulação] " } else { "" }, g.path.display());
                    g.efeitos.iter().for_each(|e| println!("  {e}"));
                }
                "propose" => {
                    let proj = a.p(2, "o projeto")?;
                    liberar(&c, proj, &cwd, &a)?;
                    let dias = a.val("--dias").and_then(|v| v.parse().ok()).unwrap_or(quadro::PROPOR_DIAS);
                    let cand = quadro::propor(&amb, &c, proj, dias, quadro::PROPOR_MAX)?;
                    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
                    if a.tem("--json") {
                        let pergunta = if cand.is_empty() { "" } else { quadro::PERGUNTA };
                        println!("{}", json!({"projeto": proj, "modo": quadro::modo(&c, proj), "candidatas": cand, "pergunta": pergunta}));
                    } else if cand.is_empty() {
                        println!("Nenhuma candidata nova para o quadro.");
                    } else {
                        for (i, x) in cand.iter().enumerate() {
                            println!("{}. {}  ({})", i + 1, t(&x["titulo"]).chars().take(110).collect::<String>(), t(&x["origem"]));
                        }
                        println!("{} (só depois do sim: `board add`)", quadro::PERGUNTA);
                    }
                }
                _ => return Err(format!("`board {sub}` ainda não foi portado; use `xmem.py board {sub}`")),
            }
        }
        "spec" => {
            let sub = a.p(1, "o subcomando de spec")?;
            let vault = a.val("--vault").map(PathBuf::from).or_else(|| busca::detectar_projeto(&c, &cwd).ok().flatten().and_then(|p| quadro::vault_de(&c, &p)))
                .ok_or("não achei o vault (passe --vault ou rode na pasta do projeto)")?;
            match sub {
                "status" => {
                    let sit = specs::situacao(&amb, &vault, None);
                    if a.tem("--json") {
                        println!("{}", json_bonito(&Value::Array(sit)));
                    } else {
                        for x in sit {
                            println!("{}", x["titulo"].as_str().unwrap_or(""));
                            for cr in x["criterios"].as_array().into_iter().flatten() {
                                println!("  {} {} — {}", cr["ca"].as_str().unwrap_or(""), cr["situacao"].as_str().unwrap_or(""), cr["criterio"].as_str().unwrap_or(""));
                            }
                        }
                    }
                }
                "verificar" => {
                    let alvo = a.val("--spec").ok_or("falta --spec")?;
                    let spec = specs::achar(&vault, alvo).ok_or_else(|| format!("spec não encontrada: {alvo}"))?;
                    let t = a.val("--timeout").and_then(|v| v.parse().ok()).unwrap_or(specs::TIMEOUT_PADRAO);
                    let out = specs::verificar(&amb, &vault, &spec, a.val("--ca"), a.tem("--sim"), true, t, &mut |ca, l| eprintln!("{ca}| {l}"))?;
                    println!("{}", json_bonito(&Value::Array(out)));
                }
                "aprovar" => {
                    specs::aprovar(&amb, &vault, a.val("--comando").ok_or("falta --comando")?)?;
                    println!("aprovado");
                }
                _ => return Err(format!("`spec {sub}` ainda não foi portado; use `xmem.py spec {sub}`")),
            }
        }
        _ => return Err(format!("`{cmd}` ainda não foi portado; use `xmem.py {cmd}`\n{AJUDA}")),
    }
    Ok(())
}

fn main() {
    if let Err(e) = rodar() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
