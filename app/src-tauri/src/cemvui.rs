// SPDX-License-Identifier: GPL-3.0-or-later
//! Telas do CEMV no app: só leitura, sobre o motor `cemv-core`.

use cemv_core::{indice, mapa, painel, quadro, quadro_ui, specs};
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

/// Gera o mapa entre projetos (só títulos e ligações) e devolve a pasta, para o app abrir como vault.
#[tauri::command(async)]
pub fn cemv_mapa() -> Result<String, String> {
    let a = indice::Ambiente::do_sistema();
    let (c, _) = indice::indexar(&a, false).map_err(|e| e.to_string())?;
    let destino = a.dado("mapa");
    mapa::exportar(&c, &destino)?;
    let grafo = destino.join(".obsidian/graph.json");
    // uma cor por projeto; se você ajustar o grafo, o seu arquivo é mantido
    if !grafo.exists() {
        const CORES: [u32; 10] = [0x8aadf4, 0xa6da95, 0xeed49f, 0xf5a97f, 0xed8796, 0xc6a0f6, 0x8bd5ca, 0xf5bde6, 0x91d7e3, 0xb7bdf8];
        let mut pastas: Vec<String> = std::fs::read_dir(&destino).map_err(|e| e.to_string())?.flatten()
            .filter(|x| x.path().is_dir()).map(|x| x.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
        pastas.sort();
        let grupos: Vec<Value> = pastas.iter().enumerate()
            .map(|(i, p)| json!({"query": format!("path:\"{p}/\""), "color": {"a": 1, "rgb": CORES[i % CORES.len()]}})).collect();
        std::fs::create_dir_all(destino.join(".obsidian")).map_err(|e| e.to_string())?;
        std::fs::write(grafo, json!({"colorGroups": grupos}).to_string()).map_err(|e| e.to_string())?;
    }
    Ok(destino.to_string_lossy().into_owned())
}

/// Cartões e calendário do Quadro. `projeto` vazio = todos os projetos.
#[tauri::command(async)]
pub fn cemv_quadro(projeto: String) -> Result<Value, String> {
    let a = indice::Ambiente::do_sistema();
    let (c, _) = indice::indexar(&a, false).map_err(|e| e.to_string())?;
    quadro_ui::dados_agora(&a, &c, Some(projeto.as_str()).filter(|p| !p.is_empty()))
}

/// Uma ação do Quadro (mover, planejar, prazo, criar, descartar em lote). Quem grava é o motor, com as mesmas travas do `cemv board`.
#[tauri::command(async)]
pub fn cemv_quadro_acao(msg: Value, confirmo: bool) -> Result<Value, String> {
    let a = indice::Ambiente::do_sistema();
    let c = indice::conectar(&a).map_err(|e| e.to_string())?;
    quadro_ui::acao_agora(&a, &c, &msg, confirmo)
}

/// Pasta do vault de um projeto, para abrir a nota de um cartão.
#[tauri::command(async)]
pub fn cemv_vault(projeto: String) -> Result<String, String> {
    let c = indice::conectar(&indice::Ambiente::do_sistema()).map_err(|e| e.to_string())?;
    quadro::vault_de(&c, &projeto).map(|v| v.to_string_lossy().into_owned()).ok_or_else(|| "projeto desconhecido".into())
}
