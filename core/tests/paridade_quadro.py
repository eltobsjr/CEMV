"""Compara core/src/quadro.rs com scripts/board.py: cartões e arquivos gravados. Uso: python3 -I core/tests/paridade_quadro.py"""
import json, os, random, shutil, subprocess, sys, tempfile
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOJE = date.today()
PAL = "pagamento estoque login relatorio busca indice contrato parceiro webhook fila cache deploy migracao banco corrigir testar".split()


def montar():
    random.seed(21)
    home = tempfile.mkdtemp(prefix="par-q-")

    def w(rel, t):
        p = os.path.join(home, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w", encoding="utf-8").write(t)
    fr = lambda: " ".join(random.sample(PAL, 4)).capitalize()
    for proj, extra in (("proj_a", "quadro-alerta: 5\n"), ("proj_res", "sensibilidade: alta\n"), ("proj_man", "quadro: manual\n"), ("proj_off", "quadro: off\n")):
        base = f"dev/{proj}/{proj}SecondBrain"
        w(base + "/_secondbrain.md", f"---\nschema: 2\n{extra}papeis:\n  devtrack: devtrack/\n  features: features/\n  estado: ESTADO.md\n---\n")
        todos = []
        for i, dias in enumerate((200, 90, 40, 20, 10, 3, 1)):
            d = (HOJE - timedelta(days=dias)).isoformat()
            itens = [fr() for _ in range(4)]
            todos += itens
            corpo = "".join(f"- [ ] {t}\n" for t in itens) + f"- [x] {todos[max(0, len(todos) - 7)]} agora\n- [ ] Ficou pronto?\n- [ ] Nada feito\n- [ ] {fr()} #tarefa\n"
            w(f"{base}/devtrack/{d} - S{i}.md", f"---\ntipo: devtrack\ndata: {d}\n---\n\n# S{i}\n\n{corpo}")
        w(base + "/ESTADO.md", f"---\ntipo: estado\n---\n\n# Estado\n\n## Próximo passo\n\n1. {todos[-1]}\n2. {todos[-5]}\n")
        w(base + "/features/001 - F.md", "# F\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | a | `true` | 🔲 |\n| CA02 | b | olhar | ✅ |\n| CA03 | c | `true` | ✅ |\n")
        w(base + "/quadro.md", "---\nkanban-plugin: board\nschema: 1\ntipo: quadro\natualizado: 2020-01-01\nminha-chave: 1\n---\n\n> Quadro de x.\n\nTexto meu antes.\n\n"
          "## A fazer\n\n- [ ] Cartão velho à mão #P0 #ui ^m000001\n  prazo:: 2026-01-01\n  nota livre minha\nlinha solta\n\n## Feito\n\n- [x] Sem id nenhum\n\n## Minha seção\n\nfica aqui\n")
    return home


def ler(home):
    out = {}
    for r, _, fs in os.walk(os.path.join(home, "dev")):
        for f in fs:
            if f.endswith(".md"):
                p = os.path.join(r, f)
                out[os.path.relpath(p, home)] = open(p, encoding="utf-8").read()
    return out


hp, hr = montar(), montar()
base_env = {"PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "CEMV_SEM_USO": "1"}
py = f"""
import sys, json; sys.path.insert(0, {os.path.join(RAIZ, 'scripts')!r}); import xmem, board
c = xmem.index(quiet=True)
todos = board.build(c, None, None, ocultos=True); outro = board.build(c, None, 'proj_a')
passos = []
for passo in ['mover','mover2','descartar','manual','sensivel','simular']:
    proj = 'proj_res' if passo == 'sensivel' else 'proj_a'
    cards = board.build(c, proj)
    ab = [k for k in cards if k['tipo'] == 'todo' and k['status'] != 'feito']
    kw = {{}}
    if passo == 'mover':
        campos = board.campos_ao_mover(ab[0], 'feito'); campos['bloqueado-por'] = 'cabc'
        m = [board.change_from_card(ab[0], 'feito', 'P1', ['api'], campos)]
    elif passo == 'mover2': m = [board.change_from_card(ab[0], 'fazendo', campos={{'prazo': '2026-12-20'}})]
    elif passo == 'descartar': m = [board.change_from_card(ab[1], 'descartado')]
    elif passo == 'manual': m = [{{'id': 'm123456', 'titulo': 'Cartão à mão', 'col': 'a-fazer'}}]
    elif passo == 'sensivel': m = [board.change_from_card(ab[0], 'feito')]
    else: m = [board.change_from_card(ab[0], 'feito')]; kw['dry_run'] = True
    ef = []
    try:
        _, texto = board.apply_changes(c, proj, m, efeitos=ef, **kw); passos.append({{'texto': texto, 'efeitos': ef}})
    except SystemExit as e:
        passos.append({{'erro': str(e)}})
fim = board.build(c)
print(json.dumps({{'todos': todos, 'outro': outro, 'passos': passos, 'fim': fim, 'prontos': [k['id'] for k in board.prontos(fim)], 'fmt': [board.fmt_card(k) for k in fim]}}))
"""
subprocess.run(["cargo", "build", "-q", "--example", "dump_quadro"], cwd=os.path.join(RAIZ, "core"), check=True)
p = subprocess.run([sys.executable, "-I", "-c", py], env={**base_env, "HOME": hp}, capture_output=True, text=True)
r = subprocess.run([os.path.join(RAIZ, "core/target/debug/examples/dump_quadro")], env={**base_env, "HOME": hr}, capture_output=True, text=True)
if p.returncode or r.returncode:
    sys.exit(p.stderr[-3000:] + r.stderr[-3000:])
a, b = json.loads(p.stdout.replace(hp, "$H")), json.loads(r.stdout.replace(hr, "$H"))
falhas = 0
for k in a:
    x, y = a[k], b[k]
    if x == y:
        print(f"{k}: igual ({len(x)})")
        continue
    falhas += 1
    print(f"{k}: DIFERENTE ({len(x)} py, {len(y)} rs)")
    for i, (m, n) in enumerate(zip(x, y)):
        if m != n:
            if isinstance(m, dict):
                print("   item", i, {kk: (m.get(kk), n.get(kk)) for kk in set(m) | set(n) if m.get(kk) != n.get(kk)})
            else:
                print("   item", i, m, "|", n)
            break
fa, fb = ler(hp), ler(hr)
dif = [f for f in set(fa) | set(fb) if fa.get(f) != fb.get(f)]
print(f"arquivos gravados: {len(fa)}, {len(dif)} diferentes")
if dif:
    import difflib
    print("\n".join(list(difflib.unified_diff((fa.get(dif[0]) or "").splitlines(), (fb.get(dif[0]) or "").splitlines(), lineterm=""))[:30]))
shutil.rmtree(hp); shutil.rmtree(hr)
sys.exit(1 if falhas or dif else 0)
