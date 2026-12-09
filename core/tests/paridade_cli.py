"""Compara a saída de terminal do `cemv` com a do `xmem.py`, comando por comando. Uso: python3 -I core/tests/paridade_cli.py"""
import json, os, random, shutil, subprocess, sys, tempfile
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
random.seed(31)
home = tempfile.mkdtemp(prefix="par-cli-")
HOJE = date.today()
PAL = "pagamento estoque login relatorio busca indice contrato parceiro webhook fila cache deploy migracao banco corrigir testar".split()
fr = lambda: " ".join(random.sample(PAL, 4)).capitalize()
env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "CEMV_SEM_USO": "1", "HOME": home, "GIT_CONFIG_GLOBAL": "/dev/null",
       "GIT_AUTHOR_NAME": "Dev Exemplo", "GIT_AUTHOR_EMAIL": "x@users.noreply.github.com", "GIT_COMMITTER_NAME": "Dev Exemplo",
       "GIT_COMMITTER_EMAIL": "x@users.noreply.github.com"}


def w(rel, t):
    p = os.path.join(home, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(t)


for proj in ("proj_a", "proj_b"):
    base = f"dev/{proj}/{proj}SecondBrain"
    w(base + "/_secondbrain.md", "---\nschema: 2\npapeis:\n  devtrack: devtrack/\n  features: features/\n---\n")
    itens = []
    for i, dias in enumerate((50, 30, 12, 2)):
        d = (HOJE - timedelta(days=dias)).isoformat()
        novos = [fr() for _ in range(4)]
        itens += novos
        w(f"{base}/devtrack/{d} - S{i}.md", f"---\ndata: {d}\n---\n\n# S{i}\n\n" + "".join(f"- [ ] {t}\n" for t in novos) + "- [ ] Ajustar `app.py` no fluxo\n")
    w(base + "/ESTADO.md", f"---\natualizado: {HOJE}\n---\n\n# E\n\n## Agora\n\n{fr()}\n\n## Próximo passo\n\n{fr()}\n")
    w(base + "/features/001 - F.md", "# F\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | a | `true` | 🔲 |\n| CA02 | b | olhar | ✅ |\n")
    pd = os.path.join(home, "dev", proj)
    w(f"dev/{proj}/.gitignore", "*SecondBrain/\n")
    git = lambda *a: subprocess.run(["git", "-C", pd, *a], env=env, check=True, capture_output=True)
    git("init", "-q", "-b", "main")
    for n, assunto in enumerate((itens[0].lower(), "feat: " + " ".join(itens[5].lower().split()[:3]), "ajuste geral")):
        w(f"dev/{proj}/app.py", f"v{n}\n")
        git("add", "-A")
        git("commit", "-qm", assunto)
subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CEMV = os.path.join(RAIZ, "core/target/debug/cemv")
XMEM = os.path.join(RAIZ, "scripts/xmem.py")
cwd = os.path.join(home, "dev/proj_a")


def py(*a):
    return subprocess.run([sys.executable, "-I", XMEM, *a], env={**env, "CEMV_XMEM_DB": home + "/py.db"}, cwd=cwd, capture_output=True, text=True)


def rs(*a):
    return subprocess.run([CEMV, *a], env={**env, "CEMV_XMEM_DB": home + "/rs.db"}, cwd=cwd, capture_output=True, text=True)


py("index"); rs("index")
falhas = 0


def arred(v):
    """As pontuações podem diferir no último dígito do float."""
    if isinstance(v, float):
        return round(v, 9)
    if isinstance(v, dict):
        return {k: arred(x) for k, x in v.items()}
    return [arred(x) for x in v] if isinstance(v, list) else v


CASOS = [("search", "login webhook"), ("search", "contrato parceiro", "--project", "proj_b"), ("recall", "cache deploy"), ("search", "zzz"),
         ("search", "login", "--tambem", "webhook fila", "--tambem", "cache"), ("search", "login webhook", "--full"), ("search", "login", "--json"),
         ("recall", "estoque banco", "--todos-projetos"),
         ("painel",), ("painel", "proj_b"), ("painel", "--json"), ("board", "show"), ("board", "show", "--project", "proj_a", "--status", "a-fazer"),
         ("board", "ready")]
for caso in CASOS:
    a, b = py(*caso), rs(*caso)
    x, y = a.stdout, b.stdout
    if "--json" in caso:
        x, y = arred(json.loads(x)), arred(json.loads(y or "null"))
    ok = x == y
    falhas += not ok
    print(f"{' '.join(caso)}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        import difflib
        print("\n".join(list(difflib.unified_diff(str(a.stdout).splitlines(), (b.stdout or b.stderr).splitlines(), lineterm=""))[:14]))
# a busca sincroniza o índice e registra o uso
w("dev/proj_a/proj_aSecondBrain/devtrack/%s - Novo.md" % HOJE, "# Novo\n\nzebrasingular\n")
env.pop("CEMV_SEM_USO")
regs = []
for nome, f in (("py", py), ("rs", rs)):
    env["CEMV_USO"] = f"{home}/{nome}.jsonl"
    achou = "Novo" in f("search", "zebrasingular").stdout
    f("recall", "nadaquexista")
    linhas = [json.loads(l) for l in open(env["CEMV_USO"])]
    for l in linhas:
        l.pop("t")
        l["topo"] = round(l.get("topo", 0), 3)
    regs.append((achou, linhas))
env["CEMV_SEM_USO"] = "1"
ok = regs[0] == regs[1] and regs[0][0]
falhas += not ok
print(f"sincroniza e registra uso: {'igual' if ok else 'DIFERENTE'}")
if not ok:
    print(regs)
a, b = json.loads(py("reconcile", "proj_a", "--json").stdout), json.loads(rs("reconcile", "proj_a", "--json").stdout or "{}")
for k in ("propostas", "hashes_inexistentes"):
    ok = a[k] == b.get(k)
    falhas += not ok
    print(f"reconcile {k} ({len(a[k])}): {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        print([x for x in a[k] if x not in b.get(k, [])][:1], [x for x in b.get(k, []) if x not in a[k]][:1])
shutil.rmtree(home)
sys.exit(1 if falhas else 0)
