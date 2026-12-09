//! O comando `cemv`. Toda a lógica está em `cemv_core::cli_main`, compartilhada com o app.
//! Aceita também `cemv-bin cemv <comando>` (o lançador `cemv` chama o binário instalado assim, seja ele este ou o app).

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let args = cemv_core::cli_main::argumentos_do_cemv(&argv).unwrap_or_else(|| argv.iter().skip(1).cloned().collect());
    std::process::exit(cemv_core::cli_main::principal(&args));
}
