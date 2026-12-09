"""Compara status, vaults, uso, continuidade, precedentes, patterns, dups, graph, global-init, session-close, reconcile e auto
do `cemv` com os do `xmem.py`, cada lado no seu HOME. Uso: python3 -I core/tests/paridade_cli_memoria.py"""
import difflib, json, os, random, re, shutil, subprocess, sys, tempfile
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOJE = date.today()
PAL = "pagamento estoque login relatorio busca indice contrato parceiro webhook fila cache deploy migracao banco".split()
base_env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "GIT_CONFIG_GLOBAL": "/dev/null", "GIT_AUTHOR_NAME": "Dev Exemplo",
            "GIT_AUTHOR_EMAIL": "x@users.noreply.github.com", "GIT_COMMITTER_NAME": "Dev Exemplo", "GIT_COMMITTER_EMAIL": "x@users.noreply.github.com",
            "GIT_AUTHOR_DATE": f"{HOJE}T08:00:00", "GIT_COMMITTER_DATE": f"{HOJE}T08:00:00"}


def monta(home):
    rnd = random.Random(7)
    fr = lambda n=6: " ".join(rnd.sample(PAL, n))
    def w(rel, t):
        p = os.path.join(home, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w", encoding="utf-8").write(t)
        if p.endswith(".md"):
            os.utime(p, (1_700_000_000, 1_700_000_000))
    comum = "A fila de webhook do pagamento repete a entrega e o cache precisa de chave idempotente no banco."
    for proj, extra in (("loja", ""), ("portal", ""), ("agenda", ""), ("cofre", "sensibilidade: alta\n")):
        v = f"dev/{proj}/{proj}SecondBrain"
        w(v + "/_secondbrain.md", f"---\nschema: 2\n{extra}papeis:\n  devtrack: devtrack/\n  features: features/\n  decisoes: decisions/\n  estado: ESTADO.md\n---\n")
        w(v + "/ESTADO.md", f"---\natualizado: {HOJE - timedelta(days=40)}\n---\n\n# E\n\n## Agora\n\nAjustando {fr()}\n")
        w(v + "/decisions/001 - Fila.md", f"---\ndata: 2026-01-05\nrevisar-em: 2026-02-01\ntags: [fila, {proj}]\nstatus: aceita\n---\n\n# Fila idempotente {proj}\n\n{comum}\n\nVeja [[002 - Outra]].\n")
        w(v + "/decisions/002 - Outra.md", f"---\ndata: 2026-01-06\n---\n\n# Outra {proj}\n\n{fr()} {fr()}\n")
        for i, dias in enumerate((60, 40, 2)):
            d = (HOJE - timedelta(days=dias)).isoformat()
            w(f"{v}/devtrack/{d} - S{i}.md", f"---\ndata: {d}\n---\n\n# S{i} {proj}\n\n- [ ] Revisar {fr(3)} do {proj}\n- [ ] Corrigir `app.py` no fluxo de {fr(2)}\n")
        w(v + "/features/001 - F.md", "# F\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | a | `true` | 🔲 |\n")
        w(v + "/quadro.md", "## Fazendo\n\n- [ ] Cartao manual em andamento ^m000001\n")
        pd = os.path.join(home, "dev", proj)
        w(f"dev/{proj}/.gitignore", "*SecondBrain/\n")
        git = lambda *a: subprocess.run(["git", "-C", pd, *a], env={**base_env, "HOME": home}, check=True, capture_output=True)
        git("init", "-q", "-b", "main")
        for n, assunto in enumerate(("inicio", "fix: cartao manual em andamento")):
            w(f"dev/{proj}/app.py", f"v{n}\n")
            git("add", "-A")
            git("commit", "-qm", assunto)
    return home


homes = {l: monta(tempfile.mkdtemp(prefix=f"par-m{l}-")) for l in ("py", "rs")}
subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CMD = {"py": [sys.executable, "-I", os.path.join(RAIZ, "scripts/xmem.py")], "rs": [os.path.join(RAIZ, "core/target/debug/cemv")]}


def rodar(lado, args, onde="dev/loja", **extra):
    h = homes[lado]
    return subprocess.run(CMD[lado] + list(args), env={**base_env, "HOME": h, **extra}, cwd=os.path.join(h, onde), capture_output=True, text=True)


def limpa(lado, t):
    t = t.replace(homes[lado], "~")
    return t.replace("xmem.py", "X").replace("\r", "")


def arred(v, casas):
    if isinstance(v, float):
        return round(v, casas)
    if isinstance(v, dict):
        return {k: arred(x, casas) for k, x in v.items()}
    return [arred(x, casas) for x in v] if isinstance(v, list) else v


falhas = 0


def confere(nome, x, y, extra=""):
    global falhas
    ok = x == y
    falhas += not ok
    print(f"{nome}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        print(extra)
        print("\n".join(list(difflib.unified_diff(str(x).splitlines(), str(y).splitlines(), lineterm=""))[:24]))


def caso(*args, onde="dev/loja", casas=6):
    a, b = rodar("py", args, onde), rodar("rs", args, onde)
    x, y = limpa("py", a.stdout), limpa("rs", b.stdout)
    if "--json" in args or "graph" in args:
        x, y = arred(json.loads(x or "null"), casas), arred(json.loads(y or "null"), casas)
    confere(" ".join(args), x, y, f"{a.returncode} {b.returncode} {a.stderr[-300:]} {b.stderr[-300:]}")
    return a


for l in homes:
    rodar(l, ("index",))
for args in (("status",), ("vaults",), ("uso",), ("continuidade",), ("continuidade", "--json"), ("precedentes", "fila webhook pagamento"),
             ("precedentes", "fila webhook pagamento", "--json"), ("uso",), ("patterns",), ("patterns", "--min-score", "0.1"), ("dups", "--min", "0.4"),
             ("--sem-politica", "graph"), ("graph", "--project", "loja", "--tarefas"), ("session-close",), ("reconcile", "loja"), ("reconcile", "loja", "--json"),
             ("reconcile", "loja", "--aplicar", "B"), ("reconcile", "loja", "--aplicar", "A"), ("reconcile", "loja", "--aplicar", "A", "--dry-run"),
             ("reconcile", "loja", "--aplicar", "A", "--sim"), ("auto", "rascunho-devtrack"), ("auto", "rascunho-estado"), ("auto", "avisos"),
             ("auto", "avisos", "--json"), ("auto", "semanal"), ("auto", "semanal", "--json"), ("auto", "migrar-dados")):
    caso(*args)
caso("graph", "--layout", "--project", "loja", casas=0)
# o layout inteiro: mesma forma, com folga para o arredondamento do float
a, b = (json.loads(rodar(l, ("--sem-politica", "graph", "--layout", "--recompute")).stdout) for l in ("py", "rs"))
dist = max(abs(p - q) for k, v in a["layout"].items() for p, q in zip(v, b["layout"][k]))
confere(f"layout de {len(a['layout'])} notas (maior diferença {dist:.2f})", True, dist < 1.0)
for l in homes:
    rodar(l, ("global-init", "--path", "../../GlobalSecondBrain"))
arvores = []
for l in homes:
    raiz = os.path.join(homes[l], "GlobalSecondBrain")
    arvores.append({os.path.relpath(os.path.join(d, f), raiz): limpa(l, open(os.path.join(d, f)).read()) for d, _, fs in os.walk(raiz) for f in fs})
confere(f"global-init ({len(arvores[0])} arquivos)", arvores[0], arvores[1])
# privacidade: de outro projeto, o texto do cofre não sai
for args in (("session-close", "cofre"), ("reconcile", "cofre"), ("auto", "rascunho-devtrack", "cofre"), ("auto", "avisos", "cofre"),
             ("graph", "--tarefas", "--project", "cofre")):
    r = rodar("rs", args)
    tudo = r.stdout + r.stderr
    vazou = re.search(r"Cartao manual|chave idempotente|Revisar .* do cofre|\"cofre\", *\"fila\"", tudo) if args[0] != "graph" else re.search(r"Cartao manual|aceita", tudo)
    confere(f"restrito {' '.join(args)}", None, vazou and vazou.group())
d = json.loads(rodar("rs", ("precedentes", "fila idempotente cofre", "--json", "--limit", "20", "--project-atual", "cofre"), onde="dev/loja").stdout)
d += json.loads(rodar("rs", ("precedentes", "fila idempotente cofre", "--json", "--limit", "20")).stdout)
do_cofre = [p for p in d if p["projeto"] == "cofre"]
confere(f"precedentes do cofre só com título ({len(do_cofre)})", True, bool(do_cofre) and all(p["restrito"] and not p["trecho"] and not p["path"] for p in do_cofre))
for h in homes.values():
    shutil.rmtree(h)
sys.exit(1 if falhas else 0)
