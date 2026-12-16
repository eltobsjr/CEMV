//! Contrato de leitura compartilhado. A escolha do cliente só muda a apresentação.
use crate::{args::Args, contexto, indice::Ambiente, sessao, specs, versoes};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

type R<T> = Result<T, String>;

fn instantaneo(v: &Path, rel: &str, dia: NaiveDate) -> R<Value> {
    let texto = match fs::read_to_string(v.join(".cemv/historico.jsonl")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let mut eventos = vec![];
    for l in texto.lines().filter(|l| !l.trim().is_empty()) {
        let e: Value = serde_json::from_str(l).map_err(|_| "diário inválido")?;
        let data = DateTime::parse_from_rfc3339(e["data"].as_str().unwrap_or(""))
            .map_err(|_| "data inválida no diário")?
            .with_timezone(&Utc);
        if data.date_naive() <= dia {
            eventos.push((data, e))
        }
    }
    eventos.sort_by_key(|e| e.0);
    let mut mapa = BTreeMap::new();
    for (_, e) in &eventos {
        if let Some(n) = e["nota"].as_str() {
            mapa.insert(n, &e["revisao"]);
        }
        for a in e["arquivos"].as_array().into_iter().flatten() {
            mapa.insert(a["nota"].as_str().ok_or("evento sem nota")?, &a["depois"]);
        }
    }
    let mut notas = BTreeMap::new();
    let mut ausentes = Vec::new();
    for (n, id) in mapa {
        let h = id.as_str().ok_or("revisão ausente")?;
        if h.len() != 16 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("revisão inválida".into());
        }
        let p = v.join(".cemv/revisoes").join(format!("{h}.md"));
        if p.is_symlink() {
            return Err("link em revisão".into());
        }
        let Ok(t) = fs::read_to_string(p) else {
            ausentes.push(n.to_owned());
            continue;
        };
        if versoes::hash(&t) != h {
            return Err("revisão adulterada".into());
        }
        notas.insert(n.to_owned(), t);
    }
    let mut r = versoes::cadeia_de(&notas, rel);

    r["eventos"] = json!(versoes::eventos_da_cadeia(
        &r,
        eventos.into_iter().map(|(_, e)| e).collect()
    ));
    r["incompleto"] = json!(ausentes.iter().any(|n| n == rel
        || r["eventos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["arquivos"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|a| a["nota"] == *n))));
    Ok(r)
}

fn instante(h: &Value) -> Option<DateTime<Utc>> {
    if let Some(s) = h["instante"].as_str() {
        return DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|t| t.with_timezone(&Utc));
    }
    // As provas legadas guardam apenas a hora local.
    NaiveDateTime::parse_from_str(h["data"].as_str()?, "%Y-%m-%dT%H:%M:%S")
        .ok()?
        .and_local_timezone(chrono::Local)
        .single()
        .map(|d| d.with_timezone(&Utc))
}

fn linha(amb: &Ambiente, cwd: &Path, pedido: &str, dia: Option<NaiveDate>) -> R<Value> {
    let v = sessao::achar_vault(&amb.home, cwd).ok_or("projeto sem manifesto")?;
    if v.is_symlink()
        || [
            "_secondbrain.md",
            ".cemv",
            ".cemv/revisoes",
            ".cemv/historico.jsonl",
        ]
        .iter()
        .any(|p| v.join(p).is_symlink())
    {
        return Err("link não permitido no histórico".into());
    }
    let rel = versoes::resolver(&v, pedido)?;
    let mut r = match dia {
        Some(d) => instantaneo(&v, &rel, d)?,
        None => versoes::historico(&v, &rel)?,
    };
    let mut provas = vec![];
    let arquivo = specs::provas(amb, &v);
    let mut vigentes = vec![];
    for n in r["cadeia"].as_array().into_iter().flatten() {
        let nota = n["nota"].as_str().unwrap();
        if n["vigente"] == true {
            vigentes.push(nota.to_owned())
        }
        for (ca, dados) in arquivo[nota].as_object().into_iter().flatten() {
            for h in dados["historico"].as_array().into_iter().flatten() {
                let Some(utc) = instante(h) else { continue };
                if dia.is_some_and(|d| utc.date_naive() > d) {
                    continue;
                }
                provas.push(json!({"acao":"prova","nota":nota,"ca":ca,"data":utc.to_rfc3339(),"resultado":h["resultado"],"commit":h["commit"],"revisao":h["revisao"]}));
            }
        }
    }
    let eventos = r["eventos"].as_array_mut().unwrap();
    eventos.extend(provas);
    eventos.sort_by_key(|e| DateTime::parse_from_rfc3339(e["data"].as_str().unwrap_or("")).ok());
    r["em"] = json!(dia.map(|d| d.to_string()));
    r["nota"] = json!(rel);
    r["evidencia"] = json!(if vigentes.len() == 1 && r["incompleto"] != true {
        "suficiente"
    } else {
        "insuficiente"
    });
    r["vigentes"] = json!(vigentes);
    Ok(r)
}

fn markdown(r: &Value) -> String {
    let campo = |x: &Value| x.as_str().unwrap_or("").to_owned();
    let mut s = format!(
        "## Histórico de {} · {}\n\nEvidência {}\n",
        campo(&r["nota"]),
        r["em"].as_str().unwrap_or("atual"),
        campo(&r["evidencia"])
    );
    for n in r["cadeia"].as_array().into_iter().flatten() {
        let estado = if n["vigente"] == true {
            "vigente"
        } else {
            "inativa"
        };
        s += &format!(
            "\n- {} · {} · {estado} · {}",
            campo(&n["data"]),
            campo(&n["nota"]),
            campo(&n["resumo"])
        );
    }
    s += "\n\n### Eventos e provas\n";
    for e in r["eventos"].as_array().into_iter().flatten() {
        let mut detalhes = [
            "nota",
            "ca",
            "resultado",
            "commit",
            "motivo",
            "evidencia",
            "revisao",
            "desfaz",
        ]
        .iter()
        .filter_map(|k| e[*k].as_str())
        .collect::<Vec<_>>();
        detalhes.extend(
            e["arquivos"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| a["nota"].as_str()),
        );
        s += &format!(
            "\n- {} · {} · {}",
            campo(&e["data"]),
            campo(&e["acao"]),
            detalhes.join(" · ")
        );
    }
    s
}

pub fn rodar(amb: &Ambiente, cwd: &Path, a: &Args) -> R<()> {
    let r = executar(amb, cwd, a)?;
    let cliente = a.p(1, "codex, claude ou neutro")?;
    let op = r["operacao"].as_str().unwrap_or_default().to_string();
    if a.tem("--markdown") || cliente == "claude" && !a.tem("--json") {
        println!(
            "<!-- cemv.v1 {op} -->\n{}",
            if op == "contexto" {
                contexto::texto_de(&r)
            } else {
                markdown(&r)
            }
        );
    } else {
        println!("{}", crate::cli::json_bonito(&r))
    }
    Ok(())
}

pub(crate) fn executar(amb: &Ambiente, cwd: &Path, a: &Args) -> R<Value> {
    let cliente = a.p(1, "codex, claude ou neutro")?;
    if !matches!(cliente, "codex" | "claude" | "neutro")
        || a.pos.len() != 4
        || a.tem("--markdown") && a.tem("--json")
    {
        return Err(
            "use assistente codex|claude|neutro contexto|linha ALVO [--json|--markdown]".into(),
        );
    }
    let op = &a.pos[2];
    let mut r = match op.as_str() {
        "contexto" => {
            a.validar_opcoes(&[
                "--json",
                "--markdown",
                "--orcamento",
                "--limit",
                "--project",
            ])?;
            let mut consulta = vec!["contexto".to_owned(), a.pos[3].clone()];
            for nome in ["--orcamento", "--limit", "--project"] {
                if let Some(v) = a.val(nome) {
                    consulta.push(format!("{nome}={v}"));
                }
            }
            contexto::consultar(amb, cwd, &Args::novo(consulta.into_iter()))?
        }
        "linha" => {
            a.validar_opcoes(&["--json", "--markdown", "--em"])?;
            let dia = a
                .val("--em")
                .map(|s| {
                    s.parse::<NaiveDate>()
                        .map_err(|_| "data inválida, use AAAA-MM-DD")
                })
                .transpose()?;
            linha(amb, cwd, &a.pos[3], dia)?
        }
        _ => return Err("operação desconhecida".into()),
    };
    r["contrato"] = json!("cemv.v1");
    r["operacao"] = json!(op);
    Ok(r)
}
