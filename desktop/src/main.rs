//! Janela do CEMV. Não há regra aqui: a tela chama `api` e o motor responde (`cemv_core::tela`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cemv_core::{cli_main, indice::Ambiente, tela};
use serde_json::Value;

#[tauri::command]
async fn api(op: String, p: Value) -> Result<Value, String> {
    // índice, disco e verificação de spec não rodam na thread da interface
    tauri::async_runtime::spawn_blocking(move || tela::chamar(&Ambiente::do_sistema(), &op, &p))
        .await
        .map_err(|e| e.to_string())?
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if let Some(args) = cli_main::argumentos_do_cemv(&argv) {
        std::process::exit(cli_main::principal(&args));
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![api])
        .run(tauri::generate_context!())
        .expect("não foi possível abrir a janela do CEMV");
}
