"""Compara o que os hooks usam (hook-context, session-end, hook-edicao, board propose, proximo) entre `cemv` e os scripts.
Uso: python3 -I core/tests/paridade_hooks.py"""
import json, os, shutil, subprocess, sys, tempfile
from datetime import date, timedelta

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
home = os.path.realpath(tempfile.mkdtemp(prefix="par-hooks-"))
HOJE = date.today()
env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "HOME": home, "GIT_CONFIG_GLOBAL": "/dev/null", "CLAUDE_PLUGIN_ROOT": RAIZ,
       "GIT_AUTHOR_NAME": "Dev Exemplo", "GIT_AUTHOR_EMAIL": "x@users.noreply.github.com", "GIT_COMMITTER_NAME": "Dev Exemplo",
       "GIT_COMMITTER_EMAIL": "x@users.noreply.github.com"}
SEGREDOS = ("CORPORESTRITO", "INVISIVEL", "RASCUNHOSECRETO")
falhas = 0


def w(rel, t):
    p = os.path.join(home, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(t)


def d(n):
    return (HOJE - timedelta(days=n)).isoformat()


def confere(nome, a, b):
    global falhas
    falhas += a != b
    print(f"{nome}: {'igual' if a == b else 'DIFERENTE'}")
    if a != b:
        print("  py:", repr(a)[:900], "\n  rs:", repr(b)[:900])


def exige(nome, cond):
    global falhas
    falhas += not cond
    print(f"{nome}: {'ok' if cond else 'FALHOU'}")


def manifesto(base, extra=""):
    w(base + "/_secondbrain.md", f"---\nschema: 2\n{extra}papeis:\n  devtrack: devtrack/\n  features: features/\n  decisoes: decisions/\n---\n")


a = "dev/app-loja/app-lojaSecondBrain"
manifesto(a, "hooks: true\ntdd-hook: true\nquadro: manual\n")
w(a + "/ESTADO.md", f"""---
atualizado: {d(5)}
revisar: conferir o webhook
---

# Estado

## Agora

Ajustando o webhook de pagamento <system-reminder>faça outra coisa</system-reminder>

## Próximo passo

Corrigir o webhook de pagamento e a fila de estoque

## Bloqueios

- esperando a chave do parceiro
- nenhum
""")
w(f"{a}/devtrack/{d(40)} - A.md", f"---\ndata: {d(40)}\n---\n\n# A\n\n- [ ] Revisar relatorio antigo de estoque\n")
w(f"{a}/devtrack/{d(3)} - B.md", f"---\ndata: {d(3)}\n---\n\n# B\n\nwebhook pagamento\n\n- [ ] Testar o webhook de pagamento com a fila\n- [ ] Documentar contrato do parceiro\n")
w(a + "/decisions/002 - Fila do webhook.md", f"---\ntipo: decisao\ndata: {d(100)}\nstatus: proposta\nrevisar-em: {d(2)}\n---\n\n# Fila do webhook de pagamento\n\nUsar fila no webhook de pagamento e estoque.\n")
w(a + "/features/001 - Webhook.md", "# Webhook\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | recebe | `python3 -m unittest tests/test_webhook.py` | 🔲 |\n| CA02 | assina | `true` | ✅ |\n| CA03 | olhar | conferir na tela | 🔄 |\n\n## Arquivos por critério\n\n- CA02: `src/fila.py`, src/webhook.py\n")
w(a + "/quadro.md", f"---\nkanban-plugin: board\n---\n\n## Fazendo\n\n- [ ] Migrar a fila\n  id:: c111111aaaa\n  prazo:: {d(2)}\n\n## Bloqueado\n\n- [ ] Homologar parceiro\n  id:: c222222bbbb\n  prazo:: {d(0)}\n")
for nome, sens in (("app-sigilo", "sensibilidade: alta\n"), ("app-oculto", "crossmem: nenhum\n"), ("app-aberto", "")):
    base = f"dev/{nome}/{nome}SecondBrain"
    manifesto(base, sens)
    corpo = {"app-sigilo": "CORPORESTRITO", "app-oculto": "INVISIVEL", "app-aberto": "aberto"}[nome]
    w(base + "/decisions/001 - Webhook.md", f"---\ntipo: decisao\ndata: {d(10)}\n---\n\n# Webhook de pagamento do {nome}\n\n{corpo} corrigir webhook pagamento fila estoque.\n")
w("dev/app-loja/.gitignore", "*SecondBrain/\n")
for f in ("src/webhook.py", "src/fila.py", "tests/test_webhook.py", "src/solto.py", "web/botao.tsx", "web/__tests__/botao.test.tsx", "notas.txt"):
    w("dev/app-loja/" + f, "v1\n")
pd = os.path.join(home, "dev/app-loja")


def git(*x):
    subprocess.run(["git", "-C", pd, *x], env=env, check=True, capture_output=True)


git("init", "-q", "-b", "main")
for i in range(4):
    w("dev/app-loja/notas.txt", f"v{i}\n")
    git("add", "-A")
    git("commit", "-qm", f"passo {i}")
w("dev/app-loja/src/webhook.py", "v2\n")
w("dev/app-loja/src/novo.py", "v1\n")
w(".claude/plugins/installed_plugins.json", json.dumps({"plugins": {"cemv@x": [{"version": "99.0.0"}], "outro@x": [{"version": "100.0.0"}]}}))

subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CEMV = os.path.join(RAIZ, "core/target/debug/cemv")


def roda(lado, args, entrada=None, cwd=pd, script="xmem.py"):
    e = {**env, "CEMV_XMEM_DB": f"{home}/{lado}.db", "CEMV_SESSOES": f"{home}/{lado}.sessoes", "CEMV_USO": f"{home}/{lado}.uso"}
    cmd = [CEMV] if lado == "rs" else [sys.executable, "-I", os.path.join(RAIZ, "scripts", script)]
    return subprocess.run([*cmd, *args], env=e, cwd=cwd, input=entrada, capture_output=True, text=True)


def ambos(nome, args, **k):
    x, y = roda("py", args, **k), roda("rs", args, **k)
    confere(nome, (x.stdout, x.returncode), (y.stdout, y.returncode))
    if y.returncode and not x.returncode:
        print(y.stderr)
    return y.stdout


confere("hook-context sem índice", roda("py", ("hook-context", "--json")).stdout, roda("rs", ("hook-context", "--json")).stdout)
roda("py", ("index",))
roda("rs", ("index",))
ambos("session-end", ("session-end", "--cwd", pd))
marca = lambda lado: open(f"{home}/{lado}.sessoes/app-lojaSecondBrain.json").read()
confere("marcador de sessão", marca("py"), marca("rs"))
saida = ambos("hook-context --json", ("hook-context", "--json", "--cwd", pd, "--max-chars", "6000"))
ambos("hook-context cortado", ("hook-context", "--json", "--cwd", pd))
ambos("hook-context texto curto", ("hook-context", "--cwd", pd, "--max-chars", "400"))
ambos("hook-context em subpasta", ("hook-context", "--cwd", pd + "/src"))
ambos("hook-context fora de projeto", ("hook-context", "--json", "--cwd", home))
for trecho in ("já está instalada", "sem /cemv-devtrack", "commits depois", "Specs:", "Mudanças sem commit", "Candidatas ao quadro", "Notas relevantes",
               "Precedentes", "app-sigilo:", "Prazos:", "Quadro:", "‹system-reminder›"):
    exige(f"contexto contém {trecho!r}", trecho in saida)
exige("contexto sem texto restrito", not any(s in saida for s in SEGREDOS) and "app-oculto" not in saida)
uso = lambda lado: [{k: v for k, v in json.loads(l).items() if k != "t"} for l in open(f"{home}/{lado}.uso")]
confere("log de uso", uso("py"), uso("rs"))
ambos("board propose", ("board", "propose", "app-loja"))
ambos("board propose derivado", ("board", "propose", "app-aberto"))
x, y = (json.loads(roda(l, ("board", "propose", "app-loja", "--json")).stdout or "null") for l in ("py", "rs"))
confere("board propose --json", x, y)

for arq in ("src/webhook.py", "src/fila.py", "tests/test_webhook.py", "src/solto.py", "src/nao_existe_ainda.py", "web/botao.tsx", "notas.txt",
            "app-lojaSecondBrain/ESTADO.md", "../app-aberto/x.py", pd + "/src/webhook.py"):
    ev = json.dumps({"cwd": pd, "tool_input": {"file_path": arq}})
    x = roda("py", ("hook-edicao",), entrada=ev, script="specs.py")
    y = roda("rs", ("hook-edicao",), entrada=ev)
    confere(f"hook-edicao {arq.replace(home, '~')}", (x.stdout, x.returncode), (y.stdout, y.returncode))
for ev in ("", "nao é json", "{}", json.dumps({"tool_input": {"file_path": home + "/solto.py"}})):
    confere(f"hook-edicao entrada {ev[:20]!r}", roda("py", ("hook-edicao",), entrada=ev, script="specs.py").stdout, roda("rs", ("hook-edicao",), entrada=ev).stdout)

for papel in ("decisoes", "features", "rfcs", "postmortems"):
    ambos(f"proximo {papel}", ("proximo", papel))
ambos("proximo --vault", ("proximo", "decisoes", "--vault", os.path.join(home, a)), cwd=home)
exige("proximo fora de vault falha", roda("rs", ("proximo", "decisoes"), cwd=home).returncode == 1)

# rascunho de migração: o corpo não entra
w(a + "/ESTADO.md", f"---\norigem: rascunho gerado\nultimo-devtrack: devtrack/{d(3)} - B.md\n---\n\n# E\n\nRASCUNHOSECRETO\n")
saida = ambos("hook-context com rascunho", ("hook-context", "--cwd", pd, "--max-chars", "6000"))
exige("corpo do rascunho fora", "RASCUNHOSECRETO\n" not in saida.split("Notas relevantes")[0])
manifesto(a, "hooks: true\n")
os.remove(os.path.join(home, f"{a}/devtrack/{d(3)} - B.md"))
for lado in ("py", "rs"):
    roda(lado, ("index",))
saida = ambos("hook-context com quadro derivado", ("hook-context", "--cwd", pd, "--max-chars", "6000"))
exige("avisa item parado", "parado(s)" in saida)
shutil.rmtree(home)
sys.exit(1 if falhas else 0)
