"""Indexa os mesmos vaults fictícios com o Python e com o Rust e compara banco e buscas. Uso: python3 -I core/tests/paridade_indice.py"""
import json, os, random, shutil, sqlite3, subprocess, sys, tempfile
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
random.seed(3)
home = tempfile.mkdtemp(prefix="paridade-idx-")


def w(rel, texto):
    p = os.path.join(home, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    open(p, "w", encoding="utf-8").write(texto)


PAL = ("pagamento estoque login relatório busca índice quadro cartão migração banco esquema decisão padrão erro token sessão "
       "contrato parceiro autenticação autenticar decisões max_retries RLS parseDate webhook fila cache deploy rollback").split()
fr = lambda a=6, b=18: " ".join(random.choice(PAL) for _ in range(random.randint(a, b))).capitalize() + "."
man = lambda extra="": f"---\nschema: 2\n{extra}backup: true\npapeis:\n  devtrack: devtrack/\n  decisoes: decisions/\n  features: features/\n  estado: ESTADO.md\n---\n\n# m\n"
for proj, extra in (("proj_a", ""), ("proj_b", ""), ("proj_res", "sensibilidade: alta\n"), ("proj_nao", "crossmem: nenhum\n")):
    base = f"dev/{proj}/{proj}SecondBrain"
    w(base + "/_secondbrain.md", man(extra))
    w(base + "/ESTADO.md", f"---\ntipo: estado\natualizado: 2026-11-20\n---\n\n# Estado\n\n## Agora\n\n{fr()}\n\n- [ ] {fr()}\n")
    for i in range(1, 13):
        sup = f"substitui: {i - 1:03d}\n" if i == 5 else ""
        w(f"{base}/decisions/{i:03d} - Tema {i}.md", f"---\ntipo: decisao\ndata: 2026-10-{i:02d}\nstatus: aceita\n{sup}tags: [a, b]\n---\n\n# {i:03d} — {fr(2, 4)}\n\n## Contexto\n\n{fr()} Ver [[{(i % 12) + 1:03d} - Tema {(i % 12) + 1}]].\n\n## Decisão\n\n{fr(30, 60)}\n")
        w(f"{base}/devtrack/2026-11-{i:02d} - Sessao.md", f"---\ntipo: devtrack\r\ndata: 2026-11-{i:02d}\r\n---\r\n\r\n# Sessão {i}\r\n\r\n{fr()}\r\n\r\n- [ ] {fr()}\r\n- [x] {fr()}\r\n")
    w(f"{base}/features/001 - Longa.md", "# Longa\n\n## Parte\n\n" + "\n\n".join(fr(40, 60) for _ in range(12)) + "\n")
    w(f"{base}/solta.md", "---\nresumo: Uma frase sobre " + fr(3, 5) + "\n---\n\nsem título\n\n```\n[[ignorado]]\n```\n")
    w(f"{base}/quebrado.md", "---\ntitulo: a: b\nstatus: obsoleta\n---\n\n# Quebrado\n\n" + fr() + "\n")
    w(f"dev/{proj}/CLAUDE.md", "# Regras\n\n" + fr() + "\n")
    mem = ".claude/projects/" + "".join(ch if ch.isalnum() else "-" for ch in os.path.join(home, "dev", proj)) + "/memory"
    w(mem + "/aprendizado.md", f"---\nname: aprendizado-x\ndescription: {fr(3, 6)}\nmetadata:\n  type: feedback\n---\n\n{fr()}\n")
consultas = ["autenticação do login", "decisões sobre pagamento", "max_retries no webhook", "RLS banco", "parseDate", "cache deploy rollback",
             "contrato parceiro", "xyzinexistente", "índice e busca", "quadro cartão migração"] + [fr(2, 5) for _ in range(20)]


def banco(db):
    c = sqlite3.connect(db)
    path = {r[0]: r[1] for r in c.execute("select id,path from notes")}
    ch = {r[0]: (path[r[1]], r[2]) for r in c.execute("select id,note_id,ord from chunks")}
    return {
        "notes": sorted(c.execute("select path,project,vault,rel,kind,title,tipo,data,status,tags,sens,policy,hash,inactive,size from notes")),
        "chunks": sorted((path[n], o, h, t, tuple(json.loads(tf).items())) for n, o, h, t, tf in c.execute("select note_id,ord,heading,text,tf from chunks")),
        "todos": sorted((path[r[0]],) + r[1:] for r in c.execute("select * from todos")),
        "edges": sorted((path[a], path[b], t, round(s, 4), o) for a, b, t, s, o in c.execute("select * from edges")),
        "idf": sorted((t, round(v, 9)) for t, v in c.execute("select * from idf")),
        "post": sorted((t, ch[i], round(v, 9)) for t, i, v in c.execute("select * from post")),
        "meta_fm": sorted((path[int(k[3:])], sorted(json.loads(v).items())) for k, v in c.execute("select * from meta where k like 'fm:%'")),
    }


env = {"HOME": home, "PATH": os.environ["PATH"], "LC_ALL": "C.UTF-8", "CEMV_SEM_USO": "1",
       "CARGO_HOME": os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo")),
       "RUSTUP_HOME": os.environ.get("RUSTUP_HOME", os.path.expanduser("~/.rustup"))}
dbp, dbr = os.path.join(home, "py.db"), os.path.join(home, "rs.db")
py = f"""
import sys, json; sys.path.insert(0, {os.path.join(RAIZ, 'scripts')!r}); import xmem
c = xmem.index(quiet=True)
out = []
for q in {consultas!r}:
    out.append([[xmem.ref(h['row']), '%.9f' % h['score'], xmem.fmt_hit(h, q, 'proj_a', False, 1)] for h in xmem.hybrid(c, q, k=6)])
print(json.dumps(out))
"""
subprocess.run(["cargo", "build", "-q", "--example", "dump_indice"], cwd=os.path.join(RAIZ, "core"), check=True)
p = subprocess.run([sys.executable, "-I", "-c", py], env={**env, "CEMV_XMEM_DB": dbp}, capture_output=True, text=True)
r = subprocess.run([os.path.join(RAIZ, "core/target/debug/examples/dump_indice")], env={**env, "CEMV_XMEM_DB": dbr},
                   input=json.dumps({"consultas": consultas}), capture_output=True, text=True)
if p.returncode or r.returncode:
    sys.exit(p.stderr[-3000:] + r.stderr[-3000:])
falhas = 0
a, b = banco(dbp), banco(dbr)
for t in a:
    so_py = [x for x in a[t] if x not in b[t]]
    so_rs = [x for x in b[t] if x not in a[t]]
    falhas += len(so_py) + len(so_rs)
    print(f"{t}: {len(a[t])} linhas, {len(so_py)} só no Python, {len(so_rs)} só no Rust")
    for lado, xs in (("py", so_py), ("rs", so_rs)):
        for x in xs[:2]:
            print("   ", lado, str(x)[:300])
esp, real = json.loads(p.stdout), json.loads(r.stdout)["buscas"]
ordem = sum(1 for x, y in zip(esp, real) if [h[0] for h in x] != [h[0] for h in y])
exato = sum(1 for x, y in zip(esp, real) if x != y)
print(f"buscas: {len(esp)} consultas, {sum(map(len, esp))} resultados, {ordem} com ordem diferente, {exato} com texto ou nota diferente")
for q, x, y in zip(consultas, esp, real):
    if x != y:
        print(" ", q, [h for h in x if h not in y][:1], [h for h in y if h not in x][:1])
        break
shutil.rmtree(home)
sys.exit(1 if falhas or exato else 0)
