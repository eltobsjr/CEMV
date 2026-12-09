"""Compara detectar, modelos, infer-manifest, gen-estado, build-index, add-frontmatter e auto migrar do `cemv` com os scripts
Python, saída e arquivos, cada lado no seu HOME. Uso: python3 -I core/tests/paridade_setup.py"""
import difflib, hashlib, json, os, re, subprocess, sys, tempfile
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
base_env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "GIT_CONFIG_GLOBAL": "/dev/null"}


def monta(home):
    def w(rel, t):
        p = os.path.join(home, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w", encoding="utf-8", newline="").write(t)
    # projetos para o detectar
    w("p/web/package.json", json.dumps({"workspaces": ["apps/*"], "scripts": {"test": "vitest run"}, "devDependencies": {"typescript": "5", "eslint": "9"}}))
    w("p/web/apps/site/package.json", json.dumps({"dependencies": {"next": "1", "prisma": "1"}, "scripts": {"test": "jest"}}))
    w("p/web/apps/api/pyproject.toml", "[project]\ndependencies=['fastapi','pytest']\n[tool.ruff]\n")
    w("p/web/.github/workflows/ci.yml", "x")
    w("p/web/README.md", "# x")
    w("p/web/docs/a.md", "x")
    w("p/mob/app/pubspec.yaml", "dependencies:\n  flutter:\n")
    w("p/mob/server/pom.xml", "<project/>")
    w("p/mob/x/y/z/build.gradle", "x")
    w("p/cli/Cargo.toml", "[dependencies]\nclap='4'\n")
    w("p/cli/Makefile", "test:\n\ttrue\n")
    w("p/vazio/leia.txt", "x")
    # vault sem manifesto
    v = "dev/loja/lojaSecondBrain"
    w("dev/loja/app-loja/a.txt", "x")
    subprocess.run(["git", "init", "-q", os.path.join(home, "dev/loja/app-loja")], env={**base_env, "HOME": home}, check=True)
    for i in range(1, 15):
        w(f"{v}/devtrack/2026-01-{i:02d} - Sessão {i}.md", f"---\nautor: x\n---\n\n# Sessão {i}: ajustes na fila\n\n## O que foi feito\n\nAjustei a **fila** `x` da loja.\n\n- [ ] Revisar o | cache {i}\n- [ ] Outra\n\n## Próximos passos\n\n1. Testar o webhook\n")
    w(f"{v}/decisions/001 - Fila.md", "# Fila idempotente\n\nx\n")
    w(f"{v}/decisions/002 - Outra.md", "---\r\nstatus: aceita\r\n---\r\n\r\n# Título bem diferente do nome do arquivo para aparecer no índice\r\n")
    w(f"{v}/decisions/003 - Quebrada.md", "---\nsem fim\n")
    w(f"{v}/prioridade/atual.md", "# P\n")
    w(f"{v}/telas/home.md", "# Home\n")
    w(f"{v}/outra/n.md", "texto\n")
    w(f"{v}/Visão geral.md", "# Visão\n")
    w(f"{v}/README.md", "| `outra/` | Coisas soltas | x |\n")
    return home


homes = {l: os.path.realpath(monta(tempfile.mkdtemp(prefix=f"par-s{l}-"))) for l in ("py", "rs")}
subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
PY = {"detectar": "detectar.py", "modelos": "modelos.py", "infer-manifest": "infer_manifest.py", "gen-estado": "gen_estado.py",
      "build-index": "build_index.py", "add-frontmatter": "add_frontmatter.py", "auto": "xmem.py"}
falhas = 0


def rodar(lado, args, onde="dev/loja", entrada=None):
    h = homes[lado]
    cmd = [os.path.join(RAIZ, "core/target/debug/cemv"), *args]
    if lado == "py":
        cmd = [sys.executable, "-I", os.path.join(RAIZ, "scripts", PY[args[0]]), *(args if args[0] == "auto" else args[1:])]
    r = subprocess.run(cmd, env={**base_env, "HOME": h}, cwd=os.path.join(h, onde), capture_output=True, text=True, input=entrada)
    saida = (r.stdout + ("" if r.returncode == 0 else r.stderr)).replace(h, "~").replace("cemv modelos", "modelos.py")
    # o binário traz os modelos embutidos e a mensagem de erro do sistema não é a do Python
    saida = saida.replace(RAIZ + "/", "")
    saida = re.sub(r"(não consegui ler:).*", r"\1", saida)
    return r.returncode, re.sub(r"-\d{8}-\d{6}", "-DATA", saida).strip()


def arvore(lado):
    out = {}
    for d, dirs, arqs in os.walk(homes[lado]):
        dirs[:] = [x for x in dirs if x != ".git"]
        for f in arqs:
            p = os.path.join(d, f)
            rel = re.sub(r"-\d{8}-\d{6}", "-DATA", os.path.relpath(p, homes[lado]))
            if not rel.startswith(".cache") and "xmem" not in rel:
                out[rel] = hashlib.sha1(open(p, "rb").read()).hexdigest()
    return out


def confere(nome, x, y):
    global falhas
    ok = x == y
    falhas += not ok
    print(f"{nome}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        a, b = (z if isinstance(z, str) else json.dumps(z, indent=1, ensure_ascii=False, sort_keys=True) for z in (x, y))
        print("\n".join(list(difflib.unified_diff(a.split("\n"), b.split("\n"), "py", "rs", lineterm=""))[:40]))


def passo(*args, **kw):
    confere(" ".join(args), rodar("py", args, **kw), rodar("rs", args, **kw))
    confere("  arquivos", arvore("py"), arvore("rs"))


V = "lojaSecondBrain"
for p in ("web", "mob", "cli", "vazio", "nao-existe"):
    passo("detectar", f"../../p/{p}")
    passo("detectar", f"../../p/{p}", "--json") if p != "nao-existe" else None
passo("auto", "migrar", V)
passo("infer-manifest", V)
passo("infer-manifest", V, "--write")
passo("infer-manifest", V)
passo("auto", "migrar", V)
passo("add-frontmatter", V)
passo("add-frontmatter", V, "--write")
passo("add-frontmatter", V)
passo("gen-estado", V)
passo("gen-estado", V, "--write")
passo("gen-estado", V)
passo("build-index", V, "--stdout")
passo("build-index", V)
for lado in homes:
    os.remove(os.path.join(homes[lado], "dev/loja", V, "_secondbrain.md"))
passo("auto", "migrar", V, "--sim")
passo("modelos", "listar")
passo("modelos", "listar", "--json")
resp = json.dumps({"nome": "app-loja", "titulo": "Pagamento", "objetivo": "", "n": 3})
for m in ("doc/readme", "doc/decisao", "app/cli/teste", "app/web-banco/spec-inicial"):
    passo("modelos", "preencher", m, "--respostas", "-", "--destino", f"saida/{m}.md", entrada=resp)
passo("modelos", "preencher", "doc/readme", "--destino", "saida/doc/readme.md")
for lado in homes:
    os.makedirs(os.path.join(homes[lado], "dev/loja", V, "templates"), exist_ok=True)
    open(os.path.join(homes[lado], "dev/loja", V, "templates/decisao.md"), "w").write("# {{titulo}} {{ outro }}\n")
passo("modelos", "preencher", "doc/decisao", "--respostas", "-", "--destino", "saida/v.md", "--vault", V, entrada=resp)
passo("modelos", "conferir", "saida")
passo("modelos", "conferir", "saida", "nao-ha.md", "--documentos")

# privacidade: de fora do projeto, vault restrito não tem o texto impresso
for lado in ("rs",):
    m = os.path.join(homes[lado], "dev/loja", V, "_secondbrain.md")
    t = open(m).read().replace("sensibilidade: normal", "sensibilidade: alta")
    open(m, "w").write(t)
    os.remove(os.path.join(homes[lado], "dev/loja", V, "ESTADO.md"))
    for args in (["build-index", f"../loja/{V}", "--stdout"], ["gen-estado", f"../loja/{V}"]):
        os.makedirs(os.path.join(homes[lado], "dev/portal"), exist_ok=True)
        cod, s = rodar(lado, args, onde="dev/portal")
        confere(f"restrito de fora: {args[0]}", (True, False), (cod != 0, "Sessão" in s or "webhook" in s))
print("OK" if not falhas else f"{falhas} diferença(s)")
sys.exit(1 if falhas else 0)
