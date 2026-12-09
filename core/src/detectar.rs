//! O que o projeto já tem (linguagens, testes, CI, linters, documentação, monorepo e tipo). Porte de `scripts/detectar.py`.
//! Só lê arquivos; não roda nada.

use crate::args::Args;
use crate::cli::json_bonito;
use indexmap::IndexSet;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

const PULAR: &[&str] = &[".git", "node_modules", ".venv", "venv", "__pycache__", "build", "dist", "target", ".dart_tool", ".next", "vendor", ".gradle"];
const MANIFESTOS: &[&str] = &["package.json", "pyproject.toml", "requirements.txt", "setup.py", "pubspec.yaml", "go.mod", "Cargo.toml", "pom.xml",
    "build.gradle", "build.gradle.kts", "Gemfile"];
const MAX_PASTAS: usize = 600;
const PROFUNDIDADE: usize = 2;
const PROFUNDIDADE_JVM: usize = 3;

fn re(p: &str) -> Regex {
    Regex::new(p).unwrap()
}

fn ler(p: &Path) -> String {
    std::fs::read(p).map(|b| String::from_utf8_lossy(&b).chars().take(200_000).collect()).unwrap_or_default()
}

fn nomes(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

fn pacote_json(d: &Path) -> Value {
    serde_json::from_str(&ler(&d.join("package.json"))).unwrap_or(Value::Null)
}

/// Pastas de pacote de um monorepo.
fn pacotes(raiz: &Path, pkg: &Value) -> Vec<String> {
    let ws = &pkg["workspaces"];
    let ws = if ws.is_object() { &ws["packages"] } else { ws };
    let mut padroes: Vec<String> = ws.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
    let pnpm = ler(&raiz.join("pnpm-workspace.yaml"));
    padroes.extend(re(r#"(?m)^\s*-\s*['"]?([^'"\n]+)['"]?\s*$"#).captures_iter(&pnpm).map(|c| c[1].to_string()));
    if padroes.is_empty() {
        padroes = ["apps/*", "packages/*", "services/*"].map(String::from).into();
    }
    let mut out = BTreeSet::new();
    for p in padroes {
        let base = p.trim_end_matches(['/', '*']);
        let d = if base.is_empty() { raiz.to_path_buf() } else { raiz.join(base) };
        if !d.is_dir() {
            continue;
        }
        let alvos: Vec<PathBuf> = if p.ends_with('*') { nomes(&d).iter().map(|f| d.join(f)).collect() } else { vec![d] };
        for alvo in alvos {
            if ["package.json", "pyproject.toml", "pubspec.yaml", "go.mod", "Cargo.toml"].iter().any(|m| alvo.join(m).is_file()) {
                out.insert(relativo(&alvo, raiz));
            }
        }
    }
    out.into_iter().collect()
}

fn relativo(p: &Path, raiz: &Path) -> String {
    let r = p.strip_prefix(raiz).unwrap_or(p).to_string_lossy().into_owned();
    if r.is_empty() { ".".into() } else { r }
}

fn make_test(d: &Path) -> bool {
    re(r"(?m)^test\s*:").is_match(&ler(&d.join("Makefile")))
}

fn tem_manifesto(d: &Path) -> bool {
    MANIFESTOS.iter().any(|m| d.join(m).is_file()) || make_test(d)
}

/// Pastas abaixo da raiz com manifesto próprio (ignora dependências, build e vaults).
fn subprojetos(raiz: &Path) -> Vec<String> {
    let (mut out, mut fila, mut vistos) = (Vec::new(), VecDeque::from([(raiz.to_path_buf(), 0)]), 0);
    while let Some((d, nivel)) = fila.pop_front() {
        if vistos >= MAX_PASTAS {
            break;
        }
        vistos += 1;
        let multimodulo = ler(&d.join("pom.xml")).contains("<modules>");
        let jvm = ["pom.xml", "build.gradle", "build.gradle.kts"].iter().any(|m| d.join(m).is_file());
        if nivel > 0 && if nivel <= PROFUNDIDADE { tem_manifesto(&d) } else { jvm } {
            out.push(relativo(&d, raiz));
            if d.join("pubspec.yaml").is_file() || multimodulo {
                continue;
            }
        }
        if nivel >= PROFUNDIDADE_JVM || multimodulo {
            continue;
        }
        let mut filhos: Vec<String> = std::fs::read_dir(&d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|f| !PULAR.contains(&f.as_str()) && !f.starts_with('.') && !f.ends_with("SecondBrain")).collect();
        filhos.sort();
        fila.extend(filhos.into_iter().map(|f| (d.join(f), nivel + 1)));
    }
    out
}

fn analisar(raiz: &Path) -> Value {
    let existe = |r: &str| raiz.join(r).exists();
    let pkg = pacote_json(raiz);
    let pyproj = ler(&raiz.join("pyproject.toml"));
    let pubspec = ler(&raiz.join("pubspec.yaml"));
    let reqs = ler(&raiz.join("requirements.txt")) + &pyproj;
    let pacotes = pacotes(raiz, &pkg);
    let workspaces = pkg["workspaces"].as_array().is_some_and(|a| !a.is_empty()) || pkg["workspaces"].as_object().is_some_and(|o| !o.is_empty());
    let monorepo = pacotes.len() >= 2 || workspaces || ["pnpm-workspace.yaml", "turbo.json", "nx.json", "lerna.json"].iter().any(|f| existe(f));
    let mut deps: BTreeSet<String> = BTreeSet::new();
    for d in std::iter::once(String::new()).chain(pacotes.iter().cloned()) {
        let pk = pacote_json(&raiz.join(d));
        for k in ["dependencies", "devDependencies", "peerDependencies"] {
            deps.extend(pk[k].as_object().into_iter().flatten().map(|x| x.0.clone()));
        }
    }
    let dep = |n: &str| deps.contains(n);
    let mut ling: Vec<&str> = [("javascript", &["package.json"][..]), ("python", &["pyproject.toml", "requirements.txt", "setup.py"]), ("dart", &["pubspec.yaml"]),
        ("go", &["go.mod"]), ("rust", &["Cargo.toml"]), ("java", &["pom.xml", "build.gradle", "build.gradle.kts"]), ("ruby", &["Gemfile"])]
        .iter().filter(|(_, m)| m.iter().any(|m| existe(m))).map(|x| x.0).collect();
    if existe("tsconfig.json") || dep("typescript") {
        ling.iter_mut().filter(|l| **l == "javascript").for_each(|l| *l = "typescript");
    }
    let tem = |l: &str| ling.contains(&l);
    let flutter = pubspec.contains("flutter");

    let mut testes: Vec<Value> = Vec::new();
    let mut teste = |f: &str, c: &str| testes.push(json!({"ferramenta": f, "comando": c}));
    if make_test(raiz) {
        teste("make", "make test");
    }
    if flutter {
        teste("flutter test", "flutter test");
    } else if !pubspec.is_empty() {
        teste("dart test", "dart test");
    }
    if reqs.contains("pytest") || pyproj.contains("[tool.pytest") || existe("pytest.ini") || existe("conftest.py") {
        teste("pytest", "python3 -m pytest -q");
    } else if tem("python") && (existe("tests") || existe("test")) {
        teste("unittest", &format!("python3 -m unittest discover -s {}", if existe("tests") { "tests" } else { "test" }));
    }
    if let Some(t) = pkg["scripts"]["test"].as_str().filter(|t| !t.is_empty() && !t.contains("no test specified")) {
        let f = ["vitest", "jest", "mocha", "playwright"].into_iter().find(|f| dep(f) || t.contains(f)).unwrap_or("npm test");
        teste(f, "npm test");
    }
    if tem("go") {
        teste("go test", "go test ./...");
    }
    if tem("rust") {
        teste("cargo test", "cargo test");
    }
    if existe("pom.xml") {
        testes.push(json!({"ferramenta": "maven", "comando": "mvn -q test", "pesado": true}));
    } else if existe("build.gradle") || existe("build.gradle.kts") {
        testes.push(json!({"ferramenta": "gradle", "comando": "./gradlew test", "pesado": true}));
    }
    if tem("ruby") {
        let (f, c) = if existe("spec") { ("rspec", "bundle exec rspec") } else { ("rake test", "bundle exec rake test") };
        testes.push(json!({"ferramenta": f, "comando": c}));
    }

    let mut ci: Vec<String> = nomes(&raiz.join(".github/workflows")).into_iter().filter(|f| f.ends_with(".yml") || f.ends_with(".yaml"))
        .map(|f| format!(".github/workflows/{f}")).collect();
    ci.extend([".gitlab-ci.yml", ".circleci/config.yml", "azure-pipelines.yml", "Jenkinsfile", "bitbucket-pipelines.yml", ".travis.yml"]
        .iter().filter(|f| existe(f)).map(|f| f.to_string()));

    let na_raiz = nomes(raiz);
    let comeca = |p: &[&str]| na_raiz.iter().any(|f| p.iter().any(|p| f.starts_with(p)));
    let linters: Vec<&str> = [
        (pyproj.contains("[tool.ruff") || existe("ruff.toml") || existe(".ruff.toml"), "ruff"),
        (pyproj.contains("[tool.mypy") || existe("mypy.ini"), "mypy"),
        (existe(".flake8"), "flake8"),
        (dep("eslint") || comeca(&[".eslintrc", "eslint.config"]), "eslint"),
        (dep("prettier") || comeca(&[".prettierrc"]), "prettier"),
        (tem("typescript"), "tsc --noEmit"),
        (flutter || existe("analysis_options.yaml"), if flutter { "flutter analyze" } else { "dart analyze" }),
        (tem("go"), "go vet"),
        (tem("rust"), "cargo clippy"),
    ].into_iter().filter(|x| x.0).map(|x| x.1).collect();

    let mut docs: Vec<String> = ["README.md", "CONTRIBUTING.md", "CHANGELOG.md", "ARCHITECTURE.md", "CLAUDE.md", "AGENTS.md"].iter()
        .filter(|f| existe(f)).map(|f| f.to_string()).collect();
    docs.extend(["docs", "doc", "adr", "docs/adr"].iter().filter(|d| raiz.join(d).is_dir()).map(|d| format!("{d}/")));
    if na_raiz.iter().any(|d| d.ends_with("SecondBrain") && raiz.join(d).join("_secondbrain.md").is_file()) {
        docs.push("vault SecondBrain existente".into());
    }

    let texto_deps = format!("{} {}", deps.iter().cloned().collect::<Vec<_>>().join(" "), reqs.to_lowercase());
    let banco = re(r"prisma|typeorm|sequelize|drizzle|knex|mongoose|pg\b|mysql|sqlalchemy|django|psycopg|supabase|sqlite3?\b|activerecord|gorm").is_match(&texto_deps)
        || existe("migrations") || existe("prisma") || pacotes.iter().any(|p| raiz.join(p).join("prisma").exists());
    let web = re(r"\b(next|react|vue|svelte|nuxt|express|fastify|nestjs|@nestjs/core|django|flask|fastapi|rails|astro|remix)\b").is_match(&texto_deps);
    let tem_bin = match &pkg["bin"] {
        Value::String(s) => !s.is_empty(),
        Value::Object(o) => !o.is_empty(),
        _ => false,
    };
    let tipo = if flutter || dep("react-native") || dep("expo") || existe("android") && existe("ios") {
        "mobile"
    } else if web && (banco || monorepo) {
        "web-banco"
    } else if pyproj.contains("[project.scripts]") || tem_bin || existe("cmd") && tem("go") || ler(&raiz.join("Cargo.toml")).contains("clap") {
        "cli"
    } else if web {
        "web-banco"
    } else {
        "desconhecido"
    };
    let sugerida = testes.first().map_or(json!(""), |t| t["comando"].clone());
    json!({"pasta": raiz, "linguagens": ling, "tipo_sugerido": tipo, "testes": testes, "ci": ci, "linters": linters, "docs": docs,
           "monorepo": monorepo, "pacotes": pacotes, "verificacao_sugerida": sugerida})
}

fn t(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// A raiz e cada subprojeto: um comando de verificação por subprojeto.
pub fn detectar(raiz: &Path) -> Value {
    let mut r = analisar(raiz);
    let subs: Vec<Value> = subprojetos(raiz).into_iter().map(|rel| {
        let a = analisar(&raiz.join(&rel));
        let cmd = t(&a["testes"][0]["comando"]);
        let verificacao = if cmd.is_empty() { String::new() } else { format!("cd {rel} && {cmd}") };
        json!({"pasta": rel, "linguagens": a["linguagens"], "tipo": a["tipo_sugerido"], "testes": a["testes"], "verificacao": verificacao,
               "pesado": a["testes"][0]["pesado"] == true})
    }).collect();
    let mut ling: IndexSet<String> = r["linguagens"].as_array().into_iter().flatten().map(|x| t(x).to_string()).collect();
    ling.extend(subs.iter().flat_map(|s| s["linguagens"].as_array().into_iter().flatten()).map(|x| t(x).to_string()));
    r["linguagens"] = json!(ling);
    r["monorepo"] = json!(r["monorepo"] == true || subs.len() + tem_manifesto(raiz) as usize >= 2);
    let tipos: Vec<&str> = subs.iter().map(|s| t(&s["tipo"])).collect();
    let todos: BTreeSet<String> = tipos.iter().copied().chain([t(&r["tipo_sugerido"])]).filter(|x| *x != "desconhecido").map(String::from).collect();
    r["subprojetos"] = Value::Null; // a ordem das chaves é a do Python
    r["tipos"] = json!(todos);
    if r["tipo_sugerido"] == "desconhecido" {
        r["tipo_sugerido"] = json!(if subs.len() >= 2 && tipos.iter().collect::<BTreeSet<_>>().len() >= 2 {
            "monorepo"
        } else {
            ["mobile", "web-banco", "cli"].into_iter().find(|x| tipos.contains(x)).unwrap_or("desconhecido")
        });
    }
    if t(&r["verificacao_sugerida"]).is_empty() {
        let achar = |leve: bool| subs.iter().find(|s| !t(&s["verificacao"]).is_empty() && !(leve && s["pesado"] == true)).map(|s| s["verificacao"].clone());
        r["verificacao_sugerida"] = achar(true).or_else(|| achar(false)).unwrap_or_else(|| json!(""));
    }
    r["subprojetos"] = Value::Array(subs);
    r
}

pub fn rodar(a: &Args, cwd: &Path) -> Result<(), String> {
    let pedido = a.pos.get(1).map_or(".", String::as_str);
    let pasta = cwd.join(pedido);
    if !pasta.is_dir() {
        eprintln!("detectar: pasta inexistente: {pedido}");
        std::process::exit(2);
    }
    let raiz: PathBuf = std::fs::canonicalize(&pasta).map_err(|e| e.to_string())?;
    let r = detectar(&raiz);
    if a.tem("--json") {
        println!("{}", json_bonito(&r));
        return Ok(());
    }
    let juntar = |v: &Value, vazio: &str| {
        let x: Vec<&str> = v.as_array().into_iter().flatten().map(t).collect();
        if x.is_empty() { vazio.to_string() } else { x.join(", ") }
    };
    println!("tipo sugerido: {}; linguagens: {}", t(&r["tipo_sugerido"]), juntar(&r["linguagens"], "—"));
    let testes: Value = r["testes"].as_array().into_iter().flatten().map(|x| x["ferramenta"].clone()).collect();
    println!("testes: {}", juntar(&testes, "nenhum detectado"));
    let ver = t(&r["verificacao_sugerida"]);
    println!("verificação sugerida: {}", if ver.is_empty() { "(nenhuma: pergunte ao usuário)" } else { ver });
    println!("CI: {}; linters: {}", juntar(&r["ci"], "—"), juntar(&r["linters"], "—"));
    for s in r["subprojetos"].as_array().into_iter().flatten() {
        let v = t(&s["verificacao"]);
        println!("  {}: {}, {}{}", t(&s["pasta"]), t(&s["tipo"]), if v.is_empty() { "sem teste detectado" } else { v }, if s["pesado"] == true { " (pesado)" } else { "" });
    }
    let mono = if r["monorepo"] == true { format!("sim ({})", juntar(&r["pacotes"], "")) } else { "não".into() };
    println!("docs: {}; monorepo: {mono}", juntar(&r["docs"], "—"));
    Ok(())
}
