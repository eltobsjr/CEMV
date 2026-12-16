//! Guarda de publicação: nada dos projetos do dono vai para um repositório público. Porte de `scripts/guard_publico.py`.
//! A lista de termos proibidos é montada no computador, a cada execução, e nunca é gravada no repositório.
//! Aqui a guarda falha FECHADA quando o git não responde.

use crate::indice::Ambiente;
use crate::texto::linhas;
use crate::vault::segredos;
use regex::Regex;
use rusqlite::{Connection, OpenFlags};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

type R<T> = Result<T, String>;

const PROPRIOS: &[&str] = &["secondbrain", "cemv", "global"]; // nomes do próprio plugin: podem aparecer
const EMAIL_OK: &str = "@users.noreply.github.com";
const MARCA: &str = "guard_publico";
const ARVORE_VAZIA: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const BINARIOS: &[&str] = &[".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".pdf", ".zip", ".db", ".gz", ".woff", ".woff2", ".ttf"];
/// Código de terceiros: nestas categorias, é tolerado o arquivo IDÊNTICO ao original (mesmo blob do git) e, num arquivo que
/// mudou, a linha que existe palavra por palavra no original. Linha nova ou alterada é checada por inteiro.
const LISTA_TERCEIROS: &str = "scripts/upstream-blobs.txt";
const TOLERADAS: &[&str] = &["e-mail", "caminho de pasta pessoal"];
const EXEMPLOS: &[&str] = &["user", "usuario", "nome", "name", "username", "you", "me", "seu-usuario", "seu_usuario"];
const USO: &str = "guarda de publicação: nada dos seus projetos vai para o repositório público.
  cemv guard --staged | --tree | --range A..B | --pre-push | --historico | --instalar-hook [--force]
Termos extras em ~/.local/share/cemv/denylist.txt; falsos positivos em denylist-permitidos.txt. Saída 0 sem achados, 1 com achados.";

#[derive(Clone)]
struct Achado {
    arquivo: String,
    linha: usize,
    categoria: &'static str,
    valor: String,
}

struct Regras {
    termos: Option<Regex>,
    lista: Vec<String>,
    casa: Option<Regex>,
    outra_casa: Regex,
    email: Regex,
}

fn limite(c: Option<char>) -> bool {
    !c.is_some_and(|c| c.is_ascii_alphanumeric() || ('À'..='ÿ').contains(&c))
}

fn lista(arquivo: &Path) -> Vec<String> {
    std::fs::read_to_string(arquivo).unwrap_or_default().lines().map(|l| l.split('#').next().unwrap_or("").trim().to_lowercase()).filter(|l| !l.is_empty()).collect()
}

/// Projetos do índice local mais a denylist, menos os permitidos.
fn termos_locais(a: &Ambiente) -> Vec<String> {
    let mut out = HashSet::new();
    let projetos: Vec<String> = Connection::open_with_flags(&a.banco, OpenFlags::SQLITE_OPEN_READ_ONLY).and_then(|c| {
        let mut q = c.prepare("select distinct project from notes")?;
        let v = q.query_map([], |r| r.get::<_, Option<String>>(0))?.collect::<Result<Vec<_>, _>>()?;
        Ok(v.into_iter().flatten().collect())
    }).unwrap_or_default();
    for p in projetos.iter().filter(|p| !PROPRIOS.contains(&p.to_lowercase().as_str())) {
        out.extend([p.clone(), p.replace('-', " "), p.replace('_', " "), p.replace(['-', '_'], "")].map(|v| v.to_lowercase()));
    }
    out.extend(lista(&a.dado("denylist.txt")));
    for t in lista(&a.dado("denylist-permitidos.txt")) {
        out.remove(&t);
    }
    let mut v: Vec<String> = out.into_iter().filter(|t| t.chars().count() >= 4).collect();
    v.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()).then(a.cmp(b)));
    v
}

impl Regras {
    fn novas(a: &Ambiente) -> R<Regras> {
        let lista = termos_locais(a);
        let re = |p: &str| Regex::new(p).map_err(|e| e.to_string());
        let termos = if lista.is_empty() { None } else { Some(re(&format!("(?i){}", lista.iter().map(|t| regex::escape(t)).collect::<Vec<_>>().join("|")))?) };
        let casa = a.home.to_string_lossy().into_owned();
        let casa = if casa.len() > 1 { Some(re(&format!(r"{}(?:/|\b)", regex::escape(&casa)))?) } else { None };
        Ok(Regras {
            termos,
            lista,
            casa,
            outra_casa: re(r"(?i)/(?:home|Users)/([A-Za-z0-9._-]+)/")?,
            email: re(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+")?,
        })
    }

    /// Termos como palavra inteira (o papel do lookbehind e do lookahead do Python).
    fn nomes(&self, ln: &str) -> Vec<String> {
        let (mut out, mut pos) = (Vec::new(), 0);
        let Some(rx) = &self.termos else { return out };
        while let Some(m) = rx.find_at(ln, pos) {
            let ini = m.start();
            let achado = limite(ln[..ini].chars().next_back()).then(|| {
                self.lista.iter().find_map(|t| {
                    let resto = &ln[ini..];
                    let fim = resto.char_indices().nth(t.chars().count()).map_or(resto.len(), |x| x.0);
                    (resto[..fim].to_lowercase() == *t && limite(resto[fim..].chars().next())).then_some((t.clone(), ini + fim))
                })
            }).flatten();
            match achado {
                Some((t, fim)) => {
                    out.push(t);
                    pos = fim;
                }
                None => pos = ini + ln[ini..].chars().next().map_or(1, char::len_utf8),
            }
        }
        out
    }

    /// (categoria, valor curto) de uma linha; nunca devolve a linha.
    fn na_linha(&self, ln: &str) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, String)> = self.nomes(ln).into_iter().map(|t| ("nome de projeto ou pessoa", t)).collect();
        out.extend(segredos(ln, true).into_iter().map(|r| (r, String::new())));
        if self.casa.as_ref().is_some_and(|r| r.is_match(ln)) {
            out.push(("caminho da sua pasta pessoal", String::new()));
        }
        let mut pos = 0;
        while let Some(c) = self.outra_casa.captures_at(ln, pos) {
            if !EXEMPLOS.contains(&c[1].to_lowercase().as_str()) {
                out.push(("caminho de pasta pessoal", String::new()));
                break;
            }
            pos = c.get(0).unwrap().start() + 1;
        }
        out.extend(self.email.find_iter(ln).filter(|m| !m.as_str().to_lowercase().ends_with(EMAIL_OK)).map(|_| ("e-mail", String::new())));
        out
    }
}

fn git(repo: &Path, args: &[&str]) -> R<String> {
    let o = Command::new("git").arg("-C").arg(repo).args(["-c", "core.quotePath=false"]).args(args).output().map_err(|e| format!("guarda: git não rodou: {e}"))?;
    if !o.status.success() {
        return Err(format!("guarda: `git {}` falhou, nada foi conferido: {}", args.first().unwrap_or(&""), String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn originais(repo: &Path) -> HashSet<(String, String)> {
    std::fs::read_to_string(repo.join(LISTA_TERCEIROS)).unwrap_or_default().lines().filter_map(|l| l.split_once(' ')).map(|(a, b)| (a.into(), b.into())).collect()
}

/// Linhas do arquivo como veio do projeto original (vazio se não é de terceiros ou se o blob não está no git).
fn linhas_do_original<'a>(repo: &Path, arq: &str, orig: &HashSet<(String, String)>, cache: &'a mut HashMap<String, HashSet<String>>) -> &'a HashSet<String> {
    cache.entry(arq.to_string()).or_insert_with(|| {
        let Some((blob, _)) = orig.iter().find(|(_, a)| a == arq) else { return HashSet::new() };
        git(repo, &["cat-file", "-p", blob]).map(|t| t.lines().map(String::from).collect()).unwrap_or_default()
    })
}

fn binario(arq: &str) -> bool {
    let a = arq.to_lowercase();
    BINARIOS.iter().any(|x| a.ends_with(x))
}

/// Só as linhas adicionadas, com arquivo e número da linha no destino.
fn varrer_diff(repo: &Path, args: &[&str], r: &Regras) -> R<Vec<Achado>> {
    let orig = originais(repo);
    let mut cache = HashMap::new();
    let mut todos = vec!["diff", "--no-color", "--no-ext-diff", "--no-textconv", "--unified=0", "--no-renames", "--full-index", "--src-prefix=a/", "--dst-prefix=b/"];
    todos.extend(args);
    let (mut out, mut arq, mut n, mut blob) = (Vec::new(), None::<String>, 0usize, String::new());
    let mut cabecalho = true;
    for ln in linhas(&git(repo, &todos)?) {
        if ln.starts_with("diff --git ") {
            (cabecalho, arq) = (true, None);
        } else if cabecalho && ln.starts_with("index ") {
            blob = ln.split_whitespace().nth(1).and_then(|x| x.rsplit("..").next()).unwrap_or("").into();
        } else if cabecalho && ln.starts_with("+++ ") {
            arq = ln.strip_prefix("+++ b/").map(|x| x.trim_end_matches('\t').to_string());
        } else if ln.starts_with("@@") {
            cabecalho = false;
            n = ln.split('+').nth(1).and_then(|x| x.split([',', ' ']).next()).and_then(|x| x.parse().ok()).unwrap_or(0);
        } else if let (false, Some(texto), Some(a)) = (cabecalho, ln.strip_prefix('+'), arq.as_ref().filter(|a| !binario(a))) {
            let original = orig.contains(&(blob.clone(), a.clone())) || linhas_do_original(repo, a, &orig, &mut cache).contains(texto);
            out.extend(r.na_linha(texto).into_iter().filter(|x| !(original && TOLERADAS.contains(&x.0)))
                .map(|(categoria, valor)| Achado { arquivo: a.clone(), linha: n, categoria, valor }));
            n += 1;
        }
    }
    Ok(out)
}

fn varrer_arvore(repo: &Path, r: &Regras) -> R<Vec<Achado>> {
    let orig = originais(repo);
    let mut cache = HashMap::new();
    let blobs: HashMap<String, String> = git(repo, &["ls-files", "-s"])?.lines()
        .filter_map(|l| l.split_once('\t').map(|(m, f)| (f.to_string(), m.split_whitespace().nth(1).unwrap_or("").to_string()))).collect();
    let mut out = Vec::new();
    for f in git(repo, &["ls-files"])?.lines().filter(|f| !f.is_empty() && !binario(f)) {
        let Ok(texto) = std::fs::read_to_string(repo.join(f)) else { continue };
        let identico = blobs.get(f).is_some_and(|b| orig.contains(&(b.clone(), f.to_string())));
        for (i, ln) in linhas(&texto).into_iter().enumerate() {
            let original = identico || linhas_do_original(repo, f, &orig, &mut cache).contains(ln);
            out.extend(r.na_linha(ln).into_iter().filter(|x| !(original && TOLERADAS.contains(&x.0)))
                .map(|(categoria, valor)| Achado { arquivo: f.into(), linha: i + 1, categoria, valor }));
        }
    }
    Ok(out)
}

fn barrar(achados: &[Achado], onde: &str) -> i32 {
    if achados.is_empty() {
        return 0;
    }
    println!("BLOQUEADO ({onde}): {} achado(s) de dado pessoal ou nome de projeto no que iria para o repositório público.", achados.len());
    for a in achados.iter().take(40) {
        let valor = if a.valor.is_empty() { String::new() } else { format!(": {}", a.valor) };
        println!("  {}:{}  [{}{valor}]", a.arquivo, a.linha, a.categoria);
    }
    if achados.len() > 40 {
        println!("  … e mais {}", achados.len() - 40);
    }
    println!("Troque por um exemplo fictício. Palavra comum que é falso positivo vai em ~/.local/share/cemv/denylist-permitidos.txt.");
    1
}

fn instalar_hooks(repo: &Path, forcar: bool) -> R<i32> {
    use std::os::unix::fs::PermissionsExt;
    let e = |x: std::io::Error| x.to_string();
    let pasta: PathBuf = repo.join(git(repo, &["rev-parse", "--git-path", "hooks"])?.trim());
    std::fs::create_dir_all(&pasta).map_err(e)?;
    let eu = std::env::current_exe().map_err(e)?;
    let eu = eu.to_string_lossy();
    if eu.contains(['"', '$', '`', '\\']) {
        return Err("guarda: o caminho do binário tem caracteres que o hook não suporta".into());
    }
    let mut feitos = Vec::new();
    for (nome, modo) in [("pre-commit", "--staged"), ("pre-push", "--pre-push")] {
        let alvo = pasta.join(nome);
        if alvo.exists() && !String::from_utf8_lossy(&std::fs::read(&alvo).map_err(e)?).contains(MARCA) {
            if !forcar {
                println!("já existe um hook {nome} que não é desta guarda; nada foi alterado (use --force para substituir, com cópia .bak)");
                continue;
            }
            std::fs::rename(&alvo, pasta.join(format!("{nome}.bak"))).map_err(e)?;
        }
        // sem o binário, o `exec` falha e o git barra: nunca passa sem conferir
        let pre: String = crate::cli_main::prefixo_do_executavel().iter().map(|p| format!("{p} ")).collect();
        let hook = format!("#!/bin/sh\n# {MARCA}: barra dado pessoal e nome de projeto antes de ir para o repositório público\nG=\"{eu}\"\n[ -x \"$G\" ] || {{ G=\"$HOME/.local/share/cemv/bin/cemv\"; PRE=; }}\n[ -x \"$G\" ] || {{ G=cemv; PRE=; }}\nexec \"$G\" ${{PRE-{pre}}}guard {modo}\n");
        std::fs::write(&alvo, hook).map_err(e)?;
        std::fs::set_permissions(&alvo, std::fs::Permissions::from_mode(0o755)).map_err(e)?;
        feitos.push(nome);
    }
    if !feitos.is_empty() {
        println!("hooks instalados (locais, não versionados): {}", feitos.join(", "));
    }
    Ok(0)
}

/// Devolve o código de saída. `args` são os argumentos depois de `guard`.
pub fn rodar(a: &Ambiente, args: &[String], cwd: &Path) -> R<i32> {
    let modo = args.first().map(String::as_str).unwrap_or("");
    if ["", "-h", "--help"].contains(&modo) {
        println!("{USO}");
        return Ok(0);
    }
    let repo = std::env::var("GUARD_REPO").ok().filter(|v| !v.is_empty()).map(PathBuf::from)
        .or_else(|| git(cwd, &["rev-parse", "--show-toplevel"]).ok().map(|x| PathBuf::from(x.trim())))
        .unwrap_or_else(|| cwd.into());
    if modo == "--instalar-hook" {
        return instalar_hooks(&repo, args.iter().any(|x| x == "--force"));
    }
    let r = Regras::novas(a)?;
    Ok(match (modo, args.get(1)) {
        ("--staged", _) => barrar(&varrer_diff(&repo, &["--cached"], &r)?, "commit"),
        ("--tree", _) => {
            let achados = varrer_arvore(&repo, &r)?;
            if achados.is_empty() {
                println!("árvore limpa{}", if r.termos.is_some() { "" } else { " (sem lista local de termos: só padrões genéricos)" });
            }
            barrar(&achados, "árvore")
        }
        ("--range", Some(i)) if !i.starts_with('-') => barrar(&varrer_diff(&repo, &[i], &r)?, "intervalo"),
        ("--pre-push", _) => {
            let mut entrada = String::new();
            std::io::stdin().read_to_string(&mut entrada).map_err(|e| e.to_string())?;
            let mut achados = Vec::new();
            let zero = |s: &str| s.chars().all(|c| c == '0');
            for p in entrada.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|p| p.len() >= 4 && !zero(p[1])) {
                if zero(p[3]) {
                    // ramo novo: tudo o que ainda não está em nenhum remoto
                    for sha in git(&repo, &["rev-list", p[1], "--not", "--remotes"])?.split_whitespace().rev() {
                        achados.extend(varrer_diff(&repo, &[&format!("{sha}^!")], &r)?);
                    }
                } else {
                    achados.extend(varrer_diff(&repo, &[&format!("{}..{}", p[3], p[1])], &r)?);
                }
            }
            barrar(&achados, "push")
        }
        ("--historico", _) => {
            let todos = git(&repo, &["rev-list", "--all"])?;
            let mut res = Vec::new();
            for sha in todos.split_whitespace() {
                let pai = if git(&repo, &["rev-parse", "-q", "--verify", &format!("{sha}^")]).is_ok() { format!("{sha}^") } else { ARVORE_VAZIA.into() };
                let achados = varrer_diff(&repo, &[&pai, sha], &r)?;
                if !achados.is_empty() {
                    res.push((&sha[..7], achados));
                }
            }
            println!("{} commit(s) de {} têm achados (só relatório).", res.len(), todos.split_whitespace().count());
            for (sha, x) in res {
                let arquivos: HashSet<&str> = x.iter().map(|a| a.arquivo.as_str()).collect();
                println!("- {sha}: {} achado(s) em {} arquivo(s)", x.len(), arquivos.len());
            }
            0
        }
        _ => {
            println!("opção desconhecida; use --help");
            2
        }
    })
}
