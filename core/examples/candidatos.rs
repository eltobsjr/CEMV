//! Somente fixtures do ensaio de reordenação. Não aceita o índice padrão.
use cemv_core::{busca, indice, vetores};
use serde_json::{json, Value};
use std::{io, path::Path};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let amb = indice::Ambiente::do_sistema();
    if amb.banco != amb.home.join("indice.db") || !amb.home.join(".ensaio-cemv").is_file() {
        return Err("execute via evals/reordenacao.py".into());
    }
    let casos: Vec<Vec<Value>> = serde_json::from_reader(io::stdin())?;
    let (c, _) = indice::indexar(&amb, false)?;
    if vetores::modelo().is_none() {
        return Err("modelo inicial indisponível".into());
    }
    let mut saida = Vec::new();
    for caso in casos {
        let q = caso[0].as_str().ok_or("consulta ausente")?;
        let hits = busca::hibrida(&c, q, 8, &busca::Filtro::default())?;
        let mut itens = vec![];
        for h in hits.iter().take(5) {
            let r = &h.row;
            if busca::visivel(r, None, false) != "completo"
                || !Path::new(&r.path).starts_with(&amb.home)
            {
                continue;
            }
            itens.push(json!([r.rel, r.title, r.text]));
        }
        saida.push(json!([q, caso[1], itens]));
    }
    println!("{}", json!(saida));
    Ok(())
}
