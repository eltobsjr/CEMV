//! Consulta preventiva e diário privado vinculado às provas.
use crate::{
    args::Args, checagem, disco, indice::Ambiente, perfil, sessao, solucoes, specs, vault,
};
use serde_json::{json, Value};
use std::{fs, path::Path};

pub(crate) fn sensivel(s: &str) -> bool {
    let normal = s.to_ascii_lowercase();
    !vault::segredos(s, false).is_empty()
        || ["token=", "authorization:", "api_key=", "bearer "]
            .iter()
            .any(|k| normal.contains(k))
}

fn texto(s: &str) -> Result<&str, String> {
    let s = s.trim();
    if s.is_empty() || s.len() > 2048 || s.chars().any(char::is_control) || sensivel(s) {
        return Err("texto vazio, longo ou sensível".into());
    }
    Ok(s)
}

pub fn rodar(amb: &Ambiente, cwd: &Path, a: &Args) -> Result<(), String> {
    println!("{}", serde_json::to_string_pretty(&executar(amb, cwd, a)?).unwrap());
    Ok(())
}

pub(crate) fn executar(amb: &Ambiente, cwd: &Path, a: &Args) -> Result<Value, String> {
    let v =
        sessao::achar_vault(&amb.home, cwd).ok_or("execute na raiz do projeto com manifesto")?;
    if v.is_symlink() || v.join("_secondbrain.md").is_symlink() {
        return Err("vault inválido".into());
    }
    let pasta = specs::dados(amb).join("prevencao");
    let arquivo = pasta.join(format!("{}.json", specs::slug(&v)));
    let sim = a.tem("--sim");
    let _trava = if sim {
        Some(disco::trava(&pasta.join(".trava")).map_err(|e| e.to_string())?)
    } else {
        None
    };
    let mut diario: Vec<Value> = match fs::read(&arquivo) {
        Ok(b) => serde_json::from_slice(&b).map_err(|_| "diário inválido")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(e) => return Err(e.to_string()),
    };
    let mut r = if a.pos[0] == "aprendizado" {
        a.validar_opcoes(&["--sim", "--json"])?;
        if a.pos.len() != 4 {
            return Err("use aprendizado SPEC CA TEXTO".into());
        }
        let p = specs::achar(&v, &a.pos[1])
            .filter(|p| specs::listar(&v).contains(p) && !p.is_symlink())
            .ok_or("spec local não encontrada")?;
        let sp = specs::situacao(amb, &v, Some(&p))
            .pop()
            .ok_or("spec ilegível")?;
        let cr = sp["criterios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["ca"] == a.pos[2] && c["situacao"] == "provado")
            .ok_or("critério sem prova vigente")?;
        let prova = &cr["prova"];
        json!({"registro":{"tipo":"aprendizado","spec":sp["rel"],"ca":cr["ca"],"criterio":cr["criterio"],"revisao":prova["revisao"],"commit":prova["commit"],"verificado":prova["data"],"texto":texto(&a.pos[3])?}})
    } else {
        a.validar_opcoes(&[
            "--risco",
            "--tarefa",
            "--stack",
            "--versao",
            "--condicao",
            "--padrao",
            "--excecao",
            "--sim",
            "--json",
        ])?;
        if a.pos.len() != 2 {
            return Err("use prevenir TEMA".into());
        }
        let tema = texto(&a.pos[1])?;
        let risco = a.val("--risco").unwrap_or("baixo");
        let tarefa = a.val("--tarefa").unwrap_or("feature");
        if !matches!(risco, "baixo" | "medio" | "alto")
            || !matches!(tarefa, "ajuste" | "feature" | "arquitetura")
        {
            return Err("risco ou tarefa inválida".into());
        }
        let (tamanho, prova) = perfil::tamanho(risco, tarefa);
        let hits = solucoes::recall(amb, cwd, a, &[tema.into()], usize::MAX)?;
        let padroes: Vec<_> = hits
            .iter()
            .filter(|h| h["estado"] == "padronizada")
            .collect();
        let mut alertas = checagem::sinais_de_revisao(&v);
        for h in &hits {
            if h["alerta"].is_string() || h["compatibilidade"] != "compativel" {
                alertas.push(json!({"id":h["id"],"historico":h["alerta"],"compatibilidade":h["compatibilidade"]}));
            }
        }
        let termos = crate::texto::tokens(tema);
        let relacionados: Vec<_> = diario
            .iter()
            .filter(|d| {
                let conteudo = ["tema", "criterio", "texto", "motivo"]
                    .iter()
                    .filter_map(|k| d[*k].as_str())
                    .collect::<Vec<_>>()
                    .join(" ");
                let words = crate::texto::tokens(&conteudo);
                termos.iter().any(|t| words.contains(t))
            })
            .collect();
        let mut plano = json!({"tema":tema,"tamanho":tamanho,"prova":prova,"precedentes":hits,"padroes":padroes,"alertas":alertas,"historico_local":relacionados});
        if a.tem("--padrao") || a.tem("--excecao") || sim {
            let id = a.val("--padrao").ok_or("informe --padrao")?;
            let padrao = padroes
                .iter()
                .find(|h| h["id"] == id)
                .ok_or("padrão não encontrado entre os precedentes")?;
            plano["registro"] = json!({"tipo":"excecao","tema":tema,"id":id,"revisao":padrao["revisao_id"],"compatibilidade":padrao["compatibilidade"],"motivo":texto(a.val("--excecao").unwrap_or(""))?});
        }
        plano
    };
    if sim {
        r["registro"]["data"] = json!(chrono::Utc::now().to_rfc3339());
        diario.push(r["registro"].clone());
        disco::gravar_atomico(&arquivo, &json!(diario).to_string(), 0o600)
            .map_err(|e| e.to_string())?;
    }
    r["gravado"] = json!(sim);
    Ok(r)
}
