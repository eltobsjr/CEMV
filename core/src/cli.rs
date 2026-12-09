//! O que os subcomandos do `cemv` têm em comum: a trava de privacidade e o JSON de saída.

use crate::busca::detectar_projeto;
use crate::{indice, specs, vault};
use rusqlite::Connection;
use serde_json::Value;
use std::path::Path;

pub fn json_bonito(v: &Value) -> String {
    let mut buf = Vec::new();
    let f = serde_json::ser::PrettyFormatter::with_indent(b" ");
    serde::Serialize::serialize(v, &mut serde_json::Serializer::with_formatter(&mut buf, f)).unwrap();
    String::from_utf8(buf).unwrap()
}

/// O projeto é aberto a quem está fora dele? Sem nota no índice ou com qualquer nota restrita, não.
fn aberto(c: &Connection, projeto: &str) -> bool {
    c.query_row("select not exists(select 1 from notes where project=?1 and coalesce(policy,'')!='completo')", [projeto], |r| r.get(0)).unwrap_or(false)
}

/// Texto de projeto restrito só sai quando se está na pasta dele (ou o dono pede `--sem-politica`).
pub fn liberar(c: &Connection, projeto: &str, cwd: &Path, sem_politica: bool) -> Result<(), String> {
    if sem_politica || detectar_projeto(c, cwd).map_err(|e| e.to_string())?.as_deref() == Some(projeto) || aberto(c, projeto) {
        return Ok(());
    }
    Err(format!("`{projeto}` é um vault restrito: rode na pasta dele (ou, se for você, acrescente --sem-politica)"))
}

/// A mesma regra para quem aponta o vault pelo caminho: vale o manifesto vivo; ilegível conta como restrito.
pub fn liberar_vault(v: &Path, cwd: &Path, sem_politica: bool) -> Result<(), String> {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
    if sem_politica || real(cwd).starts_with(real(&specs::pasta_projeto(v)))
        || indice::ler_manifesto(v).is_ok_and(|m| vault::politica(&m.sens, &m.crossmem) == "completo") {
        return Ok(());
    }
    Err("este vault é restrito: rode na pasta do projeto dele (ou, se for você, acrescente --sem-politica)".into())
}
