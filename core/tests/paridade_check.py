"""Compara `cemv check` com `scripts/check_vault.py`. Uso: python3 -I core/tests/paridade_check.py"""
import json, os, shutil, subprocess, sys, tempfile
from datetime import date, timedelta

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
home = os.path.realpath(tempfile.mkdtemp(prefix="par-check-"))
env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "HOME": home}
velho = (date.today() - timedelta(days=20)).isoformat()
falhas = 0


def w(rel, t):
    p = os.path.join(home, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(t)


v = "dev/app-loja/app-lojaSecondBrain"
w(v + "/_secondbrain.md", '---\nschema: 2\nsensibilidade: secretissima\npapeis:\n  decisoes: decisions/\n  features: features/\n  rfcs: rfcs/\n  devtrack: devtrack/\nextras:\n  - { path: extra/, descricao: "x" }\n---\n')
w(v + "/ESTADO.md", f"---\norigem: rascunho\natualizado: {velho}\n---\n\n# E\n" + "linha\n" * 45)
w(v + "/decisions/001 - Velha.md", "---\ntipo: decisao\ndata: 2026-01-01\nstatus: substituida\nsubstituida-por: \"[[003 - Nova]]\" 003\n---\n\n# Velha\n")
w(v + "/decisions/002 - Cita.md", f"---\ntipo: decisao\ndata: 2026-01-02\nstatus: aceita\nrevisar-em: {velho}\n---\n\n# Cita\n\nVer [[001 - Velha]], [[nao existe]], [[pasta/002 - Cita]], [[#secao]], `[[em codigo]]`.\n")
w(v + "/decisions/003 - Nova.md", "---\ntipo: decisao\ndata: 2026-01-03\nstatus: aceita\nresumo: troca\nsubstitui: 001\n---\n\n# Nova\n\nTroca [[001 - Velha]] e cita [[decisions/002 - Cita.md|apelido]].\n")
w(v + "/decisions/003 - Repetida.md", "---\ntipo: decisao\ndata: ontem\nstatus: talvez\nsubstitui: 009\n---\n\n# R\n\ntoken ghp_" + "a" * 36 + "\n[[sumiu]]\n")
w(v + "/decisions/004 - Sub.md", "---\ntipo: decisao\ndata: 2026-01-04\nstatus: substituída\nresumo: r\n---\n\n# S\n")
w(v + "/features/001 - F.md", "---\ntipo: feature\ndata: 2026-02-01\n---\n\n# F\n\n[NEEDS CLARIFICATION: x]\n")
w(v + "/quebrada.md", "---\ntipo: nota\nsem fim\n")
w(v + "/diverge.md", "---\nmapa:\n  a:\n    b: 1\nnumero: 002\n---\n\n# D\n")
w(v + "/sem.md", "# sem frontmatter\n")
w("dev/app-loja/CLAUDE.md", f"Ver `~/nao/existe.md`, {home}/outro/sumiu e ~/dev/app-loja/CLAUDE.md e ~/glob/*.md.\n")
w("dev/app-loja/sub/CLAUDE.md", "nada\n")
bom = "dev/app-bom/app-bomSecondBrain"
w(bom + "/_secondbrain.md", "---\nschema: 2\npapeis:\n  devtrack: devtrack/\n---\n")
w(bom + "/devtrack/ok.md", "---\ntipo: devtrack\ndata: 2026-01-01\nresumo: r\n---\n\n# ok\n")
mem = ".claude/projects/" + "".join(c if c.isalnum() and c.isascii() else "-" for c in os.path.join(home, "dev/app-loja")) + "/memory"
w(mem + "/MEMORY.md", "- [a](a.md)\n- [x](sumiu.md)\n" + "l\n" * 220)
w(mem + "/a.md", "a\n")
w(mem + "/orfa.md", "o\n")
semind = "dev/app-semindice/app-semindiceSecondBrain"
w(semind + "/_secondbrain.md", "---\nschema: 2\ntipo-vault: x\n---\n")
os.makedirs(os.path.join(home, ".claude/projects/" + "".join(c if c.isalnum() else "-" for c in os.path.join(home, "dev/app-semindice")) + "/memory"))

subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CEMV = os.path.join(RAIZ, "core/target/debug/cemv")
PY = [sys.executable, "-I", os.path.join(RAIZ, "scripts/check_vault.py")]


def confere(nome, a, b):
    global falhas
    falhas += a != b
    print(f"{nome}: {'igual' if a == b else 'DIFERENTE'}")
    if a != b:
        print("  py:", repr(a)[:1200], "\n  rs:", repr(b)[:1200])


def ordenado(r):          # o Python segue a ordem do sistema de arquivos; o Rust, a de nome
    for k, val in list(r.items()):
        if isinstance(val, list):
            r[k] = sorted(val, key=json.dumps)
    for k in ("links_quebrados", "orfas"):
        if k in r["memoria"]:
            r["memoria"][k] = sorted(r["memoria"][k])
    return r


roda = lambda cmd, *a: subprocess.run([*cmd, *a], env=env, cwd=home, capture_output=True, text=True)
for vault in (v, bom, semind):
    alvo = os.path.join(home, vault)
    a, b = roda(PY, alvo, "--json"), roda([CEMV, "check"], alvo, "--json")
    ja, jb = json.loads(a.stdout), json.loads(b.stdout or "null")
    confere(f"json {vault.split('/')[1]}", (ordenado(ja), a.returncode), (jb and ordenado(jb), b.returncode))
    a, b = roda(PY, alvo), roda([CEMV, "check"], alvo)
    confere(f"texto {vault.split('/')[1]}", (sorted(a.stdout.splitlines()), a.returncode), (sorted(b.stdout.splitlines()), b.returncode))
for nota in ("decisions/001 - Velha.md", "decisions/002 - Cita.md", "decisions/003 - Nova.md", "decisions/003 - Repetida.md", "decisions/004 - Sub.md",
             "features/001 - F.md", "quebrada.md", "sem.md", "diverge.md"):
    alvo = os.path.join(home, v, nota)
    a, b = roda(PY, "--nota", alvo), roda([CEMV, "check"], "--nota", alvo)
    confere(f"nota {nota}", (a.stdout, a.returncode), (b.stdout, b.returncode))
shutil.rmtree(home)
sys.exit(1 if falhas else 0)
