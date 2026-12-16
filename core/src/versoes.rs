//! Versões do conhecimento: substituição registrada, consolidação assistida, histórico e esquecimento.
//! Toda escrita mostra prévia, guarda o conteúdo anterior em `.cemv/revisoes/` e anota em `.cemv/historico.jsonl`.
use crate::{args::Args, checagem, cli::json_bonito, disco, nota, sessao, vault};
use nota::Valor;
use regex::Regex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::LazyLock,
};

type R<T> = Result<T, String>;
fn erro(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn hash(t: &str) -> String {
    format!("{:x}", Sha256::digest(t.as_bytes()))[..16].to_string()
}

/// Caminho relativo de uma nota do vault, por caminho ou nome. Nada fora do vault nem por link simbólico.
pub(crate) fn resolver(v: &Path, pedido: &str) -> R<String> {
    let notas: Vec<String> = vault::arquivos_md(v).into_iter().filter(|p| !p.is_symlink() && p.is_file())
        .map(|p| p.strip_prefix(v).unwrap().to_string_lossy().into_owned()).collect();
    let alvo = pedido.trim().trim_start_matches("[[").trim_end_matches("]]");
    if let Some(r) = notas.iter().find(|r| *r == alvo || r.strip_suffix(".md") == Some(alvo)) {
        return Ok(r.clone());
    }
    let achadas: Vec<&String> = notas.iter().filter(|r| Path::new(r).file_stem().is_some_and(|s| s.to_string_lossy() == alvo)).collect();
    match achadas.as_slice() {
        [r] => Ok((*r).clone()),
        [] => Err(format!("nota não encontrada no vault: {pedido}")),
        _ => Err(format!("nome ambíguo, informe o caminho: {pedido}")),
    }
}

fn ler(v: &Path, rel: &str) -> R<String> {
    fs::read_to_string(v.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn nome(rel: &str) -> String {
    Path::new(rel).file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Troca ou acrescenta uma chave do frontmatter sem reescrever o resto.
fn definir(texto: &str, chave: &str, valor: &str) -> String {
    let linha = format!("{chave}: {valor}");
    let Some(resto) = texto.strip_prefix("---\n") else {
        return format!("---\n{linha}\n---\n{texto}");
    };
    let Some(fim) = resto.find("\n---").map(|i| i + 1).or_else(|| resto.starts_with("---").then_some(0)) else {
        return format!("---\n{linha}\n---\n{texto}");
    };
    let (fm, corpo) = resto.split_at(fim);
    let mut out = String::from("---\n");
    let (mut achou, mut pulando) = (false, false);
    for l in fm.lines() {
        if pulando && (l.starts_with([' ', '\t']) || l.starts_with("- ")) {
            continue;
        }
        pulando = l.starts_with(&format!("{chave}:"));
        if pulando {
            achou = true;
            out.push_str(&linha);
        } else {
            out.push_str(l);
        }
        out.push('\n');
    }
    if !achou {
        out.push_str(&linha);
        out.push('\n');
    }
    out + corpo
}

/// Acrescenta um wikilink a uma chave que pode já ter outros.
fn somar_link(texto: &str, chave: &str, alvo: &str) -> String {
    let atual = nota::ler(texto).0.get(chave).map(Valor::plano).unwrap_or_default();
    let link = format!("[[{alvo}]]");
    let valor = match atual.trim() {
        "" => link,
        a if a.contains(&link) => a.to_string(),
        a => format!("{a}, {link}"),
    };
    definir(texto, chave, &format!("\"{}\"", valor.replace('"', "'")))
}

fn pasta_cemv(v: &Path) -> R<PathBuf> {
    let p = v.join(".cemv");
    if p.is_symlink() || p.join("revisoes").is_symlink() || p.join("historico.jsonl").is_symlink() {
        return Err("link simbólico não permitido no histórico".into());
    }
    disco::criar_pasta(&p.join("revisoes")).map_err(erro)?;
    // cópias e diário ficam fora do git do vault
    let ignorar = p.join(".gitignore");
    let mut atual = fs::read_to_string(&ignorar).unwrap_or_default();
    for l in ["/revisoes/", "/historico.jsonl", "/.cemvtmp-*"] {
        if !atual.lines().any(|x| x == l) {
            atual.push_str(l);
            atual.push('\n');
        }
    }
    disco::gravar_atomico(&ignorar, &atual, 0o600).map_err(erro)?;
    Ok(p)
}

pub(crate) fn eventos(v: &Path) -> Vec<Value> {
    fs::read_to_string(v.join(".cemv/historico.jsonl")).unwrap_or_default()
        .lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

fn anotar(pasta: &Path, ev: &Value) -> R<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = fs::OpenOptions::new().append(true).create(true).mode(0o600).open(pasta.join("historico.jsonl")).map_err(erro)?;
    writeln!(f, "{ev}").and_then(|_| f.sync_all()).map_err(erro)
}

fn guardar(pasta: &Path, conteudo: &str) -> R<String> {
    let h = hash(conteudo);
    disco::gravar_atomico(&pasta.join("revisoes").join(format!("{h}.md")), conteudo, 0o600).map_err(erro)?;
    Ok(h)
}

/// (nota, antes, depois)
type Mudanca = (String, String, String);

/// Guarda o antes, anota a intenção e só então grava. Se uma gravação falha, as anteriores voltam.
fn aplicar(v: &Path, mudancas: &[Mudanca], mut ev: Value) -> R<String> {
    let pasta = pasta_cemv(v)?;
    let mut arquivos = Vec::new();
    for (rel, antes, depois) in mudancas {
        guardar(&pasta, antes)?;
        arquivos.push(json!({"nota": rel, "antes": hash(antes), "depois": guardar(&pasta, depois)?}));
    }
    let id = format!("R-{}", hash(&format!("{}{ev}", chrono::Utc::now().to_rfc3339())));
    ev["id"] = json!(id);
    ev["data"] = json!(chrono::Utc::now().to_rfc3339());
    ev["arquivos"] = json!(arquivos);
    anotar(&pasta, &ev)?;
    for (i, (rel, _, depois)) in mudancas.iter().enumerate() {
        let destino = v.join(rel);
        if let Err(e) = disco::gravar_atomico(&destino, depois, disco::modo_de(&destino, 0o644)) {
            for (rel, antes, _) in &mudancas[..i] {
                let d = v.join(rel);
                disco::gravar_atomico(&d, antes, disco::modo_de(&d, 0o644)).map_err(erro)?;
            }
            return Err(format!("{rel}: {e}. Nada ficou alterado."));
        }
    }
    Ok(id)
}

/// Volta um evento. Recusa se alguma nota mudou depois dele.
fn desfazer(v: &Path, id: &str, gravar: bool) -> R<Value> {
    let ev = eventos(v).into_iter().find(|e| e["id"] == id && e["arquivos"].is_array()).ok_or("evento não encontrado")?;
    let mut mudancas: Vec<Mudanca> = Vec::new();
    for a in ev["arquivos"].as_array().unwrap() {
        let t = |k: &str| a[k].as_str().unwrap_or_default().to_string();
        let rel = resolver(v, &t("nota"))?;
        let atual = ler(v, &rel)?;
        if hash(&atual) == t("antes") {
            continue;
        }
        if hash(&atual) != t("depois") {
            return Err(format!("{rel} mudou depois de {id}; restaure à mão a partir de .cemv/revisoes/{}.md", t("antes")));
        }
        let h = t("antes");
        if h.len()!=16 || !h.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("revisão inválida".into()); }
        let copia = v.join(".cemv/revisoes").join(format!("{h}.md"));
        if copia.is_symlink() { return Err("cópia inválida".into()); }
        let antes = fs::read_to_string(copia).map_err(|_| "cópia anterior indisponível (esquecida?)")?;
        if hash(&antes) != h { return Err("cópia alterada desde a gravação".into()); }
        mudancas.push((rel, atual, antes));
    }
    let notas: Vec<&String> = mudancas.iter().map(|m| &m.0).collect();
    let mut r = json!({"desfaz": id, "notas": notas, "gravado": gravar});
    if gravar && !mudancas.is_empty() {
        r["id"] = json!(aplicar(v, &mudancas, json!({"acao": "desfazer", "desfaz": id}))?);
    }
    Ok(r)
}

fn motivo(a: &Args, k: &str) -> R<String> {
    let t = a.val(k).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("informe {k}"))?;
    if t.chars().any(char::is_control) || t.len() > 4096 || !vault::segredos(t, false).is_empty() {
        return Err(format!("revise {k}: conteúdo sensível, extenso ou inválido"));
    }
    Ok(t.into())
}

fn substituida(texto: &str, nova: &str) -> String {
    somar_link(&definir(texto, "status", "substituida"), "substituida-por", &nome(nova))
}

fn vigente(texto: &str) -> bool {
    let fm = nota::ler(texto).0;
    let c = |k: &str| fm.get(k).map(Valor::plano).unwrap_or_default();
    !checagem::inativa(&c("status"), &c("substituida-por"))
}

/// Prévia e conteúdo novo da principal. Só entram parágrafos que ela ainda não tem.
fn consolidar(v: &Path, principal: &str, outra: &str) -> R<(Value, Vec<Mudanca>)> {
    let (p, o) = (ler(v, principal)?, ler(v, outra)?);
    if !vigente(&p) || !vigente(&o) {
        return Err("só notas vigentes podem ser consolidadas".into());
    }
    let normal = |s: &str| crate::texto::sem_acento(&s.to_lowercase()).split_whitespace().collect::<Vec<_>>().join(" ");
    let ja = normal(nota::ler(&p).1);
    let (mut novos, mut secao) = (Vec::new(), None::<String>);
    for bloco in nota::ler(&o).1.split("\n\n").map(str::trim).filter(|b| !b.is_empty() && !b.starts_with("# ")) {
        let (titulo, texto) = match bloco.starts_with('#') {
            true => bloco.split_once('\n').map_or((Some(bloco), ""), |(t, r)| (Some(t), r.trim())),
            false => (None, bloco),
        };
        if let Some(t) = titulo {
            secao = Some(format!("#{t}"));
        }
        if !texto.is_empty() && !ja.contains(&normal(texto)) {
            // o título só entra junto do primeiro parágrafo novo dele, um nível abaixo
            novos.extend(secao.take());
            novos.push(texto.to_string());
        }
    }
    let nova = if novos.is_empty() {
        p.clone()
    } else {
        format!("{}\n\n## Consolidado de [[{}]]\n\n{}\n", p.trim_end(), nome(outra), novos.join("\n\n"))
    };
    let principal_nova = somar_link(&nova, "substitui", &nome(outra));
    let previa = json!({"principal": principal, "redundante": outra, "acrescentado": novos,
        "revisao": hash(&format!("{p}\0{o}")), "gravado": false});
    let outra_nova = substituida(&o, principal);
    Ok((previa, vec![(principal.into(), p, principal_nova), (outra.into(), o, outra_nova)]))
}

/// Notas ligadas por substituição, com os eventos do diário.
pub(crate) fn historico(v: &Path, rel: &str) -> R<Value> {
    let mut notas = BTreeMap::new();
    for p in vault::arquivos_md(v) {
        if p.is_symlink() || !p.is_file() {
            continue;
        }
        let r = p.strip_prefix(v).unwrap().to_string_lossy().into_owned();
        let t = nota::ler_arquivo(&p).map_err(erro)?;
        notas.insert(r, t);
    }
    let mut resultado = cadeia_de(&notas, rel);
    resultado["eventos"] = json!(eventos_da_cadeia(&resultado, eventos(v)));
    Ok(resultado)
}

pub(crate) fn eventos_da_cadeia(r: &Value, eventos: Vec<Value>) -> Vec<Value> {
    let pertence = |n: &Value| r["cadeia"].as_array().into_iter().flatten().any(|i| &i["nota"] == n);
    eventos.into_iter().filter(|e| pertence(&e["nota"]) ||
        e["arquivos"].as_array().is_some_and(|a| a.iter().any(|x| pertence(&x["nota"])))).collect()
}

pub(crate) fn cadeia_de(notas: &BTreeMap<String,String>, rel: &str) -> Value {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)[^\]]*\]\]").unwrap());
    // (antiga, nova)
    let mut pares = BTreeSet::new();
    for (r, t) in notas {
        let fm = nota::ler(t).0;
        for (chave, e_antiga) in [("substitui", true), ("substituida-por", false)] {
            let valor = fm.get(chave).map(Valor::plano).unwrap_or_default();
            let pasta = Path::new(r).parent();
            let mut alvos: Vec<&String> = LINK.captures_iter(&valor).flat_map(|c| {
                let l = c[1].trim().trim_end_matches(".md").to_lowercase();
                notas.keys().filter(move |k| k.trim_end_matches(".md").to_lowercase() == l || nome(k).to_lowercase() == l)
            }).collect();
            // número solto vale para a decisão da mesma pasta
            let numeros = nota::numeros_citados(&valor);
            alvos.extend(notas.keys().filter(|k| Path::new(k).parent() == pasta && nota::numero_da_nota(k).is_some_and(|n| numeros.contains(&n))));
            for alvo in alvos.into_iter().filter(|x| *x != r) {
                pares.insert(if e_antiga { (alvo.clone(), r.clone()) } else { (r.clone(), alvo.clone()) });
            }
        }
    }
    let mut cadeia = BTreeSet::from([rel.to_string()]);
    loop {
        let antes = cadeia.len();
        for (a, n) in &pares {
            if cadeia.contains(a) || cadeia.contains(n) {
                cadeia.extend([a.clone(), n.clone()]);
            }
        }
        if antes == cadeia.len() {
            break;
        }
    }
    let campo = |t: &str, k: &str| nota::ler(t).0.get(k).map(Valor::plano).unwrap_or_default();
    let mut itens: Vec<Value> = cadeia.iter().filter_map(|r| notas.get(r).map(|t| {
        json!({"nota": r, "data": campo(t, "data"), "status": campo(t, "status"), "resumo": campo(t, "resumo"),
            "vigente": vigente(t) && !pares.iter().any(|(a, _)| a == r),
            "substitui": pares.iter().filter(|(_, n)| n == r).map(|(a, _)| a).collect::<Vec<_>>()})
    })).collect();
    // ordem: quem tem menos antecessores é mais antigo; a data desempata
    let profundidade = |r: &str| {
        let mut vistos = BTreeSet::from([r.to_string()]);
        let mut fila = vec![r.to_string()];
        while let Some(x) = fila.pop() {
            for (a, _) in pares.iter().filter(|(_, n)| *n == x) {
                if vistos.insert(a.clone()) {
                    fila.push(a.clone());
                }
            }
        }
        vistos.len()
    };
    itens.sort_by_key(|i| (profundidade(i["nota"].as_str().unwrap_or_default()), i["data"].as_str().unwrap_or_default().to_string()));
    json!({"cadeia": itens})
}

/// Apaga as cópias guardadas de uma nota. Os eventos continuam, sem o conteúdo.
fn esquecer(v: &Path, rel: &str, gravar: bool) -> R<Value> {
    let todos = eventos(v);
    let mut alvo = BTreeSet::new();
    for e in &todos {
        for x in e["arquivos"].as_array().into_iter().flatten() {
            if x["nota"] == rel {
                alvo.extend(["antes", "depois"].iter().filter_map(|k| x[*k].as_str()).map(String::from));
            }
        }
        if e["nota"] == rel {
            alvo.extend(e["revisao"].as_str().map(String::from));
        }
    }
    // consolidação copia trechos para outra nota: avisar onde eles foram parar
    let levados: Vec<&str> = todos.iter().filter(|e| e["acao"] == "consolidar" && e["redundante"] == rel)
        .filter_map(|e| e["principal"].as_str()).collect();
    let mut apagadas = 0;
    for h in &alvo {
        let p = v.join(".cemv/revisoes").join(format!("{h}.md"));
        if h.chars().all(|c| c.is_ascii_hexdigit()) && p.is_file() {
            apagadas += 1;
            if gravar {
                fs::remove_file(p).map_err(erro)?;
            }
        }
    }
    Ok(json!({"nota": rel, "copias": apagadas, "trechos_levados_para": levados, "gravado": gravar}))
}

pub fn rodar(home: &Path, cwd: &Path, a: &Args) -> R<()> {
    let r = executar(home, cwd, a)?;
    if !a.tem("--json") && r["gravado"] == false {
        println!("Prévia. Nada foi alterado; repita com --sim para gravar.");
    }
    println!("{}", json_bonito(&r));
    Ok(())
}

pub(crate) fn executar(home: &Path, cwd: &Path, a: &Args) -> R<Value> {
    let comando = a.pos[0].as_str();
    let acao = a.p(1, if comando == "versao" { "a ação: registrar, substituir, historico ou esquecer" } else { "a nota principal (ou desfazer)" })?;
    a.validar_opcoes(&["--motivo", "--evidencia", "--revisao", "--sim", "--confirmo", "--json"])?;
    let v = sessao::achar_vault(home, cwd).ok_or("execute na pasta de um projeto com manifesto")?;
    if v.is_symlink() || [".cemv", ".cemv/revisoes", ".cemv/historico.jsonl"].iter().any(|p| v.join(p).is_symlink()) {
        return Err("link simbólico não permitido no histórico".into());
    }
    let sim = a.tem("--sim");
    let _trava = if sim {
        let f = fs::File::open(&v).map_err(erro)?;
        f.lock().map_err(erro)?;
        Some(f)
    } else {
        None
    };
    let nota_em = |i: usize| -> R<String> { resolver(&v, a.p(i, "a nota")?) };
    let r = if comando == "consolidar" {
        if acao == "desfazer" {
            desfazer(&v, a.p(2, "o ID do evento")?, sim)?
        } else {
            let (principal, outra) = (nota_em(1)?, nota_em(2)?);
            if principal == outra {
                return Err("informe duas notas diferentes".into());
            }
            let (mut previa, mudancas) = consolidar(&v, &principal, &outra)?;
            if sim {
                if a.val("--revisao") != previa["revisao"].as_str() {
                    return Err("aprove a prévia atual: repita com --revisao <revisao mostrada>".into());
                }
                let ev = json!({"acao": "consolidar", "principal": principal, "redundante": outra, "motivo": motivo(a, "--motivo")?});
                previa["id"] = json!(aplicar(&v, &mudancas, ev)?);
                previa["gravado"] = json!(true);
            }
            previa
        }
    } else {
        match acao {
            "historico" => historico(&v, &nota_em(2)?)?,
            "desfazer" => desfazer(&v, a.p(2, "o ID do evento")?, sim)?,
            "esquecer" => {
                if sim && !a.tem("--confirmo") {
                    return Err("apagar cópias não tem volta: confirme com --confirmo".into());
                }
                // a nota pode já ter sido apagada: vale o caminho anotado
                let pedido = a.p(2, "a nota")?;
                let rel = resolver(&v, pedido).unwrap_or_else(|_| pedido.to_string());
                esquecer(&v, &rel, sim)?
            }
            "registrar" => {
                let rel = nota_em(2)?;
                let conteudo = ler(&v, &rel)?;
                let porque = motivo(a, "--motivo")?;
                let prova = a.val("--evidencia").map(|_| motivo(a, "--evidencia")).transpose()?;
                if sim {
                    let pasta = pasta_cemv(&v)?;
                    let h = guardar(&pasta, &conteudo)?;
                    anotar(&pasta, &json!({"acao": "registrar", "nota": rel, "revisao": h, "motivo": porque,
                        "evidencia": prova, "data": chrono::Utc::now().to_rfc3339()}))?;
                }
                json!({"nota": rel, "revisao": hash(&conteudo), "gravado": sim})
            }
            "substituir" => {
                let (antiga, nova) = (nota_em(2)?, nota_em(3)?);
                if antiga == nova {
                    return Err("informe duas notas diferentes".into());
                }
                let (x, y) = (ler(&v, &antiga)?, ler(&v, &nova)?);
                if !vigente(&x) || !vigente(&y) {
                    return Err("as duas notas precisam estar vigentes".into());
                }
                let porque = motivo(a, "--motivo")?;
                let prova = a.val("--evidencia").map(|_| motivo(a, "--evidencia")).transpose()?;
                let mut r = json!({"antiga": antiga, "nova": nova, "gravado": sim});
                if sim {
                    let mudancas = [(antiga.clone(), x.clone(), substituida(&x, &nova)), (nova.clone(), y.clone(), somar_link(&y, "substitui", &nome(&antiga)))];
                    r["id"] = json!(aplicar(&v, &mudancas, json!({"acao": "substituir", "motivo": porque, "evidencia": prova}))?);
                }
                r
            }
            _ => return Err("ações: registrar, substituir, historico, desfazer, esquecer".into()),
        }
    };
    Ok(r)
}

#[cfg(test)]
mod testes {
    use super::definir;

    #[test]
    fn frontmatter_muda_so_a_chave() {
        let t = "---\nstatus: aceita\nsubstitui:\n  - \"[[a]]\"\ntema: x\n---\n# T\nstatus: corpo\n";
        assert_eq!(definir(t, "substitui", "\"[[b]]\""), "---\nstatus: aceita\nsubstitui: \"[[b]]\"\ntema: x\n---\n# T\nstatus: corpo\n");
        assert_eq!(definir("# T\n", "status", "x"), "---\nstatus: x\n---\n# T\n");
    }
}
