//! Escrita segura, travas e cópias de segurança, compartilhadas por quadro e specs.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub fn criar_pasta(p: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(p)
}

/// Trava exclusiva (flock) enquanto o valor existir. Compatível com a trava do Python.
pub fn trava(arquivo: &Path) -> std::io::Result<fs::File> {
    if let Some(pai) = arquivo.parent() {
        criar_pasta(pai)?;
    }
    let f = fs::OpenOptions::new().append(true).create(true).open(arquivo)?;
    f.lock()?;
    Ok(f)
}

/// Grava num temporário ao lado e renomeia: nunca deixa o arquivo pela metade.
pub fn gravar_atomico(destino: &Path, texto: &str, modo: u32) -> std::io::Result<()> {
    let pasta = destino.parent().unwrap_or(Path::new("."));
    let tmp = pasta.join(format!(".cemvtmp-{}-{}", std::process::id(), destino.file_name().unwrap_or_default().to_string_lossy()));
    let mut f = fs::File::create(&tmp)?;
    f.write_all(texto.as_bytes())?;
    f.sync_all()?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(modo))?;
    fs::rename(&tmp, destino)
}

pub fn modo_de(p: &Path, padrao: u32) -> u32 {
    fs::metadata(p).map(|m| m.permissions().mode() & 0o777).unwrap_or(padrao)
}

/// Copia `origem` para `pasta/prefixo<carimbo>sufixo` em modo 600 e mantém só as `manter` mais novas com o mesmo prefixo.
pub fn copia(origem: &Path, pasta: &Path, prefixo: &str, sufixo: &str, manter: usize) -> std::io::Result<PathBuf> {
    criar_pasta(pasta)?;
    let destino = pasta.join(format!("{prefixo}{}{sufixo}", chrono::Local::now().format("%Y%m%d-%H%M%S-%6f")));
    fs::copy(origem, &destino)?;
    fs::set_permissions(&destino, fs::Permissions::from_mode(0o600))?;
    let mut velhas: Vec<PathBuf> = fs::read_dir(pasta)?.flatten().map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefixo))).collect();
    velhas.sort();
    let sobra = velhas.len().saturating_sub(manter);
    for p in velhas.into_iter().take(sobra) {
        let _ = fs::remove_file(p);
    }
    Ok(destino)
}
