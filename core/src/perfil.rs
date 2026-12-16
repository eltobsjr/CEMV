//! Perfis definem a estrutura inicial. Papéis explícitos e arquivos existentes têm precedência.
use crate::{args::Args, cli::json_bonito, detectar, disco, indice::Ambiente, preparar, vault};
use indexmap::IndexMap;
use serde_json::json;
use std::{
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf},
};
use yaml_rust2::YamlLoader;

type R<T> = Result<T, String>;
pub const PERFIS: &[&str] = &["essencial", "estruturado", "completo"];
const BASE: &[(&str, &str)] = &[
    ("decisoes", "decisions/"),
    ("solucoes", "solucoes/"),
    ("features", "features/"),
];
const EXTRA: &[(&str, &str)] = &[
    ("contratos", "contratos/"),
    ("rfcs", "rfcs/"),
    ("evidencias", "evidencias/"),
    ("postmortems", "postmortems/"),
    ("devtrack", "devtrack/"),
    ("arquitetura", "arquitetura/"),
    ("releases", "releases/"),
    ("padroes", "padroes/"),
];
const NOVO: &str = "---\nschema: 2\nversionado: false\nsensibilidade: normal\ncrossmem: nenhum\nbackup: true\nhooks: false\nquadro: manual\npapeis:\n  estado: ESTADO.md\n---\n\n# Manifesto do projeto\n";
const ESTADO: &str = "---\ntipo: estado\n---\n\n# Estado\n\n## Objetivo\n\n## Agora\n\n## Próximo passo\n\n## Verificação\n";

fn erro(e: std::io::Error) -> String {
    e.to_string()
}

fn seguro(v: &Path, rel: &str) -> R<PathBuf> {
    let mut p = v.to_path_buf();
    if rel.is_empty() {
        return Err("caminho vazio".into());
    }
    for c in Path::new(rel).components() {
        let Component::Normal(nome) = c else {
            return Err(format!("caminho fora do vault: {rel}"));
        };
        if p.exists() && !p.is_dir() {
            return Err(format!("pasta ocupada por arquivo: {rel}"));
        }
        p.push(nome);
        if p.is_symlink() {
            return Err(format!("link simbólico recusado: {rel}"));
        }
    }
    Ok(p)
}

/// Mapeia também pastas de perfis anteriores após redução. Nunca cria pastas na leitura.
fn existentes(v: &Path, mapa: &mut IndexMap<String, String>) {
    let mut dirs: Vec<_> = fs::read_dir(v)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    dirs.sort();
    for &(papel, padrao) in BASE.iter().chain(EXTRA) {
        if mapa.contains_key(papel) {
            continue;
        }
        let aliases = preparar::APELIDOS
            .iter()
            .find(|x| x.0 == papel)
            .map_or(&[][..], |x| x.1);
        let nome = dirs
            .iter()
            .find(|s| {
                let n = s.to_lowercase();
                n == padrao.trim_end_matches('/')
                    || aliases.contains(&n.as_str())
                    || matches!(
                        (papel, n.as_str()),
                        ("features", "specs")
                            | ("solucoes", "soluções")
                            | ("evidencias", "evidências")
                            | ("postmortems", "incidentes")
                    )
            })
            .map(String::as_str)
            .or_else(|| {
                aliases
                    .iter()
                    .copied()
                    .find(|a| a.contains('/') && seguro(v, a).is_ok_and(|p| p.is_dir()))
            });
        if let Some(d) = nome {
            mapa.insert(papel.into(), format!("{d}/"));
        }
    }
}

fn declarados(fm: &str) -> R<IndexMap<String, String>> {
    let docs = YamlLoader::load_from_str(fm).map_err(|_| "YAML inválido no manifesto")?;
    if docs.len() != 1 || docs[0].as_hash().is_none() {
        return Err("manifesto inválido".into());
    }
    let doc = &docs[0];
    if !doc["schema"].is_badvalue() && doc["schema"].as_i64() != Some(2) {
        return Err("use a migração para schema 2".into());
    }
    if !doc["perfil"].is_badvalue() && !fm.lines().any(|l| l.starts_with("perfil:")) {
        return Err("use perfil em uma linha própria".into());
    }
    let mut mapa = IndexMap::new();
    if !doc["papeis"].is_badvalue() {
        for (k, v) in doc["papeis"].as_hash().ok_or("papeis deve ser um mapa")? {
            let papel = k.as_str().ok_or("papel inválido")?;
            let caminho = v.as_str().ok_or("caminho inválido")?;
            mapa.insert(papel.into(), caminho.into());
        }
    }
    Ok(mapa)
}

pub(crate) fn mapeados(v: &Path, fm: &str) -> R<IndexMap<String, String>> {
    let mut mapa = declarados(fm)?;
    existentes(v, &mut mapa);
    mapa.retain(|_, rel| seguro(v, rel).is_ok());
    Ok(mapa)
}

// Modifica somente o valor escalar, preservando inclusive CRLF e o corpo da nota.
fn editar(texto: &str, alvo: &str) -> R<(String, IndexMap<String, String>)> {
    let nl = if texto.starts_with("---\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let inicio = 3 + nl.len();
    let mut linhas = texto.split_inclusive('\n');
    if !texto.starts_with(&format!("---{nl}")) {
        return Err("manifesto sem frontmatter".into());
    }
    linhas.next();
    let mut fim = inicio;
    let mut campo = None;
    for l in linhas {
        if l.trim_end() == "---" {
            break;
        }
        if l.starts_with("perfil:") && campo.replace((fim, l)).is_some() {
            return Err("perfil duplicado".into());
        }
        fim += l.len();
    }
    if fim >= texto.len() {
        return Err("frontmatter incompleto".into());
    }
    let mapa = declarados(&texto[inicio..fim])?;
    let lido = vault::manifesto(texto);
    if campo.is_some() && lido.perfil.is_none() {
        return Err("perfil inválido no manifesto".into());
    }
    if alvo == "legado" || lido.perfil.as_deref() == Some(alvo) {
        return Ok((texto.into(), mapa));
    }
    let mut novo = texto.to_owned();
    if let Some((pos, l)) = campo {
        let fim_valor = l.split('#').next().unwrap().trim_end().len();
        novo.replace_range(pos..pos + fim_valor, &format!("perfil: {alvo}"));
    } else {
        novo.insert_str(fim, &format!("perfil: {alvo}{nl}"));
    }
    Ok((novo, mapa))
}

fn criar(p: &Path, conteudo: &str) -> R<()> {
    disco::criar_pasta(p.parent().unwrap()).map_err(erro)?;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(p)
        .map_err(erro)?;
    f.write_all(conteudo.as_bytes()).map_err(erro)?;
    f.sync_all().map_err(erro)
}

struct Recomendacao {
    sugerido: &'static str,
    motivos: Vec<&'static str>,
    spec: &'static str,
    prova: &'static str,
}

fn recomendar(a: &Args, projeto: &Path) -> R<Recomendacao> {
    let equipe = a.num("--equipe", 1u32)?;
    let integracoes = a.num("--integracoes", 0u32)?;
    let risco = a.val("--risco").unwrap_or("baixo");
    let tarefa = a.val("--tarefa").unwrap_or("ajuste");
    if equipe == 0
        || !["baixo", "medio", "alto"].contains(&risco)
        || !["ajuste", "feature", "arquitetura"].contains(&tarefa)
    {
        return Err("equipe, risco ou tarefa inválidos. Consulte cemv perfil --help".into());
    }
    let sinais = detectar::detectar(projeto);
    let mut motivos = Vec::new();
    let mut nivel = 0;
    for (condicao, peso, nome) in [
        (
            matches!(
                sinais["tipo_sugerido"].as_str(),
                Some("web-banco" | "mobile")
            ),
            1,
            "aplicação web ou mobile",
        ),
        (equipe > 1, if equipe >= 6 { 2 } else { 1 }, "equipe"),
        (
            integracoes > 0,
            if integracoes >= 2 { 2 } else { 1 },
            "integrações",
        ),
        (sinais["monorepo"] == true, 2, "monorepo"),
        (
            risco != "baixo",
            if risco == "alto" { 2 } else { 1 },
            "risco",
        ),
    ] {
        if condicao {
            nivel = nivel.max(peso);
            motivos.push(nome)
        }
    }
    if motivos.is_empty() {
        motivos.push("sem sinais de complexidade informados ou detectados")
    }
    let sugerido = PERFIS[nivel];
    let (spec, prova) = tamanho(risco, tarefa);
    Ok(Recomendacao {
        sugerido,
        motivos,
        spec,
        prova,
    })
}

pub fn rodar(amb: &Ambiente, a: &Args, cwd: &Path) -> R<()> {
    executar(amb, a, cwd, true).map(drop)
}

pub(crate) fn executar(amb: &Ambiente, a: &Args, cwd: &Path, mostrar: bool) -> R<serde_json::Value> {
    a.validar_opcoes(&[
        "--sim",
        "--json",
        "--equipe",
        "--integracoes",
        "--risco",
        "--tarefa",
        "--definir",
        "--ativar",
        "--crossmem",
    ])?;
    if a.pos.len() != 2 {
        return Err("uso: cemv perfil <vault> [--definir perfil] [--sim]".into());
    }
    let v = cwd.join(&a.pos[1]);
    if v.is_symlink()
        || (v.exists() && !v.is_dir())
        || !v
            .file_name()
            .is_some_and(|s| s.to_string_lossy().ends_with("SecondBrain"))
    {
        return Err("indique uma pasta de vault *SecondBrain sem link simbólico".into());
    }
    let projeto = v
        .parent()
        .filter(|p| p.is_dir())
        .ok_or("pasta do projeto ausente")?;
    let Recomendacao {
        sugerido,
        motivos,
        spec,
        prova,
    } = recomendar(a, projeto)?;
    let sim = a.tem("--sim");
    let definir = a.val("--definir");
    let ativar = a.val("--ativar");
    if definir.is_some_and(|x| !PERFIS.contains(&x))
        || (sim && definir.is_none() && ativar.is_none())
    {
        return Err(
            "escolha explicitamente --definir essencial|estruturado|completo ou --ativar papel"
                .into(),
        );
    }
    let mf = seguro(&v, "_secondbrain.md")?;
    let existe = mf.try_exists().map_err(erro)?;
    let politica = a.val("--crossmem").unwrap_or("nenhum");
    if (existe && a.tem("--crossmem")) || !["nenhum", "titulos", "completo"].contains(&politica) {
        return Err("--crossmem só vale para um novo vault: nenhum, titulos ou completo".into());
    }
    let anterior = if existe {
        fs::read_to_string(&mf).map_err(erro)?
    } else {
        NOVO.replace("crossmem: nenhum", &format!("crossmem: {politica}"))
    };
    let sem_manifesto = !existe && v.exists() && fs::read_dir(&v).map_err(erro)?.next().is_some();
    let atual = vault::manifesto(&anterior).perfil;
    let perfil = definir
        .or(atual.as_deref())
        .unwrap_or(if existe { "legado" } else { sugerido });
    if sim && !existe && definir.is_none() {
        return Err("informe --definir para criar o vault".into());
    }
    let (novo, mut mapa) = editar(&anterior, perfil)?;
    existentes(&v, &mut mapa);
    mapa.entry("estado".into())
        .or_insert_with(|| "ESTADO.md".into());
    let mut criar_dirs = Vec::new();
    let mut demanda = Vec::new();
    let mut mudancas = Vec::new();
    if !existe || novo != anterior {
        mudancas.push("_secondbrain.md".to_string())
    }
    let estado = seguro(&v, &mapa["estado"])?;
    if estado.starts_with(&mf)
        || estado.extension().is_none_or(|ext| ext != "md")
        || estado.exists() && !estado.is_file()
    {
        return Err("caminho do estado inválido".into());
    }
    if !estado.exists() && perfil != "legado" {
        mudancas.push(mapa["estado"].clone())
    }
    let papeis: &[(&str, &str)] = match perfil {
        "completo" => &[BASE, EXTRA].concat(),
        "estruturado" => BASE,
        _ => &[],
    };
    if ativar.is_some_and(|nome| !papeis.iter().any(|p| p.0 == nome)) {
        return Err("papel indisponível neste perfil".into());
    }
    for &(papel, padrao) in papeis {
        let rel = mapa.entry(papel.into()).or_insert_with(|| padrao.into());
        let pasta = seguro(&v, rel)?;
        if pasta.starts_with(&estado) || pasta.starts_with(&mf) {
            return Err(format!("conflito entre arquivo e pasta em {papel}"));
        }
        if pasta.exists() && !pasta.is_dir() {
            return Err(format!("{papel} não é uma pasta"));
        }
        if !pasta.exists() {
            if perfil == "completo" || ativar == Some(papel) {
                criar_dirs.push(pasta);
                mudancas.push(rel.clone());
            } else {
                demanda.push(papel)
            }
        }
    }
    for rel in mapa.values() {
        seguro(&v, rel)?;
    }
    let mut backup = None;
    if sim && sem_manifesto {
        return Err("vault existente sem manifesto: primeiro use cemv auto migrar <vault>".into());
    }
    if sim && !mudancas.is_empty() {
        disco::criar_pasta(&v).map_err(erro)?;
        let trava = fs::File::open(&v).map_err(erro)?;
        trava.lock().map_err(erro)?;
        if mf.is_symlink()
            || (existe && fs::read_to_string(&mf).map_err(erro)? != anterior)
            || (!existe && fs::read_dir(&v).map_err(erro)?.next().is_some())
        {
            return Err("manifesto mudou, refaça a prévia".into());
        }
        if existe && novo != anterior {
            let destino = amb.dado("backups/perfis");
            if destino.starts_with(&v) {
                return Err("backup deve ficar fora do vault".into());
            }
            backup =
                Some(disco::copia(&mf, &destino, "manifesto-", ".bak", usize::MAX).map_err(erro)?);
        }
        // Um novo vault deve ter a política de acesso antes da primeira nota.
        if !existe {
            criar(&mf, &novo)?;
        }
        for pasta in criar_dirs {
            disco::criar_pasta(&pasta).map_err(erro)?;
        }
        if !estado.exists() {
            criar(&estado, ESTADO)?
        }
        if existe && novo != anterior {
            disco::gravar_atomico(&mf, &novo, disco::modo_de(&mf, 0o600)).map_err(erro)?
        }
    }
    let aviso = if sem_manifesto {
        "Antes de aplicar, use cemv auto migrar <vault> para preservar o legado."
    } else if !existe {
        match politica {
            "nenhum" => "Novo vault fora do índice. Confira o .gitignore do projeto.",
            "titulos" => "Outros projetos verão os títulos. Confira o .gitignore.",
            _ => "Outros projetos verão o conteúdo. Confira o .gitignore.",
        }
    } else {
        "Os caminhos e documentos existentes são preservados."
    };
    let r = json!({
        "atual":atual,"perfil":perfil,"sugerido":sugerido,"motivos":motivos,
        "spec":spec,"prova":prova,"papeis":mapa,"sob_demanda":demanda,
        "alteracoes":mudancas,"backup":backup,"aplicado":sim && !mudancas.is_empty(),
        "aviso":aviso,"crossmem":vault::manifesto(&anterior).crossmem
    });
    if !mostrar {
    } else if a.tem("--json") {
        println!("{}", json_bonito(&r))
    } else {
        println!(
            "{} · {perfil} (sugestão: {sugerido}, {})\nSpec {spec}: {prova}\n{aviso}",
            if sim { "Resultado" } else { "Prévia" },
            motivos.join(", ")
        );
        for (k, caminho) in mapa {
            println!(
                "  {k}: {caminho}{}",
                if demanda.contains(&k.as_str()) {
                    " (sob demanda)"
                } else {
                    ""
                }
            )
        }
        println!(
            "Alterações: {}",
            if mudancas.is_empty() {
                "nenhuma".into()
            } else {
                mudancas.join(", ")
            }
        );
        if let Some(p) = backup {
            println!("Cópia: {}", p.display())
        }
    }
    Ok(r)
}

pub(crate) fn tamanho(risco: &str, tarefa: &str) -> (&'static str, &'static str) {
    match (risco, tarefa) {
        ("alto", _) | (_, "arquitetura") => (
            "grande",
            "RFC, contrato, teste de regressão, evidência e plano de reversão",
        ),
        ("medio", _) | (_, "feature") => (
            "padrao",
            "critério de aceite e teste falhando antes da correção",
        ),
        _ => ("mini", "objetivo e uma verificação reproduzível"),
    }
}
