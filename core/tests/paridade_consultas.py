"""Compara `digest`, `related`, `insights` e `absorb-check` entre `cemv` e `xmem.py`, e confere a privacidade.
Uso: python3 -I core/tests/paridade_consultas.py"""
import json, os, shutil, subprocess, sys, tempfile
from datetime import date, timedelta

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
home = os.path.realpath(tempfile.mkdtemp(prefix="par-cons-"))
env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "HOME": home}
SEGREDOS = ("CORPORESTRITO", "CAIXARESTRITA", "CARTAORESTRITO")
d = lambda n: (date.today() - timedelta(days=n)).isoformat()
falhas = 0


def w(rel, t):
    p = os.path.join(home, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(t)


def confere(nome, a, b):
    global falhas
    falhas += a != b
    print(f"{nome}: {'igual' if a == b else 'DIFERENTE'}")
    if a != b:
        import difflib
        print("\n".join(list(difflib.unified_diff(str(a).splitlines(), str(b).splitlines(), lineterm=""))[:16]))


def exige(nome, cond):
    global falhas
    falhas += not cond
    print(f"{nome}: {'ok' if cond else 'FALHOU'}")


for proj, extra in (("app-loja", ""), ("app-blog", ""), ("app-sigilo", "sensibilidade: alta\n")):
    v = f"dev/{proj}/{proj}SecondBrain"
    sig = proj == "app-sigilo"
    w(v + "/_secondbrain.md", f"---\nschema: 2\n{extra}papeis:\n  devtrack: devtrack/\n  decisoes: decisions/\n---\n")
    corpo = "CORPORESTRITO " if sig else ""
    w(v + "/decisions/001 - Fila antiga.md", f"---\ntipo: decisao\ndata: {d(90)}\nstatus: substituida\n---\n\n# Fila antiga do webhook {proj}\n\n{corpo}Usar fila de pagamento no webhook de estoque.\n")
    w(v + "/decisions/002 - Fila nova.md", f"---\ntipo: decisao\ndata: {d(10)}\nstatus: aceita\nsubstitui: \"[[001 - Fila antiga]]\"\ncontradiz: \"[[003 - Cache]]\"\n---\n\n# Fila nova do webhook {proj}\n\n{corpo}Fila de pagamento no webhook de estoque com reenvio. Ver [[003 - Cache]].\n")
    w(v + "/decisions/003 - Cache.md", f"---\ntipo: decisao\ndata: {d(20)}\nstatus: aceita\n---\n\n# Cache do relatorio {proj}\n\n{corpo}Cache de relatorio e busca no webhook.\n")
    marca = "CAIXARESTRITA " if sig else ""
    w(f"{v}/devtrack/{d(40)} - A.md", f"---\ndata: {d(40)}\n---\n\n# A\n\n- [ ] {marca}Corrigir webhook de pagamento {proj}\n")
    cartao = "CARTAORESTRITO " if sig else ""
    w(v + "/quadro.md", f"---\nkanban-plugin: board\n---\n\n## Fazendo\n\n- [ ] {cartao}Migrar webhook {proj}\n  id:: c111111aaaa\n  criado:: {d(30)}\n  prazo:: {d(2)}\n\n## Bloqueado\n\n- [ ] {cartao}Origem sumida {proj}\n  id:: c222222bbbb\n  origem:: [[devtrack/sumiu.md]]\n")

subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CEMV = os.path.join(RAIZ, "core/target/debug/cemv")


def roda(lado, args, cwd):
    e = {**env, "CEMV_XMEM_DB": f"{home}/{lado}.db", "CEMV_USO": f"{home}/{lado}.uso"}
    cmd = [CEMV] if lado == "rs" else [sys.executable, "-I", os.path.join(RAIZ, "scripts/xmem.py")]
    return subprocess.run([*cmd, *args], env=e, cwd=cwd, capture_output=True, text=True)


def ambos(nome, args, cwd, pre=()):
    x, y = roda("py", (*pre, *args), cwd), roda("rs", (*pre, *args), cwd)
    confere(nome, (x.stdout, x.returncode), (y.stdout, y.returncode))
    if y.returncode and not x.returncode:
        print(y.stderr)
    return y.stdout


roda("py", ("index",), home)
roda("rs", ("index",), home)
loja = os.path.join(home, "dev/app-loja")
sigilo = os.path.join(home, "dev/app-sigilo")
# a política é desligada nos dois lados onde o Rust é de propósito mais fechado que o Python
ambos("digest", ("digest", "webhook pagamento"), loja, ("--sem-politica",))
ambos("digest --project", ("digest", "fila webhook", "--project", "app-loja", "--hops", "2"), loja)
ambos("digest sem projeto", ("digest", "webhook", "--k", "3"), home, ("--sem-politica",))
ambos("digest no próprio restrito", ("digest", "webhook pagamento", "--project", "app-sigilo"), sigilo)
ambos("related", ("related", "app-loja:decisions/002 - Fila nova"), loja)
ambos("related inexistente", ("related", "x:y"), loja)
ambos("absorb-check", ("absorb-check", "Fila de pagamento no webhook de estoque com reenvio senha: abcdefgh", "--project", "app-loja"), loja)
ambos("absorb-check sem parecida", ("absorb-check", "zzzz qqqq"), loja)
ambos("insights", ("insights",), loja, ("--sem-politica",))
x, y = (roda(l, ("--sem-politica", "insights", "--json"), loja).stdout for l in ("py", "rs"))
jx, jy = json.loads(x), json.loads(y or "{}")
confere("insights --json", jx, jy)
exige("insights tem o que comparar", jx["contradicoes"] and jx["quadro"]["orfaos"] and jx["prazos"]["lista"] and jx["total_parados"] and jx["recall"])

for cwd in (loja, home):
    onde = "outro projeto" if cwd == loja else "fora de projeto"
    for args in (("digest", "webhook pagamento corrigir migrar"), ("digest", "webhook pagamento corrigir", "--project", "app-sigilo"),
                 ("related", "app-sigilo:decisions/002 - Fila nova"), ("absorb-check", "Fila de pagamento no webhook de estoque com reenvio"),
                 ("absorb-check", "Fila de pagamento no webhook de estoque", "--project", "app-sigilo"), ("insights",), ("insights", "--json")):
        r = roda("rs", args, cwd)
        exige(f"sem texto restrito ({onde}): {' '.join(args)[:60]}", r.returncode == 0 and not any(s in r.stdout for s in SEGREDOS))
exige("o dono vê com --sem-politica", "CARTAORESTRITO" in roda("rs", ("--sem-politica", "insights"), loja).stdout)
shutil.rmtree(home)
sys.exit(1 if falhas else 0)
