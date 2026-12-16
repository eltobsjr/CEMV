//! `cemv contexto`: monta o contexto fundamentado de uma pergunta. Só o que o leitor pode ver, evidência
//! atual, dentro de um orçamento de tokens, com referência e a lista do que ficou de fora e por quê.
use crate::busca::{self, Achado, Filtro};
use crate::args::Args;
use crate::consultas::Quem;
use crate::{indice, texto};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;

const ORCAMENTO: usize = 1500;
const MAX_RELACIONADAS: usize = 5;

/// Estimativa conservadora para português: um token a cada quatro caracteres.
fn tokens(t: &str) -> usize {
    t.chars().count().div_ceil(4)
}

fn revisao(c: &Connection, id: i64) -> String {
    c.query_row("select substr(coalesce(hash,''),1,8) from notes where id=?1", [id], |r| r.get(0)).unwrap_or_default()
}

/// Um salto no grafo, só quando as duas pontas são legíveis por quem pergunta.
fn relacionadas(c: &Connection, quem: Quem, ids: &[i64]) -> rusqlite::Result<Vec<Value>> {
    let mut st = c.prepare("select e.type, n.id, n.project, n.rel, n.title, coalesce(n.policy,''), o.project, coalesce(o.policy,'') \
        from edges e join notes o on o.id=?1 join notes n on n.id=case when e.src=?1 then e.dst else e.src end \
        where (e.src=?1 or e.dst=?1) and coalesce(n.inactive,0)=0 order by e.type='related_to', e.score desc, n.id")?;
    let mut vistos: HashSet<i64> = ids.iter().copied().collect();
    let mut fora = Vec::new();
    for id in ids {
        let linhas = st.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
            r.get::<_, String>(4)?, r.get::<_, String>(5)?, r.get::<_, String>(6)?, r.get::<_, String>(7)?)))?;
        for l in linhas {
            let (tipo, n, projeto, rel, titulo, politica, origem, politica_origem) = l?;
            if fora.len() < MAX_RELACIONADAS && quem.ve_ligacao((&origem, &politica_origem), (&projeto, &politica)) && vistos.insert(n) {
                fora.push(json!({"ref": format!("{projeto}:{}", rel.trim_end_matches(".md")), "titulo": titulo, "ligacao": tipo}));
            }
        }
    }
    Ok(fora)
}

fn montar(c: &Connection, consulta: &str, hits: &[Achado], quem: Quem, orcamento: usize) -> rusqlite::Result<Value> {
    let suficiente = hits.iter().any(|h| !h.row.inactive && h.suficiente());
    let (mut trechos, mut omitidos, mut ids, mut gasto) = (Vec::new(), Vec::new(), Vec::new(), 0usize);
    for h in hits {
        let r = &h.row;
        let restrito = busca::visivel(r, quem.atual, quem.sem_politica) != "completo";
        let mut referencia = busca::referencia(r);
        if !restrito && !r.heading.is_empty() && r.heading != "Introdução" {
            referencia += &format!("#{}", r.heading.trim().trim_start_matches('#').trim_start());
        }
        let omitir = |motivo: &str| json!({"ref": referencia, "motivo": motivo});
        if r.inactive {
            omitidos.push(omitir("substituída ou arquivada"));
            continue;
        }
        if !suficiente || !(h.suficiente() || h.sim.is_some() || h.cover >= 0.34) {
            omitidos.push(omitir("relevância baixa"));
            continue;
        }
        let mut item = json!({"ref": referencia, "titulo": r.title, "data": r.data});
        let mut texto_item = String::new();
        if restrito {
            item["restrito"] = json!(true);
        } else {
            item["revisao"] = json!(revisao(c, r.id));
            let resta = orcamento.saturating_sub(gasto);
            texto_item = r.text.trim().to_string();
            if tokens(&texto_item) > resta / 2 && tokens(&texto_item) > 200 {
                texto_item = texto::trecho(&r.text, consulta, 600);
                item["cortado"] = json!(true);
            }
            item["texto"] = json!(texto_item);
        }
        let custo = tokens(&referencia) + tokens(&r.title) + tokens(&texto_item);
        if gasto + custo > orcamento {
            omitidos.push(omitir("orçamento de tokens"));
            continue;
        }
        gasto += custo;
        ids.push(r.id);
        trechos.push(item);
    }
    Ok(json!({"consulta": consulta, "evidencia": if suficiente { "suficiente" } else { "insuficiente" }, "tokens": gasto, "orcamento": orcamento,
        "trechos": trechos, "relacionadas": relacionadas(c, quem, &ids)?, "omitidos": omitidos}))
}

pub(crate) fn texto_de(v: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut o = format!("## Contexto para: {}\nEvidência: {} · ~{} de {} tokens\n", s(&v["consulta"]), s(&v["evidencia"]), v["tokens"], v["orcamento"]);
    if v["evidencia"] == "insuficiente" {
        o += "\nNão há base suficiente nas notas para responder. Não complete com suposição.\n";
    }
    for (i, t) in v["trechos"].as_array().into_iter().flatten().enumerate() {
        let rev = t.get("revisao").map(|r| format!(" @{}", s(r))).unwrap_or_default();
        let corpo = if t.get("restrito").is_some() { "(conteúdo restrito: só o título)".into() } else { s(&t["texto"]) };
        let cortado = if t.get("cortado").is_some() { " (cortado)" } else { "" };
        o += &format!("\n### [{}] {} · {}{rev}{cortado}\n{corpo}\n", i + 1, s(&t["titulo"]), s(&t["ref"]));
    }
    for (titulo, chave, detalhe) in [("Relacionadas", "relacionadas", "ligacao"), ("Fora do contexto", "omitidos", "motivo")] {
        let itens = v[chave].as_array().filter(|x| !x.is_empty());
        if let Some(itens) = itens {
            o += &format!("\n{titulo}:\n");
            for x in itens {
                o += &format!("- {} ({})\n", s(&x["ref"]), s(&x[detalhe]));
            }
        }
    }
    o
}

pub(crate) fn consultar(amb: &indice::Ambiente, cwd: &Path, a: &Args) -> Result<Value, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let consulta = a.p(1, "a pergunta")?;
    let (c, _) = indice::indexar(amb, false).map_err(e)?;
    let dentro = busca::detectar_projeto(&c, cwd).map_err(e)?;
    let sem = a.tem("--sem-politica");
    let f = Filtro { projeto: a.val("--project").map(String::from), com_inativas: true, leitor: dentro.clone(), sem_politica: sem, ..Default::default() };
    let k = a.val("--limit").and_then(|v| v.parse().ok()).unwrap_or(8);
    let orcamento = a.val("--orcamento").and_then(|v| v.parse().ok()).unwrap_or(ORCAMENTO);
    let consultas: Vec<String> = std::iter::once(consulta.to_string()).chain(a.varios("--tambem")).collect();
    let hits = busca::hibrida_multi(&c, &consultas, k, &f).map_err(e)?;
    let v = montar(&c, consulta, &hits, Quem { atual: dentro.as_deref(), sem_politica: sem }, orcamento).map_err(e)?;
    Ok(v)
}

pub fn rodar(amb: &indice::Ambiente, cwd: &Path, a: &Args) -> Result<(), String> {
    let v = consultar(amb,cwd,a)?;
    if a.tem("--json") {
        println!("{}", serde_json::to_string_pretty(&v).map_err(|x| x.to_string())?);
    } else {
        print!("{}", texto_de(&v));
    }
    Ok(())
}
