//! Descoberta de vaults, política de privacidade e detecção de segredos. Porte de `scripts/_vault.py` e `xmem.py`.
//! A privacidade falha FECHADA: sensibilidade desconhecida vira `alta` e crossmem desconhecido vira `nenhum`.

use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const PRUNE: &[&str] = &[".venv", "Downloads", "Pods", "__pycache__", "backups-cemv", "backups-secondbrain", "build", "dart_tool", "dist", "games", "node_modules", "snap", "target", "venv"];
const SKIP_DIRS: &[&str] = &[".obsidian", ".git", ".trash", "node_modules", "imports"];

#[derive(Debug, PartialEq)]
pub struct Manifesto {
    pub perfil: Option<String>,
    pub sens: String,
    pub crossmem: String,
    pub tdd_hook: String,
    pub quadro_modo: String,
    pub backup: String,
    pub versionado: String,
    pub quadro: String,
    pub global: bool,
    pub invalidos: Vec<String>,
    pub quadro_alerta: String,
    pub quadro_capacidade: String,
}

/// `"Alta"  # comentário` -> `alta`.
fn valor_yaml(raw: &str) -> String {
    let mut v = raw.split(" #").next().unwrap_or("").trim();
    let b = v.as_bytes();
    if b.len() >= 2 && b[0] == b[b.len() - 1] && (b[0] == b'"' || b[0] == b'\'') {
        v = v[1..v.len() - 1].trim();
    }
    v.to_lowercase()
}

pub fn manifesto(texto: &str) -> Manifesto {
    static FM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\r?\n(.*?)\r?\n---").unwrap());
    // o Python abre em modo texto: CRLF e CR viram LF
    let texto = texto.replace("\r\n", "\n").replace('\r', "\n");
    let corpo = FM.captures(&texto).map(|c| c.get(1).unwrap().as_str()).unwrap_or("");
    let g = |chave: &str, padrao: &str| -> String {
        let re = Regex::new(&format!(r"(?m)^{chave}:[ \t]*(.*?)[ \t]*$")).unwrap();
        let v = re.captures(corpo).map(|c| valor_yaml(&c[1])).unwrap_or_default();
        if v.is_empty() { padrao.to_string() } else { v }
    };
    let mut invalidos = Vec::new();
    let mut invalido = |chave: &str, v: &str| invalidos.push(format!("{chave}: '{v}'"));
    let perfil = g("perfil", "");
    let perfil = match perfil.as_str() {
        "" => None,
        p if crate::perfil::PERFIS.contains(&p) => Some(perfil),
        _ => { invalido("perfil", &perfil); None }
    };
    let mut sens = g("sensibilidade", "normal");
    if !["normal", "baixa", "media", "alta"].contains(&sens.as_str()) {
        invalido("sensibilidade", &sens);
        sens = "alta".into();
    }
    let mut crossmem = g("crossmem", "");
    if !["", "completo", "titulos", "nenhum"].contains(&crossmem.as_str()) {
        invalido("crossmem", &crossmem);
        crossmem = "nenhum".into();
    }
    let mut tdd_hook = g("tdd-hook", "false");
    if tdd_hook != "true" && tdd_hook != "false" {
        invalido("tdd-hook", &tdd_hook);
        tdd_hook = "false".into();
    }
    let qraw = g("quadro", "true");
    let quadro_modo = match qraw.as_str() {
        "true" | "derivado" | "false" => "derivado",
        "off" => "off",
        "manual" => "manual",
        _ => {
            invalido("quadro", &qraw);
            "manual"
        }
    };
    Manifesto {
        perfil,
        sens,
        crossmem,
        tdd_hook,
        quadro_modo: quadro_modo.into(),
        backup: g("backup", "true"),
        versionado: g("versionado", "false"),
        quadro: qraw,
        global: g("tipo-vault", "") == "global",
        invalidos,
        quadro_alerta: g("quadro-alerta", ""),
        quadro_capacidade: g("quadro-capacidade", ""),
    }
}

/// completo = conteúdo visível a outros projetos; titulos = só título e caminho; nenhum = invisível.
pub fn politica(sens: &str, declarado: &str) -> &'static str {
    match declarado {
        "completo" => "completo",
        "titulos" => "titulos",
        "nenhum" => "nenhum",
        _ if sens == "alta" => "titulos",
        _ => "completo",
    }
}

static SEGREDOS: LazyLock<Vec<(Regex, &str, bool)>> = LazyLock::new(|| {
    [
        (r"AKIA[0-9A-Z]{16}", "chave AWS", true),
        (r"-----BEGIN (?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----", "chave privada", true),
        (r"gh[pousr]_[A-Za-z0-9]{30,}", "token do GitHub", true),
        (r"github_pat_[A-Za-z0-9_]{22,}", "token fino do GitHub", true),
        (r"xox[baprs]-[A-Za-z0-9\-]{10,}", "token do Slack", true),
        (r"Bearer [A-Za-z0-9_\-.]{20,}", "token Bearer", true),
        // o grupo faz o papel do lookbehind do Python
        (r"(?:^|[^A-Za-z0-9])sk-[A-Za-z0-9_\-]{32,}", "chave de API", true),
        (r"(?i)(password|senha)\s*[:=]\s*[^\s]{6,}", "senha em texto", false),
        (r"(?i)secret\s*[:=]\s*[^\s]{6,}", "segredo em texto", false),
        (r"\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b", "cartão de crédito", false),
    ]
    .into_iter()
    .map(|(p, d, alta)| (Regex::new(p).unwrap(), d, alta))
    .collect()
});

/// Descrições dos padrões encontrados (nunca o valor). `so_alta` é o modo da guarda de publicação.
pub fn segredos(texto: &str, so_alta: bool) -> Vec<&'static str> {
    SEGREDOS.iter().filter(|(re, _, alta)| (!so_alta || *alta) && re.is_match(texto)).map(|s| s.1).collect()
}

/// (subpastas que não são link, arquivos), em ordem de nome.
fn listar(dir: &Path) -> (Vec<String>, Vec<String>) {
    let (mut dirs, mut arqs) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let nome = e.file_name().to_string_lossy().into_owned();
        if e.path().is_dir() {
            if e.file_type().is_ok_and(|t| !t.is_symlink()) {
                dirs.push(nome);
            }
        } else {
            arqs.push(nome);
        }
    }
    dirs.sort();
    arqs.sort();
    (dirs, arqs)
}

pub fn achar_vaults(raiz: &Path, profundidade: usize, ignorar_extra: &HashSet<String>) -> Vec<PathBuf> {
    fn desce(d: &Path, nivel: usize, max: usize, extra: &HashSet<String>, out: &mut Vec<PathBuf>) {
        if d.to_string_lossy().ends_with("SecondBrain") && d.join("_secondbrain.md").is_file() {
            out.push(d.to_path_buf());
            return;
        }
        if nivel >= max {
            return;
        }
        for x in listar(d).0 {
            if !x.starts_with('.') && !PRUNE.contains(&x.as_str()) && !extra.contains(&x) {
                desce(&d.join(x), nivel + 1, max, extra, out);
            }
        }
    }
    let mut out = Vec::new();
    desce(raiz, 0, profundidade, ignorar_extra, &mut out);
    out.sort_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
    out
}

pub fn arquivos_md(raiz: &Path) -> Vec<PathBuf> {
    fn desce(d: &Path, out: &mut Vec<PathBuf>) {
        let (dirs, arqs) = listar(d);
        out.extend(arqs.iter().filter(|f| f.ends_with(".md") && !["README.md", "_secondbrain.md", "INDEX.md"].contains(&f.as_str())).map(|f| d.join(f)));
        for x in dirs.iter().filter(|x| !x.starts_with('.') && !SKIP_DIRS.contains(&x.as_str())) {
            desce(&d.join(x), out);
        }
    }
    let mut out = Vec::new();
    desce(raiz, &mut out);
    out
}
