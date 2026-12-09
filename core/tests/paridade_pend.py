"""Compara core/src/pend.rs com scripts/pend.py. Uso: python3 -I core/tests/paridade_pend.py"""
import json, os, random, subprocess, sys
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(RAIZ, "scripts"))
import pend

random.seed(11)
PAL = ("login pagamento estoque relatório busca instalador banco migrar corrigir testar chave exposta token roadmap fase 2 "
       "pendente nenhum nada a ver ainda não foi qualquer poder app.ts `config` login. #tarefa x#tarefa #Tarefa 2026 "
       "para como Windows ação ÇÃO commit - * > ?").split()
frase = lambda: " ".join(random.choice(PAL) for _ in range(random.randint(1, 10)))
textos = [frase() for _ in range(3000)] + ["Nada a ver: corrigir o login", "nada feito", "Migrar o banco para o PG 16?",
          "O serviço volta sozinho?", "", "**Nenhum commit feito**", "#tarefa", "a  #tarefa  b"]
projetos = []
for _ in range(60):
    caixas = [{"text": frase(), "checked": random.random() < .25, "data": (date(2026, 1, 1) + timedelta(days=random.randint(0, 90))).isoformat(),
               "rel": f"devtrack/{random.randint(0, 9)}.md", "kind": random.choice(["devtrack"] * 4 + ["feature"]), "line": i}
              for i in range(40)]
    projetos.append({"caixas": caixas, "ultimo": "2026-04-05", "vivos": [frase() for _ in range(4)]})

unit = [[pend.marcada(t), pend.limpa_marcador(t), pend.risco(t), sorted(pend.tokens(t)), pend.ruido(t), pend.ruido(t, "feature")] for t in textos]
proj = []
for c in projetos:
    p = pend.Projeto(c["caixas"], c["ultimo"], c["vivos"])
    for r in c["caixas"]:
        e, ev, s = p.classificar(r["text"], r["data"], r["rel"])
        proj.append([e, ev, f"{s:.9f}"])
r = subprocess.run(["cargo", "run", "-q", "--example", "dump_pend"], cwd=os.path.join(RAIZ, "core"),
                   input=json.dumps({"textos": textos, "projetos": projetos}), capture_output=True, text=True)
if r.returncode:
    sys.exit(r.stderr[-3000:])
real = json.loads(r.stdout)
falhas = 0
for nome, esp in (("unit", unit), ("proj", proj)):
    dif = [(i, a, b) for i, (a, b) in enumerate(zip(esp, real[nome])) if a != b]
    falhas += len(dif) + abs(len(esp) - len(real[nome]))
    print(f"{nome}: {len(esp)} casos, {len(dif)} diferenças", *dif[:4], sep="\n")
print("estados:", {e: sum(1 for x in proj if x[0] == e) for e in {x[0] for x in proj}})
sys.exit(1 if falhas else 0)
