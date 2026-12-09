"""Compara `cemv board` e `cemv spec` com o `xmem.py`: saída, código e arquivos gravados, cada lado no seu HOME.
Uso: python3 -I core/tests/paridade_cli_quadro.py"""
import difflib, json, os, re, shutil, subprocess, sys, tempfile
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOJE = date.today()
ISO = lambda d: "%d-W%02d" % d.isocalendar()[:2]
base_env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "CEMV_SEM_USO": "1", "GIT_CONFIG_GLOBAL": "/dev/null"}


def monta(home):
    def w(rel, t):
        p = os.path.join(home, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w", encoding="utf-8").write(t)
    for proj, extra in (("loja", ""), ("cofre", "sensibilidade: alta\n")):
        v = f"dev/{proj}/{proj}SecondBrain"
        w(v + "/_secondbrain.md", f"---\nschema: 2\n{extra}quadro-capacidade: 1\npapeis:\n  devtrack: devtrack/\n  features: features/\n---\n")
        for i, dias in enumerate((90, 20, 2)):
            d = (HOJE - timedelta(days=dias)).isoformat()
            w(f"{v}/devtrack/{d} - S{i}.md", f"---\ndata: {d}\n---\n\n# S{i}\n\n- [ ] Revisar o fluxo {proj} numero {i} do pagamento\n- [x] Publicar a pagina {i} do estoque {proj}\n- [ ] Corrigir o relatorio mensal {i} de vendas {proj}\n")
        velho = ISO(HOJE - timedelta(days=21))
        w(v + "/quadro.md", f"---\nkanban-plugin: board\nschema: 1\n---\n\n## Fazendo\n\n- [ ] Cartao manual de {proj} em andamento #P1 ^m000001\n  semana:: {velho}\n\n## A fazer\n\n- [ ] Cartao com prazo futuro {proj} ^m000002\n  semana:: {velho}\n  prazo:: {HOJE + timedelta(days=2)}\n- [ ] Cartao atrasado {proj} ^m000003\n  semana:: {velho}\n  prazo:: {HOJE - timedelta(days=4)}\n\n## Bloqueado\n\n- [ ] Cartao travado {proj} ^m000004\n  semana:: {velho}\n")
        w(v + "/features/001 - Carrinho.md", "# Carrinho\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | soma o total | `test -f app.py` | 🔲 Pendente |\n| CA02 | mostra o total | olhar a tela | ✅ Concluído |\n| CA03 | falha de propósito | `test -f nao-existe` | 🔲 Pendente |\n\n## Arquivos por critério\n\n- CA01: app.py\n")
        w(f"dev/{proj}/app.py", "total = 0\n")
    return home


homes = {l: monta(tempfile.mkdtemp(prefix=f"par-q{l}-")) for l in ("py", "rs")}
subprocess.run(["cargo", "build", "-q", "--bin", "cemv"], cwd=os.path.join(RAIZ, "core"), check=True)
CMD = {"py": [sys.executable, "-I", os.path.join(RAIZ, "scripts/xmem.py")], "rs": [os.path.join(RAIZ, "core/target/debug/cemv")]}


def rodar(lado, args, onde):
    h = homes[lado]
    return subprocess.run(CMD[lado] + list(args), env={**base_env, "HOME": h}, cwd=os.path.join(h, onde), capture_output=True, text=True)


def limpa(lado, t):
    t = t.replace(homes[lado], "~")
    t = re.sub(r"Brain-[0-9a-f]{10}", "Brain-HASH", t)      # o nome da pasta de dados depende do caminho
    t = re.sub(r"\bm(?!00000)[0-9a-f]{6}\b", "mXXXXXX", t)
    t = re.sub(r"\d{4}-\d\d-\d\dT[\d:.]+|\d{8}-\d{6}-\d+", "AGORA", t)
    t = re.sub(r'"duracao": [\d.]+', '"duracao": 0', t)
    return re.sub(r"\([\d.]+ s\)", "(0 s)", t)


def vaults(lado):
    out = {}
    for d, _, fs in os.walk(os.path.join(homes[lado], "dev")):
        for f in fs:
            if f.endswith(".md"):
                p = os.path.join(d, f)
                out[os.path.relpath(p, homes[lado])] = limpa(lado, open(p, encoding="utf-8").read())
    return out


falhas = 0


def caso(*args, onde="dev/loja"):
    global falhas
    a, b = rodar("py", args, onde), rodar("rs", args, onde)
    x, y = limpa("py", a.stdout), limpa("rs", b.stdout)
    if "--json" in args:
        x, y = json.loads(x or "null"), json.loads(y or "null")
    va, vb = vaults("py"), vaults("rs")
    ok = x == y and (a.returncode != 0) == (b.returncode != 0) and va == vb
    falhas += not ok
    print(f"{' '.join(args)}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        print(a.returncode, b.returncode, a.stderr[-300:], b.stderr[-300:])
        print("\n".join(list(difflib.unified_diff(limpa("py", a.stdout).splitlines(), limpa("rs", b.stdout).splitlines(), lineterm=""))[:20]))
        for k in va:
            if va[k] != vb.get(k):
                print(k, "\n".join(list(difflib.unified_diff(va[k].splitlines(), (vb.get(k) or "").splitlines(), lineterm=""))[:20]))
    return a


for l in homes:
    rodar(l, ("index",), "dev/loja")
for sub in ("show", "summary", "ready", "semana", "agenda", "revisao"):
    caso("board", sub)
    caso("board", sub, "--json")
    caso("board", sub, "--project", "loja")
caso("board", "show", "--ocultos")
caso("board", "show", "--todos", "--limit", "4")
caso("board", "proposals", "--older-than", "30")
caso("board", "semana", "--semana", "esta", "--project", "loja")
caso("board", "semana", "--semana", "anterior")
caso("board", "semana", "--semana", "backlog")
caso("board", "revisao", "--project", "loja", "--aplicar")
caso("board", "revisao", "--project", "loja", "--aplicar", "--dry-run")
caso("board", "revisao", "--project", "loja", "--aplicar", "--sim")
caso("board", "add", "loja", "Escrever o manual do caixa", "--prazo", "+3d", "--prioridade", "P2", "--etiqueta", "doc", "--etiqueta", "caixa", "--responsavel", "Dev Exemplo")
caso("board", "add", "loja", "Outro", "--dry-run")
caso("board", "plan", "loja", "m000001", "--semana", "proxima")
caso("board", "plan", "loja", "m000004", "--semana", "backlog", "--prazo", "amanha")
caso("board", "plan", "loja", "m000001", "--semana", "xx")
caso("board", "prazo", "loja", "m000002", "fim-da-semana")
caso("board", "prazo", "loja", "m000002", "--limpar")
caso("board", "verificar", "loja", "m000002", "olhei na tela")
caso("board", "move", "loja", "m000003", "bloqueado", "--bloqueado-por", "m000004", "--prioridade", "P0", "--etiqueta", "x")
caso("board", "discard", "loja", "m000004")
caso("board", "discard", "loja", "m000004", "--sim")
caso("board", "discard", "loja", "--older-than", "30", "--sim")
caso("board", "discard", "cofre", "m000004", "--sim", onde="dev/cofre")
caso("board", "add", "cofre", "Sem confirmar", onde="dev/cofre")
caso("board", "add", "cofre", "Com confirmar", "--confirmo", onde="dev/cofre")
caso("board", "show", "--project", "cofre")
caso("spec", "status")
caso("spec", "status", "--json")
caso("spec", "relatorio")
caso("spec", "sistema")
caso("spec", "afetados", "app.py")
caso("spec", "afetados", "app.py", "--json")
caso("spec", "aprovar", "--spec", "1")
caso("spec", "verificar", "--spec", "1")
caso("spec", "aprovar", "--spec", "1", "--sim")
caso("spec", "aprovar", "--spec", "1")
caso("spec", "verificar")
caso("spec", "verificar", "--spec", "1", "--json")
caso("spec", "status")
caso("spec", "relatorio", "loja")
caso("spec", "sistema", "--gravar")
caso("spec", "sistema", "--gravar", "--sim")
caso("spec", "status", "cofre", onde="dev/cofre")
# privacidade: de outro projeto, o texto do cofre não sai
for args in (("board", "show", "--project", "cofre"), ("board", "add", "cofre", "Qualquer", "--confirmo", "--dry-run"), ("spec", "status", "cofre"),
             ("spec", "relatorio", "cofre"), ("spec", "sistema", "cofre"), ("board", "agenda", "--project-atual", "cofre")):
    r = rodar("rs", args, "dev/loja")
    ok = not re.search(r"Cartao|soma o total|fluxo cofre|pagina \d do estoque cofre", r.stdout + r.stderr)
    falhas += not ok
    print(f"restrito {' '.join(args)}: {'fechado' if ok else 'VAZOU'}")
for h in homes.values():
    shutil.rmtree(h)
sys.exit(1 if falhas else 0)
