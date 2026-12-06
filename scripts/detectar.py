#!/usr/bin/env python3
"""Detecta o que o projeto já tem, para o setup perguntar menos e propor o comando de verificação: linguagens, testes,
CI, linters, documentação, monorepo e o tipo de projeto (mobile, web-banco, cli). Só lê arquivos; não roda nada.

Uso: detectar.py [pasta] [--json]
"""
import json
import os
import re
import sys

PULAR = {".git", "node_modules", ".venv", "venv", "__pycache__", "build", "dist", "target", ".dart_tool", ".next", "vendor", ".gradle"}
MANIFESTOS = ("package.json", "pyproject.toml", "requirements.txt", "setup.py", "pubspec.yaml", "go.mod", "Cargo.toml", "pom.xml",
              "build.gradle", "build.gradle.kts", "Gemfile", "Makefile")
MAX_PASTAS = 600          # pastas visitadas no máximo: o detector não pode demorar em árvore grande
PROFUNDIDADE = 2          # subprojetos procurados até 2 níveis abaixo da raiz
PROFUNDIDADE_JVM = 3      # pom.xml e build.gradle aparecem mais fundo (backend/servico/modulo): só eles vão até o 3º nível
JVM = ("pom.xml", "build.gradle", "build.gradle.kts")


def _ler(p, limite=200_000):
    try:
        with open(p, encoding="utf-8", errors="ignore") as fh:
            return fh.read(limite)
    except OSError:
        return ""


def _json(p):
    try:
        return json.loads(_ler(p)) if os.path.isfile(p) else {}
    except ValueError:
        return {}


def _existe(raiz, *rel):
    return os.path.exists(os.path.join(raiz, *rel))


def _pacotes(raiz, pkg):
    """Pastas de pacote de um monorepo: workspaces do package.json, pnpm-workspace.yaml ou apps/* e packages/* com manifesto."""
    padroes = []
    ws = pkg.get("workspaces")
    if isinstance(ws, dict):
        ws = ws.get("packages")
    if isinstance(ws, list):
        padroes += ws
    pnpm = _ler(os.path.join(raiz, "pnpm-workspace.yaml"))
    padroes += re.findall(r"^\s*-\s*['\"]?([^'\"\n]+)['\"]?\s*$", pnpm, re.M)
    if not padroes:
        padroes = ["apps/*", "packages/*", "services/*"]
    out = []
    for p in padroes:
        base = p.rstrip("/*").rstrip("/")
        d = os.path.join(raiz, base)
        if not os.path.isdir(d):
            continue
        filhos = sorted(os.listdir(d)) if p.endswith("*") else [""]
        for f in filhos:
            alvo = os.path.join(d, f) if f else d
            if any(os.path.isfile(os.path.join(alvo, m)) for m in ("package.json", "pyproject.toml", "pubspec.yaml", "go.mod", "Cargo.toml")):
                out.append(os.path.relpath(alvo, raiz))
    return sorted(dict.fromkeys(out))


def _deps_js(raiz, pacotes):
    deps = set()
    for d in [""] + pacotes:
        pk = _json(os.path.join(raiz, d, "package.json"))
        for k in ("dependencies", "devDependencies", "peerDependencies"):
            deps |= set((pk.get(k) or {}).keys())
    return deps


def _make_test(raiz):
    return bool(re.search(r"^test\s*:", _ler(os.path.join(raiz, "Makefile")), re.M))


def _tem_manifesto(d):
    return any(os.path.isfile(os.path.join(d, m)) for m in MANIFESTOS if m != "Makefile") or _make_test(d)


def subprojetos(raiz):
    """Pastas até PROFUNDIDADE níveis abaixo da raiz com manifesto próprio (ignora dependências, build e vaults)."""
    out, fila, vistos = [], [(raiz, 0)], 0
    while fila and vistos < MAX_PASTAS:
        d, nivel = fila.pop(0)
        vistos += 1
        jvm = any(os.path.isfile(os.path.join(d, m)) for m in JVM)
        if nivel > 0 and (_tem_manifesto(d) if nivel <= PROFUNDIDADE else jvm):
            out.append(os.path.relpath(d, raiz))
            if os.path.isfile(os.path.join(d, "pubspec.yaml")):
                continue          # app Flutter/Dart: android/, ios/ e afins são dele, não subprojetos
            if "<modules>" in _ler(os.path.join(d, "pom.xml")):
                continue          # pom multimódulo: um `mvn -q test` na pasta dele cobre os módulos
        if nivel >= PROFUNDIDADE_JVM or "<modules>" in _ler(os.path.join(d, "pom.xml")):
            continue
        try:
            filhos = sorted(e.name for e in os.scandir(d) if e.is_dir(follow_symlinks=False))
        except OSError:
            continue
        fila += [(os.path.join(d, f), nivel + 1) for f in filhos
                 if f not in PULAR and not f.startswith(".") and not f.endswith("SecondBrain")]
    return out


def detectar(raiz="."):
    """Analisa a raiz e cada subprojeto (até 2 níveis): um comando de verificação por subprojeto."""
    raiz = os.path.abspath(raiz)
    r = _analisar(raiz)
    subs = []
    for rel in subprojetos(raiz):
        a = _analisar(os.path.join(raiz, rel))
        cmd = a["testes"][0]["comando"] if a["testes"] else ""
        subs.append({"pasta": rel, "linguagens": a["linguagens"], "tipo": a["tipo_sugerido"], "testes": a["testes"],
                     "verificacao": f"cd {rel} && {cmd}" if cmd else "", "pesado": bool(a["testes"] and a["testes"][0].get("pesado"))})
    r["subprojetos"] = subs
    for s in subs:
        r["linguagens"] += [x for x in s["linguagens"] if x not in r["linguagens"]]
    raiz_tem = _tem_manifesto(raiz)
    r["monorepo"] = r["monorepo"] or (len(subs) + (1 if raiz_tem else 0)) >= 2
    r["tipos"] = sorted({s["tipo"] for s in subs if s["tipo"] != "desconhecido"} | ({r["tipo_sugerido"]} - {"desconhecido"}))
    if r["tipo_sugerido"] == "desconhecido":
        tipos = [s["tipo"] for s in subs]
        if len(subs) >= 2 and len(set(tipos)) >= 2:
            r["tipo_sugerido"] = "monorepo"          # mobile + backend etc.: a entrevista é por subprojeto (`tipos`)
        else:
            r["tipo_sugerido"] = next((t for t in ("mobile", "web-banco", "cli") if t in tipos), "desconhecido")
    if not r["verificacao_sugerida"]:
        r["verificacao_sugerida"] = next((s["verificacao"] for s in subs if s["verificacao"] and not s["pesado"]),
                                         next((s["verificacao"] for s in subs if s["verificacao"]), ""))
    return r


def _analisar(raiz):
    pkg = _json(os.path.join(raiz, "package.json"))
    pyproj = _ler(os.path.join(raiz, "pyproject.toml"))
    pubspec = _ler(os.path.join(raiz, "pubspec.yaml"))
    reqs = _ler(os.path.join(raiz, "requirements.txt")) + pyproj
    pacotes = _pacotes(raiz, pkg)
    monorepo = len(pacotes) >= 2 or bool(pkg.get("workspaces")) or _existe(raiz, "pnpm-workspace.yaml") or _existe(raiz, "turbo.json") \
        or _existe(raiz, "nx.json") or _existe(raiz, "lerna.json")
    deps = _deps_js(raiz, pacotes)
    ling = []
    for nome, marcas in (("javascript", ("package.json",)), ("python", ("pyproject.toml", "requirements.txt", "setup.py")),
                         ("dart", ("pubspec.yaml",)), ("go", ("go.mod",)), ("rust", ("Cargo.toml",)),
                         ("java", ("pom.xml", "build.gradle", "build.gradle.kts")), ("ruby", ("Gemfile",))):
        if any(_existe(raiz, m) for m in marcas):
            ling.append(nome)
    if "javascript" in ling and (_existe(raiz, "tsconfig.json") or "typescript" in deps):
        ling[ling.index("javascript")] = "typescript"

    testes = []
    if _make_test(raiz):
        testes.append({"ferramenta": "make", "comando": "make test"})
    if "flutter" in pubspec:
        testes.append({"ferramenta": "flutter test", "comando": "flutter test"})
    elif pubspec:
        testes.append({"ferramenta": "dart test", "comando": "dart test"})
    if "pytest" in reqs or "[tool.pytest" in pyproj or _existe(raiz, "pytest.ini") or _existe(raiz, "conftest.py"):
        testes.append({"ferramenta": "pytest", "comando": "python3 -m pytest -q"})
    elif ("python" in ling) and (_existe(raiz, "tests") or _existe(raiz, "test")):
        pasta = "tests" if _existe(raiz, "tests") else "test"
        testes.append({"ferramenta": "unittest", "comando": f"python3 -m unittest discover -s {pasta}"})
    if (pkg.get("scripts") or {}).get("test") and "no test specified" not in pkg["scripts"]["test"]:
        ferr = next((f for f in ("vitest", "jest", "mocha", "playwright") if f in deps or f in pkg["scripts"]["test"]), "npm test")
        testes.append({"ferramenta": ferr, "comando": "npm test"})
    if "go" in ling:
        testes.append({"ferramenta": "go test", "comando": "go test ./..."})
    if "rust" in ling:
        testes.append({"ferramenta": "cargo test", "comando": "cargo test"})
    if _existe(raiz, "pom.xml"):
        testes.append({"ferramenta": "maven", "comando": "mvn -q test", "pesado": True})
    elif any(_existe(raiz, g) for g in ("build.gradle", "build.gradle.kts")):
        testes.append({"ferramenta": "gradle", "comando": "./gradlew test", "pesado": True})
    if "ruby" in ling:
        testes.append({"ferramenta": "rspec" if _existe(raiz, "spec") else "rake test",
                       "comando": "bundle exec rspec" if _existe(raiz, "spec") else "bundle exec rake test"})

    ci = []
    wf = os.path.join(raiz, ".github", "workflows")
    if os.path.isdir(wf):
        ci += [f".github/workflows/{f}" for f in sorted(os.listdir(wf)) if f.endswith((".yml", ".yaml"))]
    for f in (".gitlab-ci.yml", ".circleci/config.yml", "azure-pipelines.yml", "Jenkinsfile", "bitbucket-pipelines.yml", ".travis.yml"):
        if _existe(raiz, f):
            ci.append(f)

    linters = []
    if "[tool.ruff" in pyproj or _existe(raiz, "ruff.toml") or _existe(raiz, ".ruff.toml"):
        linters.append("ruff")
    if "[tool.mypy" in pyproj or _existe(raiz, "mypy.ini"):
        linters.append("mypy")
    if _existe(raiz, ".flake8"):
        linters.append("flake8")
    if "eslint" in deps or any(f.startswith((".eslintrc", "eslint.config")) for f in os.listdir(raiz)):
        linters.append("eslint")
    if "prettier" in deps or any(f.startswith(".prettierrc") for f in os.listdir(raiz)):
        linters.append("prettier")
    if "typescript" in ling:
        linters.append("tsc --noEmit")
    if "flutter" in pubspec or _existe(raiz, "analysis_options.yaml"):
        linters.append("flutter analyze" if "flutter" in pubspec else "dart analyze")
    if "go" in ling:
        linters.append("go vet")
    if "rust" in ling:
        linters.append("cargo clippy")

    docs = [f for f in ("README.md", "CONTRIBUTING.md", "CHANGELOG.md", "ARCHITECTURE.md", "CLAUDE.md", "AGENTS.md") if _existe(raiz, f)]
    docs += [f"{d}/" for d in ("docs", "doc", "adr", "docs/adr") if os.path.isdir(os.path.join(raiz, d))]
    if any(os.path.isfile(os.path.join(raiz, d, "_secondbrain.md")) for d in os.listdir(raiz) if d.endswith("SecondBrain")):
        docs.append("vault SecondBrain existente")

    texto_deps = " ".join(sorted(deps)) + " " + reqs.lower()
    banco = bool(re.search(r"prisma|typeorm|sequelize|drizzle|knex|mongoose|pg\b|mysql|sqlalchemy|django|psycopg|supabase|sqlite3?\b|"
                           r"activerecord|gorm", texto_deps)) or _existe(raiz, "migrations") or _existe(raiz, "prisma") \
        or any(_existe(raiz, p, "prisma") for p in pacotes)
    web = bool(re.search(r"\b(next|react|vue|svelte|nuxt|express|fastify|nestjs|@nestjs/core|django|flask|fastapi|rails|astro|remix)\b", texto_deps))
    if "flutter" in pubspec or "react-native" in deps or "expo" in deps or _existe(raiz, "android") and _existe(raiz, "ios"):
        tipo = "mobile"
    elif web and banco or (web and monorepo):
        tipo = "web-banco"
    elif "[project.scripts]" in pyproj or pkg.get("bin") or (_existe(raiz, "cmd") and "go" in ling) or "clap" in _ler(os.path.join(raiz, "Cargo.toml")):
        tipo = "cli"
    elif web:
        tipo = "web-banco"
    else:
        tipo = "desconhecido"
    return {"pasta": raiz, "linguagens": ling, "tipo_sugerido": tipo, "testes": testes, "ci": ci, "linters": linters, "docs": docs,
            "monorepo": bool(monorepo), "pacotes": pacotes, "verificacao_sugerida": testes[0]["comando"] if testes else ""}


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    pasta = next((a for a in argv if not a.startswith("--")), ".")
    if not os.path.isdir(pasta):
        print(f"detectar: pasta inexistente: {pasta}", file=sys.stderr)
        return 2
    r = detectar(pasta)
    if "--json" in argv:
        print(json.dumps(r, ensure_ascii=False, indent=1))
        return 0
    print(f"tipo sugerido: {r['tipo_sugerido']}; linguagens: {', '.join(r['linguagens']) or '—'}")
    print(f"testes: {', '.join(t['ferramenta'] for t in r['testes']) or 'nenhum detectado'}")
    print(f"verificação sugerida: {r['verificacao_sugerida'] or '(nenhuma: pergunte ao usuário)'}")
    print(f"CI: {', '.join(r['ci']) or '—'}; linters: {', '.join(r['linters']) or '—'}")
    for s in r["subprojetos"]:
        print(f"  {s['pasta']}: {s['tipo']}, {s['verificacao'] or 'sem teste detectado'}" + (" (pesado)" if s["pesado"] else ""))
    print(f"docs: {', '.join(r['docs']) or '—'}; monorepo: {'sim (' + ', '.join(r['pacotes']) + ')' if r['monorepo'] else 'não'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
