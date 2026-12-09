//! O comando `cemv`. Toda a lógica está em `cemv_core::cli_main`, compartilhada com o app.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(cemv_core::cli_main::principal(&args));
}
