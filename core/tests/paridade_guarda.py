"""Compara `cemv guard` e `cemv orcamento` com guard_publico.py e orcamento.py, num repositório e num HOME temporários.
Os dados proibidos são montados em tempo de execução. Uso: python3 -I core/tests/paridade_guarda.py"""
import os, sqlite3, subprocess, sys, tempfile
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
home = os.path.realpath(tempfile.mkdtemp(prefix="par-g-"))
repo = os.path.join(home, "repo")
env = {"PATH": os.environ["PATH"], "HOME": home, "LC_ALL": "C.UTF-8", "GIT_CONFIG_GLOBAL": "/dev/null",
       "GIT_AUTHOR_NAME": "Dev Exemplo", "GIT_AUTHOR_EMAIL": "x@users.noreply.github.com",
       "GIT_COMMITTER_NAME": "Dev Exemplo", "GIT_COMMITTER_EMAIL": "x@users.noreply.github.com"}
subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CEMV = os.path.join(RAIZ, "core/target/debug/cemv")
falhas = 0


def git(*a):
    return subprocess.run(["git", "-C", repo, *a], env=env, check=True, capture_output=True, text=True).stdout.strip()


def w(rel, t, base=repo):
    p = os.path.join(base, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(t)


def rodar(lado, script, args, entrada=None):
    cmd = [CEMV, "guard" if script == "guard_publico.py" else "orcamento"] if lado == "rs" else [sys.executable, "-I", os.path.join(RAIZ, "scripts", script)]
    r = subprocess.run(cmd + list(args), env=env, cwd=repo, capture_output=True, text=True, input=entrada)
    return r.returncode, r.stdout.replace("\t:", ":")   # o Python deixa o TAB do cabeçalho em nome com espaço


def confere(nome, x, y):
    global falhas
    ok = x == y
    falhas += not ok
    print(f"{nome}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        print("py:", x, "\nrs:", y)


def guarda(*args, entrada=None):
    confere("guard " + args[0], rodar("py", "guard_publico.py", args, entrada), rodar("rs", "guard_publico.py", args, entrada))


dados = os.path.join(home, ".local/share/cemv")
os.makedirs(dados)
con = sqlite3.connect(os.path.join(dados, "xmem.db"))
con.execute("create table notes(project text)")
con.executemany("insert into notes values(?)", [("app-loja",), ("portal_azul",), ("cemv",), ("abc",), ("casa",), (None,)])
con.commit()
con.close()
w("denylist.txt", "# pessoas\nFulana Exemplo\nAçaí Norte  # empresa\n", dados)
w("denylist-permitidos.txt", "casa\n", dados)
os.makedirs(repo)
git("init", "-q", "-b", "main")
w("a.txt", "linha limpa\nme@users.noreply.github.com e /home/user/x e casa\n")
git("add", "-A")
git("commit", "-qm", "um")
base = git("rev-parse", "HEAD")
guarda("--tree")
guarda("--staged")
arroba = "@"
w("a.txt", "linha limpa\nme@users.noreply.github.com e /home/user/x e casa\n"
  "o App Loja e o apploja, xapp-lojax, PORTAL AZUL, fulana exemplo, açaí norte, abc\n"
  f"{home}/x e /home/{'beltrano'}/y e /home/user/home/{'beltrano'}/z\n"
  f"sicrano{arroba}exemplo.com e {'AKIA' + 'A' * 16}\n")
w("img.png", "app-loja")
w("pasta/b c.md", "app-loja\r\n")
git("add", "-A")
guarda("--staged")
guarda("--tree")
git("commit", "-qm", "dois")
fim = git("rev-parse", "HEAD")
guarda("--range", f"{base}..{fim}")
guarda("--pre-push", entrada=f"refs/heads/main {fim} refs/heads/main {base}\n")
guarda("--pre-push", entrada=f"refs/heads/main {fim} refs/heads/main {'0' * 40}\n")
guarda("--pre-push", entrada=f"(delete) {'0' * 40} refs/heads/x {base}\n")
guarda("--historico")
guarda("--nada")
# falha fechada: intervalo que o git não conhece não passa
confere("intervalo desconhecido barra", True, rodar("rs", "guard_publico.py", ["--range", "naoexiste..HEAD"])[0] != 0)

# linha que começa com "++" vira "+++ ..." no diff: o Python a toma por cabeçalho e deixa passar; aqui ela é conferida
w("mais.txt", "++ app-loja\n")
git("add", "-A")
confere('linha "++" também é conferida', (1, True), (lambda r: (r[0], "mais.txt:1" in r[1]))(rodar("rs", "guard_publico.py", ["--staged"])))

# hooks: instalados só neste repositório temporário, e barram de verdade
confere("instalar", 0, rodar("rs", "guard_publico.py", ["--instalar-hook"])[0])
w("c.txt", "app-loja\n")
git("add", "-A")
confere("o hook barra o commit", True, subprocess.run(["git", "-C", repo, "commit", "-qm", "três"], env=env, capture_output=True).returncode != 0)
w(".git/hooks/pre-commit", "#!/bin/sh\nexit 0\n")
rodar("rs", "guard_publico.py", ["--instalar-hook"])
confere("hook alheio fica", "#!/bin/sh\nexit 0\n", open(os.path.join(repo, ".git/hooks/pre-commit")).read())

for args in ([], ["--json"]):
    a = [*args, "--raiz", RAIZ]
    confere("orcamento " + " ".join(args), rodar("py", "orcamento.py", a), rodar("rs", "orcamento.py", a))
print("OK" if not falhas else f"{falhas} diferença(s)")
sys.exit(1 if falhas else 0)
