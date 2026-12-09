// SPDX-License-Identifier: GPL-3.0-or-later
//! Telas do CEMV no app: só leitura, sobre o motor `cemv-core`.

use cemv_core::{indice, painel, quadro, specs};
use serde_json::{json, Value};

/// Atualiza o índice e lista os projetos.
#[tauri::command(async)]
pub fn cemv_projetos() -> Result<Vec<String>, String> {
    let (c, _) = indice::indexar(&indice::Ambiente::do_sistema(), false).map_err(|e| e.to_string())?;
    let mut st = c.prepare("select distinct project from notes where project not like '\\_%' escape '\\' order by 1").map_err(|e| e.to_string())?;
    let nomes = st.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    Ok(nomes)
}

/// Início, quadro e specs de um projeto. O projeto pedido é o "atual" para as regras de privacidade.
#[tauri::command(async)]
pub fn cemv_projeto(projeto: String) -> Result<Value, String> {
    let a = indice::Ambiente::do_sistema();
    let c = indice::conectar(&a).map_err(|e| e.to_string())?;
    let vault = quadro::vault_de(&c, &projeto).ok_or("projeto desconhecido")?;
    let inicio = painel::texto(&painel::dados(&a, &c, &projeto, None)?);
    let cartoes = quadro::montar(&a, &c, Some(&projeto), Some(&projeto), false)?;
    let colunas: Vec<Value> = quadro::COLUNAS.iter().filter(|(k, _)| *k != "descartado").map(|(k, rotulo)| {
        let da_coluna: Vec<&str> = cartoes.iter().filter(|x| quadro::s(x, "status") == *k).map(|x| quadro::s(x, "titulo")).collect();
        json!({"rotulo": rotulo, "total": da_coluna.len(), "cartoes": da_coluna.iter().take(50).collect::<Vec<_>>()})
    }).collect();
    Ok(json!({"inicio": inicio, "colunas": colunas, "specs": specs::situacao(&a, &vault, None)}))
}
