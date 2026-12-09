//! Repositórios git de um projeto (manifesto `repos:` ou detecção). Porte de `_vault.read_repos`.

use crate::nota;
use crate::texto::linhas;
use regex::Regex;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::LazyLock;

pub struct Repo {
    pub caminho: PathBuf,
    pub papel: String,
    pub valido: bool,
    pub aviso: Option<String>,
}

fn repo_valido(p: &Path) -> bool {
    Command::new("git").arg("-C").arg(p).args(["rev-parse", "--git-dir"]).output().is_ok_and(|o| o.status.success())
}

fn normalizar(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            x => out.push(x),
        }
    }
    out
}

/// Repositórios git até 2 níveis abaixo da pasta do projeto, fora do vault.
pub fn detectar(proj: &Path, vault: &Path) -> Vec<Repo> {
    fn desce(d: &Path, proj: &Path, vault: &Path, nivel: usize, out: &mut Vec<Repo>) {
        if d == vault {
            return;
        }
        if d.join(".git").exists() {
            let referencia = d.strip_prefix(proj).ok().is_some_and(|r| r.components().any(|c| ["referencias", "references", "referencia"].iter().any(|n| c.as_os_str() == *n)));
            let valido = repo_valido(d);
            out.push(Repo { caminho: d.into(), papel: if referencia { "referencia" } else { "ativo" }.into(), valido, aviso: None });
            if valido {
                return;
            }
        }
        if nivel >= 2 {
            return;
        }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !["node_modules", ".git", "build", "target", ".venv", "venv"].contains(&n.as_str()) && !n.ends_with("SecondBrain") {
                desce(&e.path(), proj, vault, nivel + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    desce(proj, proj, vault, 0, &mut out);
    out.sort_by(|a, b| a.caminho.as_os_str().cmp(b.caminho.as_os_str()));
    out
}

pub fn ler(vault: &Path) -> Vec<Repo> {
    static FM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---").unwrap());
    static SEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^repos:\s*(#.*)?$").unwrap());
    static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s+-\s+(?:"([^"]+)"|'([^']+)'|(\S+))(?:\s+(ativo|referencia))?\s*(#.*)?$"#).unwrap());
    let vault = std::path::absolute(vault).unwrap_or_else(|_| vault.into());
    let proj = vault.parent().unwrap_or(&vault).to_path_buf();
    let texto = nota::ler_arquivo(&vault.join("_secondbrain.md")).unwrap_or_default();
    let mut decl = Vec::new();
    if let Some(fm) = FM.captures(&texto) {
        let mut dentro = false;
        for ln in linhas(&fm[1]) {
            if SEC.is_match(ln) {
                dentro = true;
                continue;
            }
            if !ln.is_empty() && !ln.starts_with([' ', '\t']) {
                dentro = false;
            }
            if let Some(m) = dentro.then(|| ITEM.captures(ln)).flatten() {
                let caminho = m.get(1).or(m.get(2)).or(m.get(3)).unwrap().as_str().to_string();
                decl.push((caminho, m.get(4).map_or("ativo", |x| x.as_str()).to_string()));
            }
        }
    }
    if decl.is_empty() {
        return detectar(&proj, &vault);
    }
    decl.into_iter().map(|(rel, papel)| {
        let p = normalizar(&proj.join(&rel));
        // absoluto ou `../` que sai da pasta do projeto não vale: o manifesto pode ser alheio
        let aviso = if Path::new(&rel).is_absolute() || !p.starts_with(&proj) {
            Some(format!("fora da pasta do projeto: {rel}"))
        } else if !p.join(".git").exists() {
            Some(format!("não é um repositório git (sem .git): {rel}"))
        } else {
            None
        };
        let valido = aviso.is_none() && repo_valido(&p);
        Repo { caminho: p, papel, valido, aviso }
    }).collect()
}
