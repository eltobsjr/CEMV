"""Compara core/src/semana.rs com scripts/semana.py. Uso: python3 -I core/tests/paridade_semana.py"""
import os, subprocess, sys
from datetime import date, timedelta
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(RAIZ, "scripts"))
import semana as sm

esperado = []
for i in range(800):
    hoje = date(2024, 12, 20) + timedelta(days=i)
    s = sm.semana_iso(hoje)
    esperado.append(f"S\t{hoje}\t{s}\t{sm.rotulo(s)}\t{sm.deslocar(s, 1)}")
    for k in (-9, -1, 0, 1, 2, 3, 4, 7, 15, 40):
        p = (hoje + timedelta(days=k)).isoformat()
        f, d, t = sm.situacao(p, hoje)
        esperado.append(f"P\t{hoje}\t{p}\t{f}\t{'-' if d is None else d}\t{t}\t{sm.janela(p, hoje)}")
real = subprocess.run(["cargo", "run", "-q", "--example", "dump_semana"], cwd=os.path.join(RAIZ, "core"),
                      capture_output=True, text=True, check=True).stdout.splitlines()
assert len(real) == len(esperado), (len(real), len(esperado))
dif = [(a, b) for a, b in zip(esperado, real) if a != b]
print(f"{len(esperado)} linhas, {len(dif)} diferenças", *dif[:5], sep="\n")
sys.exit(1 if dif else 0)
