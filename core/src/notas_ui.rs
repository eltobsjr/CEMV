//! Tela Notas: busca em todos os projetos (ou num só) e leitura da nota. Só lê; nunca grava no vault.

use crate::busca::{self, Filtro};
use crate::nota;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashMap;

fn e(x: rusqlite::Error) -> String {
    x.to_string()
}

/// `escopo`: "projeto" (só `projeto`), "outros" (todos menos `projeto`) ou "todos". Sem consulta, lista as 80 mais recentes.
pub fn buscar(c: &Connection, consulta: &str, escopo: &str, projeto: Option<&str>, inativas: bool) -> Result<Value, String> {
    let q = consulta.trim();
    let so = projeto.filter(|_| escopo == "projeto");
    let menos = projeto.filter(|_| escopo == "outros");
    let mut linhas = Vec::new();
    if !q.is_empty() {
        let f = Filtro { projeto: so.map(String::from), menos_projeto: menos.map(String::from), com_inativas: inativas,
            sem_politica: true, ..Default::default() }; // tela local do dono
        let mut vistos = std::collections::HashSet::new();
        for h in busca::hibrida(c, q, 40, &f).map_err(e)? {
            if vistos.insert(h.row.id) {
                let r = &h.row;
                linhas.push(json!({"id": r.id, "title": r.title, "project": r.project, "kind": r.kind, "tipo": r.tipo, "data": r.data, "sens": r.sens,
                    "inativa": r.inactive, "trecho": crate::texto::trecho(&r.text, q, 140)}));
            }
        }
    } else {
        let (onde, arg): (&str, Option<&str>) = match (so, menos) {
            (Some(p), _) => ("where project=?1", Some(p)),
            (_, Some(p)) => ("where project!=?1", Some(p)),
            _ => ("", None),
        };
        let sql = format!("select id,title,project,kind,tipo,data,sens,inactive from notes {onde} order by data desc, id desc limit 80");
        let mut st = c.prepare(&sql).map_err(e)?;
        let g = |r: &rusqlite::Row, i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
        let linhas_db = st.query_map(rusqlite::params_from_iter(arg), |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "title": g(r, 1)?, "project": g(r, 2)?, "kind": g(r, 3)?, "tipo": g(r, 4)?, "data": g(r, 5)?,
                "sens": g(r, 6)?, "inativa": r.get::<_, i64>(7)? != 0, "trecho": ""}))
        }).map_err(e)?;
        for l in linhas_db {
            linhas.push(l.map_err(e)?);
        }
    }
    Ok(json!({"consulta": q, "total": linhas.len(), "notas": linhas}))
}

/// Uma nota para leitura: texto sem o frontmatter e os wikilinks resolvidos pelas notas do mesmo vault.
pub fn ler(c: &Connection, id: i64) -> Result<Value, String> {
    let (path, vault, project, rel, title, tipo, kind, data, sens): (String, String, String, String, String, String, String, String, String) = c
        .query_row("select path,vault,project,rel,title,tipo,kind,data,sens from notes where id=?1", [id], |r| {
            let g = |i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
            Ok((g(0)?, g(1)?, g(2)?, g(3)?, g(4)?, g(5)?, g(6)?, g(7)?, g(8)?))
        }).map_err(|_| "nota não encontrada".to_string())?;
    let bruto = nota::ler_arquivo(std::path::Path::new(&path)).map_err(|x| format!("não consegui ler a nota: {x}"))?;
    let (_, corpo) = nota::ler(&bruto);
    let mut links: HashMap<String, i64> = HashMap::new();
    let mut st = c.prepare("select id, rel from notes where vault=?1").map_err(e)?;
    for r in st.query_map([&vault], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(e)? {
        let (nid, rel) = r.map_err(e)?;
        let nome = rel.rsplit('/').next().unwrap_or("").to_lowercase();
        links.insert(nome.strip_suffix(".md").unwrap_or(&nome).to_string(), nid);
    }
    Ok(json!({"id": id, "title": title, "project": project, "rel": rel, "tipo": tipo, "kind": kind, "data": data, "sens": sens, "texto": corpo, "links": links}))
}
