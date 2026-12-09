//! Imprime o JSON que a tela do Quadro recebe. Uso: cargo run --example dump_quadro_ui <home> [projeto]
use cemv_core::{indice::*, quadro_ui};

fn main() {
    let mut a = std::env::args().skip(1);
    let home = std::path::PathBuf::from(a.next().expect("home"));
    let projeto = a.next().filter(|p| !p.is_empty());
    let amb = Ambiente { banco: home.join("indice.db"), home };
    let (c, _) = indexar(&amb, false).unwrap();
    println!("{}", quadro_ui::dados_agora(&amb, &c, projeto.as_deref()).unwrap());
}
