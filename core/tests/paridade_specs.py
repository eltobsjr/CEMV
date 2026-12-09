"""Compara core/src/specs.rs com scripts/specs.py, rodando comandos de verdade. Uso: python3 -I core/tests/paridade_specs.py"""
import itertools, json, os, random, shutil, subprocess, sys, tempfile
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(RAIZ, "scripts"))
import specs

SPEC = """---
tipo: feature
---

# 001 — Carrinho

| CA | Critério | Verificação | Status |
|----|----------|-------------|--------|
| CA01 | soma | `true` | 🔲 Pendente |
| CA02 | arquivo existe | `test -f src.txt` | 🔄 Em progresso |
| CA03 | quebra | `echo erro; exit 3` | ✅ Concluído |
| CA04 | olho | abrir a tela | ✅ Concluído |
| CA05 | pipe no código | `printf 'a\\|b' \\| grep b` | 🔲 Pendente |
| CA06 | lento | `sleep 9` | 🔲 Pendente |
| CA07 | vazio | {comando ou teste} | 🔲 Pendente |
| CA08 | fora | `true` | ❌ Descartado |
| **CA09** | destrói | `rm -f nada` | ok |

## Arquivos por critério

- CA01: src.txt, ./sub/../src.txt
"""
random.seed(9)
PECAS = ("rm git push status commit npm run test deploy cargo build install python3 -m pip pytest sed -i find . -delete xargs curl -X "
         "> >> 2>&1 /dev/null | || && ; ( ) $( ` A=1 echo => >= <> make db:migrate ./scripts/seed.sh kubectl get apply docker ps").split()
comandos = [" ".join(random.choice(PECAS) for _ in range(random.randint(1, 6))) for _ in range(6000)]


def montar():
    base = tempfile.mkdtemp(prefix="par-spec-")
    vault = os.path.join(base, "proj", "ProjSecondBrain")
    os.makedirs(os.path.join(vault, "features"))
    open(os.path.join(vault, "_secondbrain.md"), "w").write("---\nschema: 2\npapeis:\n  features: features/\n---\n")
    open(os.path.join(vault, "features", "001 - Carrinho.md"), "w").write(SPEC)
    open(os.path.join(base, "proj", "src.txt"), "w").write("x")
    return base, vault


def limpar(x, base):
    """Tira o que muda entre execuções: pasta temporária, hora, duração e caminho do log."""
    if isinstance(x, dict):
        return {k: limpar(v, base) for k, v in x.items() if k not in ("data", "duracao", "log")}
    if isinstance(x, list):
        return [limpar(v, base) for v in x]
    return x.replace(base, "$B") if isinstance(x, str) else x


bp, vp = montar()
br, vr = montar()
os.environ["CEMV_DADOS"] = os.path.join(bp, "dados")
spec = specs.achar_spec(vp, "1")
passos = [specs.situacao(vp), specs.verificar(vp, spec, timeout=2)]
ap = []
for c in ("true", "test -f src.txt", "rm x"):
    try:
        specs.aprovar(vp, c)
        ap.append(True)
    except ValueError:
        ap.append(False)
passos += [ap, specs.verificar(vp, spec, timeout=2), specs.verificar(vp, spec, timeout=2, confirmar=True)]
open(os.path.join(bp, "proj", "src.txt"), "w").write("mudou")
passos += [specs.situacao(vp), open(spec).read()]
esp = {"altera": [specs.altera_estado(c) for c in comandos], "passos": passos}

env = {**os.environ, "CEMV_DADOS": os.path.join(br, "dados")}
subprocess.run(["cargo", "build", "-q", "--example", "dump_specs"], cwd=os.path.join(RAIZ, "core"), check=True)
r = subprocess.run([os.path.join(RAIZ, "core/target/debug/examples/dump_specs")], env=env, capture_output=True, text=True,
                   input=json.dumps({"vault": vr, "comandos": comandos}))
if r.returncode:
    sys.exit(r.stderr[-3000:])
real = json.loads(r.stdout)
falhas = 0
dif = [(c, a) for c, a, b in zip(comandos, esp["altera"], real["altera"]) if a != b]
print(f"altera_estado: {len(comandos)} comandos ({sum(esp['altera'])} alteram), {len(dif)} diferenças", *dif[:5])
falhas += len(dif)
nomes = ["situação inicial", "verificar sem aprovação", "aprovar", "verificar aprovado", "verificar com sim", "situação após mudança", "nota gravada"]
for nome, a, b in zip(nomes, esp["passos"], real["passos"]):
    a, b = limpar(json.loads(json.dumps(a)), bp), limpar(b, br)
    ok = a == b
    falhas += not ok
    print(f"{nome}: {'igual' if ok else 'DIFERENTE'}")
    if not ok:
        for x, y in itertools.zip_longest(json.dumps(a, ensure_ascii=False, indent=0).splitlines(), json.dumps(b, ensure_ascii=False, indent=0).splitlines()):
            if x != y:
                print("   py:", x, "\n   rs:", y)
                break
shutil.rmtree(bp); shutil.rmtree(br)
sys.exit(1 if falhas else 0)
