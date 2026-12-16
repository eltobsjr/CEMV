//! Contrato das telas: uma entrada (`chamar`) que devolve JSON. O app não tem regra própria.
//! O projeto ativo é o leitor, como a pasta atual na CLI: corpo restrito de outro projeto nunca sai daqui.
//! Toda escrita exige `sim`; sem ele volta a prévia. Nada é executado sem o texto exato confirmado.
use crate::args::Args;
use crate::indice::{self, Ambiente};
use crate::{busca, consultas::Quem, disco, nota, texto, vault};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

type R<T> = Result<T, String>;

const MAX_NOTA: u64 = 600_000;

fn erro(e: impl std::fmt::Display) -> String {
    e.to_string()
}

struct Projeto {
    nome: String,
    vault: PathBuf,
    crossmem: String,
    sens: String,
    perfil: Option<String>,
    politica: &'static str,
}

impl Projeto {
    fn pasta(&self) -> &Path {
        self.vault.parent().unwrap_or(&self.vault)
    }
}

fn projetos(amb: &Ambiente) -> Vec<Projeto> {
    let (mut usados, mut colisoes) = (HashMap::new(), Vec::new());
    indice::vaults(amb).into_iter().filter_map(|v| {
        let m = indice::ler_manifesto(&v).ok()?;
        let nome = if m.global { "global".into() } else { indice::nome_do_projeto(&v, &mut usados, &mut colisoes) };
        let politica = if m.crossmem == "nenhum" { "nenhum" } else { vault::politica(&m.sens, &m.crossmem) };
        Some(Projeto { nome, crossmem: m.crossmem, sens: m.sens, perfil: m.perfil, politica, vault: v })
    }).collect()
}

fn projeto(amb: &Ambiente, p: &Value) -> R<Projeto> {
    let nome = p["projeto"].as_str().filter(|n| !n.is_empty()).ok_or("escolha um projeto")?;
    projetos(amb).into_iter().find(|x| x.nome == nome).ok_or_else(|| "projeto desconhecido".into())
}

fn campo<'a>(p: &'a Value, k: &str) -> R<&'a str> {
    p[k].as_str().map(str::trim).filter(|x| !x.is_empty()).ok_or_else(|| format!("preencha: {k}"))
}

fn opcional<'a>(p: &'a Value, k: &str) -> Option<&'a str> {
    p[k].as_str().map(str::trim).filter(|x| !x.is_empty())
}

fn sim(p: &Value) -> bool {
    p["sim"] == true
}

fn args(v: Vec<String>) -> Args {
    Args::novo(v.into_iter())
}

/// Caminho de uma nota dentro do vault: relativo, `.md`, sem `..` nem link simbólico em nenhum nível.
fn caminho(v: &Path, rel: &str) -> R<PathBuf> {
    let r = Path::new(rel);
    let limpo = !rel.is_empty() && rel.ends_with(".md") && r.components().all(|c| matches!(c, Component::Normal(x) if x != ".cemv" && x != ".git"));
    if !limpo {
        return Err("caminho de nota inválido".into());
    }
    let mut atual = v.to_path_buf();
    for c in r.components() {
        atual.push(c);
        if atual.is_symlink() {
            return Err("link simbólico não é permitido".into());
        }
    }
    Ok(atual)
}

fn ler_texto(p: &Path) -> R<String> {
    if fs::metadata(p).map_err(erro)?.len() > MAX_NOTA {
        return Err("nota grande demais para abrir aqui".into());
    }
    nota::ler_arquivo(p).map_err(erro)
}

fn resumo_nota(pr: &Projeto, papeis: &indexmap::IndexMap<String, String>, p: &Path) -> Option<(Value, String)> {
    if p.is_symlink() || !p.is_file() {
        return None;
    }
    let rel = p.strip_prefix(&pr.vault).ok()?.to_string_lossy().into_owned();
    let raw = ler_texto(p).ok()?;
    let (fm, corpo) = nota::ler(&raw);
    let titulo = corpo.lines().find_map(|l| l.strip_prefix("# ")).map(str::trim).map(String::from)
        .unwrap_or_else(|| p.file_stem().unwrap_or_default().to_string_lossy().into_owned());
    let g = |k: &str| fm.get(k).map(|v| v.plano()).unwrap_or_default();
    let mut data: String = ["data", "atualizado", "date"].iter().map(|k| g(k)).find(|x| !x.is_empty()).unwrap_or_default().chars().take(10).collect();
    if data.is_empty() {
        data = fs::metadata(p).and_then(|m| m.modified()).map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%Y-%m-%d").to_string()).unwrap_or_default();
    }
    let tipo = indice::tipo_por_caminho(&rel, papeis);
    Some((json!({"rel": rel, "titulo": titulo, "tipo": tipo, "data": data, "status": g("status")}), corpo.to_string()))
}

fn notas_do_projeto(pr: &Projeto) -> Vec<(Value, String)> {
    let papeis = indice::papeis(&pr.vault);
    let mut v: Vec<_> = vault::arquivos_md(&pr.vault).iter().filter_map(|p| resumo_nota(pr, &papeis, p)).collect();
    v.sort_by(|a, b| b.0["data"].as_str().cmp(&a.0["data"].as_str()).then(a.0["rel"].as_str().cmp(&b.0["rel"].as_str())));
    v
}

fn links(corpo: &str) -> Vec<String> {
    let re = regex::Regex::new(r"\[\[([^\]\|#]+)").unwrap();
    re.captures_iter(corpo).map(|c| c[1].trim().trim_end_matches(".md").to_lowercase()).collect()
}

fn nome_base(rel: &str) -> String {
    rel.rsplit('/').next().unwrap_or(rel).trim_end_matches(".md").to_lowercase()
}

fn lista_projetos(amb: &Ambiente) -> Value {
    projetos(amb).iter().map(|p| {
        let estado = crate::painel::estado(&p.vault);
        json!({"nome": p.nome, "pasta": p.pasta(), "perfil": p.perfil.as_deref().unwrap_or("legado"), "crossmem": p.crossmem,
            "sensibilidade": p.sens, "politica": p.politica, "notas": vault::arquivos_md(&p.vault).len(),
            "atualizado": estado["atualizado"], "proximo": estado["proximo_passo"]})
    }).collect()
}

fn inicio(amb: &Ambiente, pr: &Projeto, c: &Connection) -> R<Value> {
    let indexado = pr.politica != "nenhum";
    let painel = if indexado { crate::painel::dados(amb, c, &pr.nome, None).ok() } else { None };
    let decisoes: Vec<Value> = notas_do_projeto(pr).into_iter().filter(|n| n.0["tipo"] == "decisao").take(4).map(|n| n.0).collect();
    let mut alertas = Vec::new();
    for s in crate::specs::situacao(amb, &pr.vault, None) {
        for cr in s["criterios"].as_array().into_iter().flatten().filter(|c| c["situacao"] == "reconferir") {
            alertas.push(json!({"tipo": "reconferir", "titulo": format!("{} precisa de nova prova", cr["ca"].as_str().unwrap_or("")),
                "detalhe": s["titulo"], "tela": "specs", "rel": s["rel"]}));
        }
    }
    let conflitos = crate::contradicoes::analisar(&pr.vault, chrono::Local::now().date_naive()).unwrap_or_default();
    for x in conflitos["conflitos"].as_array().into_iter().flatten().take(3) {
        alertas.push(json!({"tipo": "contradicao", "titulo": "Decisões em conflito",
            "detalhe": format!("{} × {}", x["a"]["titulo"].as_str().unwrap_or(""), x["b"]["titulo"].as_str().unwrap_or("")), "tela": "insights"}));
    }
    let velhos = crate::obsoletos::analisar(&pr.vault).unwrap_or_default();
    if let Some(x) = velhos.first() {
        alertas.push(json!({"tipo": "revisar", "titulo": format!("{} item(ns) pedem revisão", velhos.len()), "detalhe": x["detalhe"], "tela": "saude"}));
    }
    for s in crate::solucoes::listar(amb, &pr.vault).unwrap_or_default().into_iter().filter(|s| s["alerta"].is_string()).take(3) {
        alertas.push(json!({"tipo": "risco", "titulo": s["titulo"], "detalhe": s["alerta"], "tela": "biblioteca", "id": s["id"]}));
    }
    let estado = crate::painel::estado(&pr.vault);
    let agora = painel.as_ref().map(crate::painel::proxima_acao)
        .unwrap_or_else(|| json!({"texto": estado["proximo_passo"].as_str().unwrap_or("Nada registrado como próximo passo."), "pagina": "Notas"}));
    Ok(json!({"estado": estado, "agora": agora, "painel": painel, "decisoes": decisoes, "alertas": alertas, "indexado": indexado}))
}

fn grafo(amb: &Ambiente, pr: &Projeto, c: &Connection, p: &Value) -> R<Value> {
    let todos = p["todos"] == true;
    let o = crate::grafo::Opcoes { projeto: (!todos).then_some(pr.nome.as_str()), min_score: 0.2, layout: false, recalcular: false,
        tarefas: false, atual: Some(&pr.nome), sem_politica: false };
    let g = crate::grafo::grafo(amb, c, &o)?;
    let nos: Vec<Value> = g["nodes"].as_array().into_iter().flatten().map(|n| {
        let restrito = n["project"] != pr.nome.as_str() && n["policy"] != "completo";
        // de nota restrita saem só projeto e título: nem caminho, nem tipo, nem data
        json!({"id": n["id"], "titulo": n["title"], "projeto": n["project"], "grau": n["grau"], "restrito": restrito,
            "tipo": if restrito { json!("restrito") } else if n["tipo"].as_str().is_some_and(|t| !t.is_empty()) { n["tipo"].clone() } else { n["kind"].clone() },
            "rel": if restrito { Value::Null } else { n["rel"].clone() }, "inativa": !restrito && n["inactive"].as_i64() == Some(1)})
    }).collect();
    let arestas: Vec<Value> = g["edges"].as_array().into_iter().flatten()
        .map(|e| json!({"a": e["src"], "b": e["dst"], "tipo": e["type"], "sugerida": e["origin"] == "auto", "entre": e["cross"]})).collect();
    Ok(json!({"nos": nos, "arestas": arestas}))
}

/// Um nó por projeto; a ligação entre dois junta as ligações entre notas que o projeto ativo pode ver.
fn mapa(amb: &Ambiente, pr: &Projeto, c: &Connection) -> R<Value> {
    let o = crate::grafo::Opcoes { projeto: None, min_score: 0.2, layout: false, recalcular: false, tarefas: false,
        atual: Some(&pr.nome), sem_politica: false };
    let g = crate::grafo::grafo(amb, c, &o)?;
    let notas: std::collections::HashMap<i64, &Value> = g["nodes"].as_array().into_iter().flatten().map(|n| (n["id"].as_i64().unwrap_or(0), n)).collect();
    let texto = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut projetos = std::collections::BTreeMap::<String, (usize, bool)>::new();
    for n in notas.values() {
        let p = projetos.entry(texto(&n["project"])).or_default();
        p.0 += 1;
        p.1 |= n["project"] != pr.nome.as_str() && n["policy"] != "completo";
    }
    let mut pares = std::collections::BTreeMap::<(String, String), Vec<(bool, f64, Value, Value)>>::new();
    for e in g["edges"].as_array().into_iter().flatten().filter(|e| e["cross"] == true) {
        let (Some(a), Some(b)) = (notas.get(&e["src"].as_i64().unwrap_or(0)), notas.get(&e["dst"].as_i64().unwrap_or(0))) else { continue };
        let (a, b) = if texto(&a["project"]) <= texto(&b["project"]) { (a, b) } else { (b, a) };
        let nota = |n: &Value| json!({"projeto": n["project"], "titulo": n["title"], "rel": n["rel"]});
        pares.entry((texto(&a["project"]), texto(&b["project"]))).or_default()
            .push((e["origin"] != "auto", e["score"].as_f64().unwrap_or(0.0), nota(a), nota(b)));
    }
    let pares: Vec<Value> = pares.into_iter().map(|((a, b), mut l)| {
        l.sort_by(|x, y| y.0.cmp(&x.0).then(y.1.total_cmp(&x.1)));
        json!({"a": a, "b": b, "total": l.len(), "declaradas": l.iter().filter(|x| x.0).count(),
            "exemplos": l.iter().take(15).map(|x| json!({"de": x.2, "para": x.3, "declarada": x.0})).collect::<Vec<_>>()})
    }).collect();
    let projetos: Vec<Value> = projetos.into_iter().map(|(nome, (notas, fechado))| json!({"nome": nome, "notas": notas, "fechado": fechado})).collect();
    Ok(json!({"projetos": projetos, "pares": pares}))
}

fn perguntar(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let q = campo(p, "pergunta")?;
    let orcamento = p["orcamento"].as_u64().unwrap_or(1500).clamp(100, 8000);
    let a = args(vec!["contexto".into(), q.into(), format!("--orcamento={orcamento}")]);
    let mut r = crate::contexto::consultar(amb, pr.pasta(), &a)?;
    r["indexado"] = json!(pr.politica != "nenhum");
    r["semantica"] = json!(crate::vetores::config().is_some());
    Ok(r)
}

/// Fontes indexadas que moram fora do vault (`CLAUDE.md` e memória do assistente): só leitura.
fn fora_do_vault(amb: &Ambiente, pr: &Projeto, rel: &str) -> Option<PathBuf> {
    let arq = match rel.strip_prefix("memory/") {
        Some(f) if !f.contains('/') && !f.starts_with('.') => indice::pasta_memoria(amb, pr.pasta()).join(f),
        None if rel == "CLAUDE.md" => pr.pasta().join(rel),
        _ => return None,
    };
    (arq.is_file() && !arq.is_symlink()).then_some(arq)
}

/// Quem grava devolve o texto inteiro: arquivo que não é UTF-8 perderia bytes.
fn utf8(p: &Path) -> bool {
    fs::read(p).is_ok_and(|b| std::str::from_utf8(&b).is_ok())
}

fn nota_aberta(amb: &Ambiente, pr: &Projeto, rel: &str) -> R<Value> {
    let mut arq = caminho(&pr.vault, rel)?;
    let externa = if arq.exists() { None } else { fora_do_vault(amb, pr, rel) };
    let motivo = if let Some(x) = externa {
        arq = x;
        Some("Fica fora do vault: edite pelo programa que a mantém.")
    } else {
        (!utf8(&arq)).then_some("O arquivo não está em UTF-8: salvar aqui apagaria caracteres.")
    };
    let raw = ler_texto(&arq)?;
    let (fm, corpo) = nota::ler(&raw);
    let todas = notas_do_projeto(pr);
    let por_nome: HashMap<String, &Value> = todas.iter().map(|n| (nome_base(n.0["rel"].as_str().unwrap_or("")), &n.0)).collect();
    let cita: Vec<Value> = links(&raw).into_iter().collect::<std::collections::BTreeSet<_>>().iter()
        .map(|l| por_nome.get(&nome_base(l)).map_or_else(|| json!({"titulo": l, "rel": null}), |n| (*n).clone())).collect();
    let eu = nome_base(rel);
    let citada_por: Vec<Value> = todas.iter().filter(|n| n.0["rel"] != rel && links(&n.1).iter().any(|l| nome_base(l) == eu)).map(|n| n.0.clone()).collect();
    let meta: Vec<Value> = fm.iter().map(|(k, v)| json!([k, v.plano()])).collect();
    let historico = crate::versoes::eventos(&pr.vault).into_iter().filter(|e| e.to_string().contains(&format!("\"{rel}\""))).collect::<Vec<_>>();
    Ok(json!({"rel": rel, "texto": raw, "corpo": corpo, "revisao": crate::versoes::hash(&raw), "meta": meta,
        "cita": cita, "citada_por": citada_por, "historico": historico, "somente_leitura": motivo.is_some(), "motivo_leitura": motivo}))
}

/// Grava uma nota do projeto ativo. A revisão que a tela abriu precisa ser a atual (edição externa não se perde).
fn nota_salvar(pr: &Projeto, p: &Value) -> R<Value> {
    let rel = campo(p, "rel")?;
    let novo = p["texto"].as_str().ok_or("sem texto")?;
    if novo.len() as u64 > MAX_NOTA {
        return Err("nota grande demais".into());
    }
    let arq = caminho(&pr.vault, rel)?;
    let trava = fs::File::open(&pr.vault).map_err(erro)?;
    trava.lock().map_err(erro)?;
    let atual = ler_texto(&arq)?;
    if !utf8(&arq) {
        return Err("o arquivo não está em UTF-8: converta antes de editar aqui".into());
    }
    if opcional(p, "base") != Some(crate::versoes::hash(&atual).as_str()) {
        return Ok(json!({"conflito": true, "atual": atual, "revisao": crate::versoes::hash(&atual)}));
    }
    // a leitura troca o fim de linha por \n: quem usava \r\n continua usando
    let novo = novo.replace("\r\n", "\n");
    let windows = fs::read(&arq).map_err(erro)?.windows(2).any(|x| x == b"\r\n");
    let bruto = if windows { novo.replace('\n', "\r\n") } else { novo.clone() };
    disco::gravar_atomico(&arq, &bruto, disco::modo_de(&arq, 0o600)).map_err(erro)?;
    Ok(json!({"gravado": true, "revisao": crate::versoes::hash(&novo)}))
}

fn nota_nova(pr: &Projeto, p: &Value) -> R<Value> {
    let titulo = campo(p, "titulo")?;
    let pasta = opcional(p, "pasta").unwrap_or("").trim_matches('/');
    let nome: String = titulo.chars().map(|c| if "/\\:*?\"<>|#[]".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let nome = nome.split_whitespace().collect::<Vec<_>>().join(" ");
    let nome = nome.trim_start_matches(['.', ' ']).chars().take(80).collect::<String>();
    if nome.is_empty() {
        return Err("título inválido".into());
    }
    let rel = if pasta.is_empty() { format!("{nome}.md") } else { format!("{pasta}/{nome}.md") };
    let arq = caminho(&pr.vault, &rel)?;
    if arq.exists() {
        return Err("já existe uma nota com esse nome".into());
    }
    disco::criar_pasta(arq.parent().ok_or("caminho inválido")?).map_err(erro)?;
    disco::gravar_atomico(&arq, &format!("# {titulo}\n\n"), 0o600).map_err(erro)?;
    Ok(json!({"rel": rel}))
}

/// Abre a fonte citada (`projeto:caminho#Seção`). De outro projeto, só se a política for `completo`, e só leitura.
fn fonte(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let r = campo(p, "ref")?;
    let (nome, resto) = r.split_once(':').ok_or("referência inválida")?;
    let rel = resto.split('#').next().unwrap_or(resto);
    let rel = if rel.ends_with(".md") { rel.to_string() } else { format!("{rel}.md") };
    let alvo = projetos(amb).into_iter().find(|x| x.nome == nome).ok_or("fonte indisponível")?;
    if alvo.nome == pr.nome {
        return nota_aberta(amb, &alvo, &rel);
    }
    if alvo.politica != "completo" {
        return Err("conteúdo restrito: troque o projeto ativo para abri-lo".into());
    }
    let mut arq = caminho(&alvo.vault, &rel)?;
    if !arq.exists() {
        arq = fora_do_vault(amb, &alvo, &rel).unwrap_or(arq);
    }
    let raw = ler_texto(&arq)?;
    let (_, corpo) = nota::ler(&raw);
    Ok(json!({"rel": rel, "projeto": alvo.nome, "corpo": corpo, "somente_leitura": true}))
}

fn specs_dados(amb: &Ambiente, pr: &Projeto) -> Value {
    let specs: Vec<Value> = crate::specs::situacao(amb, &pr.vault, None).into_iter().map(|mut s| {
        if let Some(o) = s.as_object_mut() {
            o.remove("path");
        }
        s
    }).collect();
    json!({"specs": specs, "pasta": pr.pasta()})
}

fn spec_arquivo(pr: &Projeto, p: &Value) -> R<PathBuf> {
    let arq = caminho(&pr.vault, campo(p, "rel")?)?;
    crate::specs::listar(&pr.vault).into_iter().find(|x| x == &arq).ok_or_else(|| "spec não encontrada neste projeto".into())
}

/// Sem `comandos`, devolve o que precisa de aprovação. Para rodar, a tela devolve o texto exato de cada um.
fn spec_rodar(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let spec = spec_arquivo(pr, p)?;
    let ca = opcional(p, "ca");
    let pend = crate::specs_ui::pendencias(amb, &pr.vault, &spec, ca)?;
    let vistos: Vec<&str> = p["comandos"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let exatos: Vec<&str> = pend.iter().filter_map(|x| x["comando"].as_str()).collect();
    if !pend.is_empty() && vistos != exatos {
        return Ok(json!({"confirmar": pend, "pasta": pr.pasta()}));
    }
    let guardar = p["guardar"] == true && pend.iter().all(|x| x["pode_guardar"] == true);
    if guardar {
        for cmd in &exatos {
            crate::specs::aprovar(amb, &pr.vault, cmd)?;
        }
    }
    let mut log = Vec::new();
    let resultados = crate::specs::verificar(amb, &pr.vault, &spec, ca, !guardar && !pend.is_empty(), true, crate::specs::TIMEOUT_PADRAO, &mut |ca: &str, linha: &str| {
        if log.len() < 300 {
            log.push(format!("{ca}  {}", linha.trim_end()));
        }
    })?;
    Ok(json!({"resultados": resultados, "log": log}))
}

fn solucao(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    const CAMPOS: &[&str] = &["titulo", "sintoma", "causa", "correcao", "restricoes", "descartada", "motivo", "stack", "versao", "condicao",
        "resultado", "revisao-id", "evidencia", "escopo", "resumo", "revisao"];
    let cmd = campo(p, "acao")?;
    if !["registrar", "validar", "compartilhar", "buscar", "ver", "aplicar", "historico", "padronizar"].contains(&cmd) {
        return Err("ação desconhecida".into());
    }
    let mut v = vec!["solucao".into(), cmd.to_string()];
    if cmd != "registrar" {
        v.push(campo(p, "alvo")?.to_string());
    }
    for (k, valor) in p["campos"].as_object().into_iter().flatten() {
        let valor = valor.as_str().unwrap_or("").trim();
        if CAMPOS.contains(&k.as_str()) && !valor.is_empty() {
            v.push(format!("--{k}={valor}"));
        }
    }
    if p["confirmo"] == true {
        v.push("--confirmo".into());
    }
    if sim(p) {
        v.push("--sim".into());
    }
    crate::solucoes::executar(amb, &args(v), pr.pasta())
}

fn insights(pr: &Projeto) -> R<Value> {
    let hoje = chrono::Local::now().date_naive();
    let conflitos = crate::contradicoes::analisar(&pr.vault, hoje)?;
    let decisoes: Vec<Value> = notas_do_projeto(pr).into_iter().filter(|n| ["decisao", "rfc", "feature"].iter().any(|t| n.0["tipo"] == *t)).map(|n| n.0).collect();
    Ok(json!({"conflitos": conflitos["conflitos"], "legitimos": conflitos["descartados"], "analisadas": conflitos["decisoes"],
        "notas": decisoes, "eventos": crate::versoes::eventos(&pr.vault)}))
}

fn linha(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let mut v = vec!["assistente".into(), "neutro".into(), "linha".into(), campo(p, "rel")?.to_string()];
    if let Some(em) = opcional(p, "em") {
        v.push(format!("--em={em}"));
    }
    crate::assistente::executar(amb, pr.pasta(), &args(v))
}

fn prevenir(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let mut v = vec!["prevenir".into(), campo(p, "tema")?.to_string()];
    for k in ["risco", "tarefa", "stack", "versao", "condicao", "padrao", "excecao"] {
        if let Some(x) = opcional(p, k) {
            v.push(format!("--{k}={x}"));
        }
    }
    if sim(p) {
        v.push("--sim".into());
    }
    crate::prevencao::executar(amb, pr.pasta(), &args(v))
}

/// Aprendizado só nasce de critério com prova vigente (a regra é do motor).
fn aprendizado(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let mut v = vec!["aprendizado".into(), campo(p, "rel")?.to_string(), campo(p, "ca")?.to_string(), campo(p, "texto")?.to_string()];
    if sim(p) {
        v.push("--sim".into());
    }
    crate::prevencao::executar(amb, pr.pasta(), &args(v))
}

fn saude(amb: &Ambiente, pr: &Projeto, c: &Connection) -> R<Value> {
    let conta = |sql: &str| -> i64 { c.query_row(sql, [&pr.nome], |r| r.get(0)).unwrap_or(0) };
    Ok(json!({
        "indice": {"notas": conta("select count(*) from notes where project=?1"),
            "trechos": conta("select count(*) from chunks ch join notes n on n.id=ch.note_id where n.project=?1"),
            "vetores": conta("select count(*) from vetores v join chunks ch on ch.id=v.chunk_id join notes n on n.id=ch.note_id where n.project=?1"),
            "bytes": fs::metadata(&amb.banco).map(|m| m.len()).unwrap_or(0), "fora": pr.politica == "nenhum"},
        "duplicatas": crate::duplicatas::analisar(&pr.vault, 0.6, 20)?,
        "obsoletos": crate::obsoletos::analisar(&pr.vault)?,
        "eventos": crate::versoes::eventos(&pr.vault),
    }))
}

fn versao(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let acao = campo(p, "acao")?;
    let mut v: Vec<String> = match acao {
        "consolidar" => vec!["consolidar".into(), campo(p, "principal")?.into(), campo(p, "outra")?.into()],
        "desfazer" => vec!["versao".into(), "desfazer".into(), campo(p, "id")?.into()],
        "registrar" => vec!["versao".into(), "registrar".into(), campo(p, "nota")?.into()],
        "substituir" => vec!["versao".into(), "substituir".into(), campo(p, "antiga")?.into(), campo(p, "nova")?.into()],
        _ => return Err("ação desconhecida".into()),
    };
    for k in ["motivo", "evidencia", "revisao"] {
        if let Some(x) = opcional(p, k) {
            v.push(format!("--{k}={x}"));
        }
    }
    if sim(p) {
        v.push("--sim".into());
    }
    let r = crate::versoes::executar(&amb.home, pr.pasta(), &args(v))?;
    if sim(p) {
        indice::indexar(amb, false).map_err(erro)?;
    }
    Ok(r)
}

fn perfil(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let nome = pr.vault.file_name().ok_or("vault inválido")?.to_string_lossy().into_owned();
    let mut v = vec!["perfil".into(), nome];
    for k in ["definir", "ativar", "risco", "tarefa"] {
        if let Some(x) = opcional(p, k) {
            v.push(format!("--{k}={x}"));
        }
    }
    if sim(p) {
        v.push("--sim".into());
    }
    crate::perfil::executar(amb, &args(v), pr.pasta(), false)
}

/// Muda só a linha `crossmem:` do manifesto do projeto ativo, com prévia, cópia e reindexação (revogação na hora).
fn politica(amb: &Ambiente, pr: &Projeto, p: &Value) -> R<Value> {
    let novo = campo(p, "crossmem")?;
    if !["completo", "titulos", "nenhum"].contains(&novo) {
        return Err("política inválida".into());
    }
    let arq = pr.vault.join("_secondbrain.md");
    if arq.is_symlink() {
        return Err("manifesto não pode ser link".into());
    }
    let trava = fs::File::open(&pr.vault).map_err(erro)?;
    trava.lock().map_err(erro)?;
    let antes = ler_texto(&arq)?;
    let linhas: Vec<&str> = antes.lines().collect();
    let fim = linhas.iter().skip(1).position(|l| l.trim() == "---").map(|i| i + 1).filter(|_| linhas.first().is_some_and(|l| l.trim() == "---"))
        .ok_or("manifesto sem cabeçalho: edite o arquivo à mão")?;
    let mut saida: Vec<String> = linhas.iter().map(|l| l.to_string()).collect();
    match saida[..fim].iter().position(|l| l.starts_with("crossmem:")) {
        Some(i) => saida[i] = format!("crossmem: {novo}"),
        None => saida.insert(fim, format!("crossmem: {novo}")),
    }
    let depois = saida.join("\n") + "\n";
    let efetiva = if novo == "nenhum" { "nenhum" } else { vault::politica(&pr.sens, novo) };
    if sim(p) {
        let copia = amb.dado("backups");
        disco::copia(&arq, &copia, &format!("manifesto-{}-", pr.nome), ".md", 20).map_err(erro)?;
        disco::gravar_atomico(&arq, &depois, disco::modo_de(&arq, 0o600)).map_err(erro)?;
        indice::indexar(amb, false).map_err(erro)?;
    }
    Ok(json!({"antes": pr.politica, "depois": efetiva, "gravado": sim(p)}))
}

fn ajustes(amb: &Ambiente, pr: &Projeto) -> Value {
    let modelo = crate::vetores::config().map(|m| m.id());
    json!({"politica": pr.politica, "crossmem": pr.crossmem, "sensibilidade": pr.sens, "vault": pr.vault,
        "banco": amb.banco, "modelo": modelo, "vetores_compilado": cfg!(feature = "vetores"), "contrato": "cemv.v1",
        "versao": env!("CARGO_PKG_VERSION")})
}

/// Trechos do próprio projeto e dos outros, com a mesma regra da CLI (de restrita, só o título).
fn buscar(pr: &Projeto, c: &Connection, p: &Value) -> R<Value> {
    let q = campo(p, "q")?;
    let f = busca::Filtro { leitor: Some(pr.nome.clone()), com_inativas: true, ..Default::default() };
    let quem = Quem { atual: Some(&pr.nome), sem_politica: false };
    let itens: Vec<Value> = busca::hibrida(c, q, 20, &f).map_err(erro)?.iter().map(|h| {
        let r = &h.row;
        let restrito = busca::visivel(r, quem.atual, false) != "completo";
        json!({"titulo": r.title, "projeto": r.project, "restrito": restrito, "ref": if restrito { Value::Null } else { json!(busca::referencia(r)) },
            "trecho": if restrito { String::new() } else { texto::trecho(&r.text, q, 160) }})
    }).collect();
    Ok(json!({"itens": itens}))
}

/// Vaults ainda sem manifesto, com o manifesto que a migração proporia. Só lê: aplicar é `cemv auto migrar`.
fn legados(amb: &Ambiente) -> Value {
    fn desce(d: &Path, nivel: usize, out: &mut Vec<PathBuf>) {
        for x in fs::read_dir(d).into_iter().flatten().flatten().filter(|x| x.file_type().is_ok_and(|t| t.is_dir())) {
            let nome = x.file_name().to_string_lossy().into_owned();
            if nome.starts_with('.') || ["node_modules", "target", "build", "dist", "venv"].contains(&nome.as_str()) {
                continue;
            }
            if nome.ends_with("SecondBrain") {
                if !x.path().join("_secondbrain.md").exists() {
                    out.push(x.path());
                }
            } else if nivel < 5 {
                desce(&x.path(), nivel + 1, out);
            }
        }
    }
    let mut achados = Vec::new();
    desce(&amb.home, 0, &mut achados);
    achados.sort();
    achados.iter().map(|v| {
        let manifesto = crate::preparar::inferir_manifesto(v).unwrap_or_else(|e| format!("não foi possível inferir: {e}"));
        json!({"vault": v, "notas": vault::arquivos_md(v).len(), "manifesto": manifesto})
    }).collect()
}

pub fn chamar(amb: &Ambiente, op: &str, p: &Value) -> R<Value> {
    if op == "projetos" {
        return Ok(lista_projetos(amb));
    }
    if op == "boas_vindas" {
        return crate::boasvindas::dados(amb);
    }
    if op == "sem_cemv" {
        return crate::preparar_projeto::sem_cemv(amb);
    }
    if op == "preparar" {
        return crate::preparar_projeto::preparar(amb, p);
    }
    if op == "boas_vindas_concluir" {
        return crate::boasvindas::concluir(amb);
    }
    if op == "regras" {
        let mut r = crate::regras::estado(amb)?;
        r["candidatas"] = crate::regras::candidatas(amb, 30)?;
        return Ok(r);
    }
    if op == "regras_acao" {
        let t = |c: &str| p[c].as_str().unwrap_or("").to_string();
        return crate::regras::mudar(amb, &t("acao"), &t("texto"), &t("novo"), p["sim"] == true);
    }
    if op == "legados" {
        return Ok(legados(amb));
    }
    // o índice acompanha as fontes (e a política atual) antes de qualquer leitura
    if op == "reindexar" {
        let (c, r) = indice::indexar(amb, p["completo"] == true).map_err(erro)?;
        let vetores = crate::vetores::sincronizar(&c)?;
        return Ok(json!({"notas": r.notas, "trechos": r.trechos, "projetos": r.projetos, "vetores": vetores}));
    }
    let pr = projeto(amb, p)?;
    let indice = || indice::indexar(amb, false).map(|x| x.0).map_err(erro);
    match op {
        "inicio" => inicio(amb, &pr, &indice()?),
        "grafo" => grafo(amb, &pr, &indice()?, p),
        "mapa" => mapa(amb, &pr, &indice()?),
        "perguntar" => perguntar(amb, &pr, p),
        "buscar" => buscar(&pr, &indice()?, p),
        "fonte" => fonte(amb, &pr, p),
        "notas" => {
            let q = texto::sem_acento(&opcional(p, "q").unwrap_or("").to_lowercase());
            let itens: Vec<Value> = notas_do_projeto(&pr).into_iter().filter(|(n, corpo)| q.is_empty()
                || texto::sem_acento(&format!("{} {} {corpo}", n["titulo"], n["rel"]).to_lowercase()).contains(&q)).map(|x| x.0).collect();
            Ok(json!({"notas": itens}))
        }
        "retomar" => crate::retomar::executar(amb, &pr.nome, &pr.vault, pr.pasta(), p),
        "nota" => nota_aberta(amb, &pr, campo(p, "rel")?),
        "nota_salvar" => nota_salvar(&pr, p),
        "nota_nova" => nota_nova(&pr, p),
        "quadro" => {
            let c = indice()?;
            if pr.politica == "nenhum" {
                return Ok(json!({"desligado": true}));
            }
            crate::quadro_ui::dados_agora(amb, &c, Some(&pr.nome))
        }
        "quadro_acao" => {
            let mut m = p["mensagem"].clone();
            if !m.is_object() {
                return Err("ação inválida".into());
            }
            m["project"] = json!(pr.nome); // a tela não escolhe em qual projeto grava
            crate::quadro_ui::acao_agora(amb, &indice()?, &m, p["confirmo"] == true)
        }
        "specs" => Ok(specs_dados(amb, &pr)),
        "spec_rodar" => spec_rodar(amb, &pr, p),
        "solucoes" => Ok(json!({"solucoes": crate::solucoes::listar(amb, &pr.vault)?})),
        "solucao" => solucao(amb, &pr, p),
        "insights" => insights(&pr),
        "linha" => linha(amb, &pr, p),
        "prevenir" => prevenir(amb, &pr, p),
        "aprendizado" => aprendizado(amb, &pr, p),
        "saude" => saude(amb, &pr, &indice()?),
        "versao" => versao(amb, &pr, p),
        "perfil" => perfil(amb, &pr, p),
        "politica" => politica(amb, &pr, p),
        "ajustes" => Ok(ajustes(amb, &pr)),
        _ => Err("operação desconhecida".into()),
    }
}
