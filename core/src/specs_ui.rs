//! Dados e ações da tela de Specs: critérios, situação, fila "reconferir" e Verificar com aprovação do comando exato.
//! Porte de `scripts`/`gui/specs_page.py`. Só roda o texto que o dono aprovou (ou que ele confirmou para esta vez).

use crate::indice::Ambiente;
use crate::specs;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn vault_de(c: &Connection, projeto: &str) -> Option<PathBuf> {
    c.query_row("select min(vault) from notes where project=?1", [projeto], |r| r.get::<_, Option<String>>(0)).ok().flatten().map(PathBuf::from)
}

/// {project, specs: [{projeto, rel, titulo, numero, criterios, resumo}], reconferir: [...]} de um projeto ou de todos.
pub fn dados(a: &Ambiente, c: &Connection, projeto: Option<&str>) -> Result<Value, String> {
    let projetos: Vec<String> = match projeto {
        Some(p) => vec![p.into()],
        None => {
            let mut st = c.prepare("select distinct project from notes where kind='feature' order by project").map_err(|e| e.to_string())?;
            let v = st.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
            v
        }
    };
    let (mut saida, mut fila) = (Vec::new(), Vec::new());
    for p in &projetos {
        let Some(v) = vault_de(c, p) else { continue };
        for mut s in specs::situacao(a, &v, None) {
            if let Some(o) = s.as_object_mut() {
                o.remove("path");
                o.insert("projeto".into(), json!(p));
            }
            for cr in s["criterios"].as_array().into_iter().flatten().filter(|cr| cr["situacao"] == "reconferir") {
                fila.push(json!({"projeto": p, "rel": s["rel"], "spec": s["titulo"], "ca": cr["ca"], "criterio": cr["criterio"],
                    "mudaram": cr["mudaram"], "motivo": cr.get("motivo").cloned().unwrap_or(json!(""))}));
            }
            saida.push(s);
        }
    }
    Ok(json!({"project": projeto, "specs": saida, "reconferir": fila}))
}

/// Caminho absoluto de uma spec do projeto. Protege contra `..` e contra arquivo que não é spec.
pub fn caminho_spec(c: &Connection, projeto: &str, rel: &str) -> Result<(PathBuf, PathBuf), String> {
    let v = vault_de(c, projeto).ok_or("projeto desconhecido")?;
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    let p = real(&v.join(rel));
    if rel.is_empty() || !p.starts_with(real(&v)) || !specs::listar(&v).iter().any(|x| real(x) == p) {
        return Err("spec não encontrada neste projeto".into());
    }
    Ok((v, p))
}

/// Comandos que precisam do sim antes de rodar. Passo manual não entra (não roda).
pub fn pendencias(a: &Ambiente, vault: &Path, spec: &Path, ca: Option<&str>) -> Result<Vec<Value>, String> {
    let s = specs::ler_spec(spec).map_err(|e| e.to_string())?;
    let versionado = specs::versionado(vault);
    Ok(s.criterios.iter().filter(|cr| ca.is_none_or(|x| x == cr.ca) && cr.tipo == "comando" && cr.status != "descartado").filter_map(|cr| {
        let motivo = specs::precisa_aprovacao(a, vault, &cr.comando);
        (!motivo.is_empty()).then(|| json!({"ca": cr.ca, "comando": cr.comando, "motivo": motivo,
            "pode_guardar": !specs::altera_estado(&cr.comando) && !versionado}))
    }).collect())
}

/// Corpo do diálogo de aprovação: o texto EXATO de cada comando, sem resumir nem cortar.
pub fn texto_dialogo(pend: &[Value]) -> String {
    let t = |v: &Value| v.as_str().unwrap_or("").to_string();
    let mut l = vec!["Estes comandos vêm da coluna Verificação da spec e vão rodar na pasta do projeto, com o seu usuário:".to_string(), String::new()];
    for p in pend {
        l.push(format!("{}: {}", t(&p["ca"]), t(&p["comando"])));
        l.push(format!("   ({})", t(&p["motivo"])));
        l.push(String::new());
    }
    if pend.iter().any(|p| p["pode_guardar"] != true) {
        l.push("Comando que altera estado, ou de vault versionado, não fica aprovado: o sim vale só para esta vez.".into());
    }
    l.join("\n").trim_end().to_string()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    /// só roda se nada precisa de aprovação
    Normal,
    /// aprova e guarda cada comando, depois roda
    Aprovar,
    /// o sim vale só para esta execução
    UmaVez,
}

impl Modo {
    pub fn de(t: &str) -> Result<Modo, String> {
        match t {
            "" | "normal" => Ok(Modo::Normal),
            "aprovar" => Ok(Modo::Aprovar),
            "uma" => Ok(Modo::UmaVez),
            x => Err(format!("modo desconhecido: {x}")),
        }
    }
}

/// Verifica a spec. A mesma regra da interface antiga: sem o sim do dono, nada que precise de aprovação roda.
pub fn verificar(a: &Ambiente, c: &Connection, projeto: &str, rel: &str, ca: Option<&str>, modo: Modo, ao_vivo: &mut dyn FnMut(&str, &str)) -> Result<Vec<Value>, String> {
    let (vault, spec) = caminho_spec(c, projeto, rel)?;
    let pend = pendencias(a, &vault, &spec, ca)?;
    let confirmar = match modo {
        _ if pend.is_empty() => false,
        Modo::Normal => return Err("há comandos ainda sem aprovação: aprove o texto exato ou rode só desta vez".into()),
        Modo::Aprovar => {
            if pend.iter().any(|p| p["pode_guardar"] != true) {
                return Err("este comando altera estado ou o vault é versionado: só dá para rodar desta vez".into());
            }
            for p in &pend {
                specs::aprovar(a, &vault, p["comando"].as_str().unwrap_or(""))?;
            }
            false
        }
        Modo::UmaVez => true,
    };
    specs::verificar(a, &vault, &spec, ca, confirmar, true, specs::TIMEOUT_PADRAO, ao_vivo)
}
