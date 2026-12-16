//! O comando `cemv`, como biblioteca: o binário `cemv` e o app (`opensidian cemv <comando>`) chamam a mesma `principal`.

use crate::args::Args;
use crate::cli::{json_bonito, liberar};
use crate::{guard, orcamento, avaliar, detectar, modelos, preparar, cli_auto, cli_memoria, cli_quadro, cli_reconcile, cli_specs, busca, checagem, consultas, indice, mapa, painel, sessao};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

const AJUDA: &str = "cemv (no binário do app, sem argumentos abre a janela)
  index [--full] | search <consulta> [--project P] | recall <problema> [--todos-projetos]
  mapa [pasta]   (grafo entre projetos: só títulos e ligações)
  painel [projeto] [--json] | reconcile <projeto> [--json] [--aplicar A --sim]
  status | vaults | uso | continuidade [projeto] | precedentes <tema> | patterns | dups | graph [--layout --tarefas]
  global-init [--path P] | session-close [projeto] | auto rascunho-devtrack|rascunho-estado|avisos|semanal|migrar-dados|migrar <vault>
  prevenir <tema> [--risco baixo|medio|alto] [--tarefa ajuste|feature|arquitetura] [--stack N --versao V --condicao P] [--padrao ID --excecao MOTIVO --sim]
  aprendizado <spec> <CA> <texto> [--sim] [--json]
  duplicatas [--min 0.75] [--limit 20] [--json] (notas e soluções locais)
  assistente codex|claude|neutro contexto <pergunta> [--orcamento N] [--json|--markdown]
  assistente codex|claude|neutro linha <nota> [--em AAAA-MM-DD] [--json|--markdown]
  contexto <pergunta> [--orcamento N] [--limit K] [--json] (trechos citados, omissões e suficiência)
  contradicoes [--json] (decisões em conflito no projeto atual)
  obsoletos [--json] (o que pede revisão, com a evidência)
  consolidar <principal> <redundante> [--revisao HASH --motivo M --sim] | consolidar desfazer <id> --sim
  versao registrar <nota> --motivo M [--evidencia E] | versao substituir <antiga> <nova> --motivo M | versao historico <nota>
  versao desfazer <id> | versao esquecer <nota> --confirmo (escritas exigem --sim, sem ele sai a prévia)
  solucao registrar --titulo T --sintoma S --causa C --correcao X --restricoes R --stack N --versao V --condicao P [--descartada D --motivo M]
  solucao validar ID --evidencia E | solucao compartilhar ID --escopo privado|titulo|resumo [--resumo TEXTO] [--confirmo]
  solucao buscar <sintoma> | solucao ver ID [--stack N --versao V --condicao P] | solucao historico ID
  solucao aplicar ID --resultado sucesso|falha --evidencia E --stack N --versao V --condicao P [--motivo M] [--revisao-id HASH] [--confirmo]
  solucao padronizar ID --revisao TEXTO --confirmo (toda escrita exige --sim, sem ele sai a prévia)
  perfil <vault> [--definir essencial|estruturado|completo] [--ativar papel] [--sim] [--json]
    [--equipe N] [--integracoes N] [--crossmem nenhum|titulos|completo (novo)] [--risco baixo|medio|alto] [--tarefa ajuste|feature|arquitetura]
  regras [listar|candidatas] | regras adicionar|remover <texto> | trocar <antigo> <novo> | sincronizar (valem em todo projeto; gravar exige --sim)
  detectar [pasta] [--json] | modelos listar|preencher|conferir
  infer-manifest|gen-estado|add-frontmatter <vault> [--write] | build-index <vault> [--stdout]
  guard --staged|--tree|--range A..B|--pre-push|--historico|--instalar-hook | orcamento [--json] [--raiz D]
  board show|summary|ready|proposals|semana|agenda|revisao [--project P] [--json]
  board move <projeto> <id> <coluna> | add <projeto> <título> | discard <projeto> [id...] | plan|prazo|verificar <projeto> <id>
  hook-context [--json] [--cwd D] | session-end [--cwd D] | hook-edicao (lê o JSON do hook) | proximo <papel> [--vault V]
  digest <tema> [--project P] | related <nota> | insights [--period 30d] [--json] | absorb-check <texto> [--project P]
  check <vault> [--json] | check --nota <arquivo.md> | eval [--local ARQ.json] [--verbose]   (qualidade da busca contra casos seus)
  board propose <projeto> [--dias N] [--json]
  spec status|relatorio|sistema|verificar|aprovar [projeto] [--vault V] [--spec NNN] [--ca CA01] [--sim] | spec afetados <arquivo>";

fn s<T>(r: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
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
        leitor: dentro.clone(),
        sem_politica: sem,
        ..Default::default()
    };
    let k = a.val("--limit").and_then(|v| v.parse().ok()).unwrap_or(if recall { 6 } else { 8 });
    let extras = a.varios("--tambem");
    let consultas: Vec<String> = std::iter::once(consulta.to_string()).chain(extras.iter().cloned()).collect();
    let mut hits = s(busca::hibrida_multi(&c, &consultas, k, &f))?;
    let solucoes = if recall && !["--kind", "--since", "--project-atual"].iter().any(|k| a.tem(k))
        && a.val("--tipo").is_none_or(|t| t == "solucao") {
        crate::solucoes::recall(amb, cwd, a, &consultas, k)?
    } else { Vec::new() };
    hits.truncate(k.saturating_sub(solucoes.len()));
    let ids: Vec<Value> = hits.iter().map(|h| json!(h.row.id)).collect();
    sessao::registrar_uso_topo(amb, if recall { "recall" } else { "search" }, atual.as_deref().unwrap_or(""), &ids, hits.first().map(|h| h.score));
    if a.tem("--json") {
        let notas = hits.iter().map(|h| json!({"ref": busca::referencia(&h.row), "title": h.row.title, "score": h.score, "project": h.row.project,
            "tipo": h.row.tipo, "data": h.row.data, "path": h.row.path, "restrito": busca::visivel(&h.row, dentro.as_deref(), sem) != "completo"}));
        let resultados = solucoes.into_iter().chain(notas).take(k).collect();
        println!("{}", json_bonito(&Value::Array(resultados)));
        return Ok(());
    }
    if !solucoes.is_empty() {
        println!("## Soluções disponíveis\n{}", json_bonito(&Value::Array(solucoes)));
        if hits.is_empty() { return Ok(()); }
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
    println!("\nAbra a nota completa com Read no caminho: `cemv search ... --json` mostra o `path`.");
    if recall {
        println!("Antes de aplicar: confirme que o contexto é o mesmo (stack, versão, restrição) e NÃO copie trechos de 🔒 para arquivos versionados ou públicos.");
    }
    Ok(())
}

fn rodar(args: &[String]) -> Result<(), String> {
    let a = Args::novo(args.iter().cloned());
    let amb = indice::Ambiente::do_sistema();
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let cmd = a.pos.first().map(String::as_str).unwrap_or("");
    if cmd.is_empty() {
        println!("{AJUDA}");
        return Ok(());
    }
    // `--help` em qualquer comando mostra o uso e não executa nada (o leitor de argumentos ignora opção desconhecida)
    if cmd != "guard" && args.iter().skip(1).any(|x| x == "--help" || x == "-h") {
        println!("{AJUDA}");
        return Ok(());
    }
    if cmd == "assistente" { return crate::assistente::rodar(&amb, &cwd, &a); }
    if cmd == "index" {
        let (c, r) = s(indice::indexar(&amb, a.tem("--full")))?;
        // com modelo instalado, `index` adianta os vetores para a primeira busca não esperar
        let vetores = crate::vetores::sincronizar(&c).map_err(|e| format!("vetores: {e}"))?;
        if vetores > 0 {
            println!("xmem: {vetores} vetor(es) gerado(s)");
        }
        println!("xmem: {} notas, {} trechos, {} projetos ({} reindexadas, {} removidas) -> {}", r.notas, r.trechos, r.projetos, r.reindexadas, r.removidas, amb.banco.display());
        for (v, n) in r.colisoes {
            println!("xmem: ⚠ dois vaults na mesma pasta-mãe; {} entrou como projeto `{n}`.", v.display());
        }
        return Ok(());
    }
    if cmd == "guard" {
        // as opções são os próprios modos: vão cruas, sem o leitor de argumentos
        let crus: Vec<String> = args.iter().skip(1).cloned().collect();
        let codigo = guard::rodar(&amb, &crus, &cwd)?;
        if codigo != 0 {
            std::process::exit(codigo);
        }
        return Ok(());
    }
    if cmd == "eval" {
        return avaliar::rodar(&amb, &a);
    }
    if cmd == "orcamento" {
        return orcamento::rodar(&a, &cwd);
    }
    // Comandos que não sincronizam o índice geral.
    match cmd {
        "prevenir" | "aprendizado" => return crate::prevencao::rodar(&amb, &cwd, &a),
        "duplicatas" => return crate::duplicatas::rodar(&amb.home, &cwd, &a),
        "versao" | "consolidar" => return crate::versoes::rodar(&amb.home, &cwd, &a),
        "obsoletos" => return crate::obsoletos::rodar(&amb.home, &cwd, &a),
        "contradicoes" => return crate::contradicoes::rodar(&amb.home, &cwd, &a),
        "solucao" => return crate::solucoes::rodar(&amb, &a, &cwd),
        "perfil" => return crate::perfil::rodar(&amb, &a, &cwd),
        "regras" => return crate::regras::rodar(&amb, &a),
        "detectar" => return detectar::rodar(&a, &cwd),
        "modelos" => {
            let codigo = modelos::rodar(&a, &cwd)?;
            if codigo != 0 {
                std::process::exit(codigo);
            }
            return Ok(());
        }
        x if preparar::COMANDOS.contains(&x) => return preparar::rodar(&a, &cwd),
        _ => {}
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
        "spec" => {
            let codigo = cli_specs::rodar(&amb, &a, &cwd)?;
            if codigo != 0 {
                std::process::exit(codigo);
            }
            return Ok(());
        }
        "vaults" => {
            cli_memoria::vaults(&amb);
            return Ok(());
        }
        "auto" => return cli_auto::rodar(&amb, &a, &cwd),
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
    if cli_memoria::COMANDOS.contains(&cmd) {
        let (c, _) = s(indice::indexar(&amb, false))?;
        return cli_memoria::rodar(&amb, &c, &a, &cwd);
    }
    if cmd == "contexto" {
        return crate::contexto::rodar(&amb, &cwd, &a);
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
            "related" => consultas::relacionadas(&c, a.p(1, "a nota")?, quem)?,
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
            liberar(&c, &projeto, onde.as_deref().unwrap_or(&cwd), a.tem("--sem-politica"))?;
            let d = painel::dados(&amb, &c, &projeto, onde.as_deref())?;
            println!("{}", if a.tem("--json") { json_bonito(&d) } else { painel::texto(&d) });
        }
        "reconcile" => cli_reconcile::rodar(&amb, &c, &a, &cwd)?,
        "board" => cli_quadro::rodar(&amb, &c, &a, &cwd)?,
        _ => return Err(format!("comando desconhecido: `{cmd}`\n{AJUDA}")),
    }
    Ok(())
}

/// Roda um comando do `cemv` (`args` sem o nome do programa). Devolve o código de saída.
pub fn principal(args: &[String]) -> i32 {
    match rodar(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

/// Argumentos que vêm antes do comando quando o executável é o app (`opensidian cemv <comando>`): vazio no binário `cemv`.
pub fn prefixo_do_executavel() -> Vec<&'static str> {
    let nome = std::env::current_exe().ok().and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_default();
    if nome == "cemv" { vec![] } else { vec!["cemv"] }
}

/// O comando do `cemv` a partir de `argv` do processo (nome do programa incluído): `cemv <...>` ou `<app> cemv <...>`.
/// `None` quando é o app abrindo normalmente, sem comando.
pub fn argumentos_do_cemv(argv: &[String]) -> Option<Vec<String>> {
    let nome = std::path::Path::new(argv.first()?).file_stem()?.to_string_lossy().into_owned();
    if nome == "cemv" {
        // o app também se chama `cemv`: sem argumentos, ou com uma pasta (um vault para abrir), é o app, não um comando
        let primeiro = argv.get(1).map(String::as_str);
        let e_pasta = primeiro.is_some_and(|a| (a == "." || a.contains('/')) && std::path::Path::new(a).is_dir());
        if primeiro.is_none() || e_pasta {
            return None;
        }
        return Some(argv[1..].to_vec());
    }
    (argv.get(1).map(String::as_str) == Some("cemv")).then(|| argv[2..].to_vec())
}

#[cfg(test)]
mod testes {
    use super::argumentos_do_cemv;

    fn v(x: &[&str]) -> Vec<String> {
        x.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reconhece_o_comando_pelo_nome_ou_pelo_primeiro_argumento() {
        assert_eq!(argumentos_do_cemv(&v(&["/usr/bin/cemv", "board", "show"])), Some(v(&["board", "show"])));
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/opensidian", "cemv", "guard", "--staged"])), Some(v(&["guard", "--staged"])));
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/opensidian", "cemv"])), Some(v(&[])));
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/opensidian"])), None, "sem comando, o app abre normalmente");
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/cemv"])), None, "o app também se chama cemv: sem comando abre a janela");
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/cemv", "."])), None, "uma pasta é um vault para abrir");
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/cemv", "/pasta/que/nao/existe"])), Some(v(&["/pasta/que/nao/existe"])), "caminho inexistente não é vault");
        assert_eq!(argumentos_do_cemv(&v(&["/opt/app/opensidian", "/home/usuario/notas"])), None, "abrir um vault não é comando");
        assert_eq!(argumentos_do_cemv(&[]), None);
    }
}
