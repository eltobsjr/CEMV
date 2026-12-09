"""Compara core/src/vault.rs com scripts/xmem.py e _vault.py. Uso: python3 -I core/tests/paridade_vault.py"""
import json, os, random, re, subprocess, sys, tempfile, shutil
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(RAIZ, "scripts"))
import xmem, _vault

random.seed(5)
tmp = tempfile.mkdtemp(prefix="paridade-")
CHAVES = ["sensibilidade", "crossmem", "tdd-hook", "quadro", "backup", "versionado", "tipo-vault", "quadro-alerta"]
VALS = ["", "alta", '"Alta"', "ALTA  # x", "'nenhum'", "Titulos", "completo", "talvez", "media", "true", "false", "off",
        "manual", "global", "3", '"', "a#b", "  baixa  ", "SIGILOSA", "ÁLTA"]
manifestos = []
for _ in range(3000):
    nl = random.choice(["\n", "\n", "\r\n"])
    corpo = [f"{random.choice(CHAVES)}:{random.choice([' ', '', '  ', chr(9)])}{random.choice(VALS)}" for _ in range(random.randint(1, 5))]
    manifestos.append(random.choice(["---", "---", "--", " ---"]) + nl + nl.join(corpo) + nl + "---" + nl)
esp_m = []
for t in manifestos:
    open(os.path.join(tmp, "_secondbrain.md"), "w", newline="").write(t)
    m = xmem.manifest_scalars(tmp)
    esp_m.append([m[k] for k in ("sens", "crossmem", "tdd_hook", "quadro_modo", "backup", "versionado", "quadro", "global",
                                  "invalidos", "quadro_alerta", "quadro_capacidade")] + [xmem.crossmem_policy(m["sens"], m["crossmem"])])
os.remove(os.path.join(tmp, "_secondbrain.md"))

PED = ["AKIA", "A" * 16, "ghp_", "a1" * 20, "sk-", "x" * 33, "Bearer ", "senha: ", "SECRET=", "1234 ", "5678-", "x", " ", "\n", "-----BEGIN ", "RSA ", "PRIVATE KEY-----", "xoxb-"]
textos = ["".join(random.choice(PED) for _ in range(random.randint(1, 8))) for _ in range(3000)]
alta = len(_vault.SEGREDOS_ALTA)
todos = _vault.SEGREDOS_ALTA + _vault.SEGREDOS_RUIDOSOS
esp_s = [[[d for p, d in todos if re.search(p, t)], [d for p, d in todos[:alta] if re.search(p, t)]] for t in textos]

for d in ("a/ASecondBrain/devtrack", "a/ASecondBrain/.obsidian", "a/ASecondBrain/imports", "b/node_modules/XSecondBrain",
          "c/.oculto/YSecondBrain", "d/e/f/g/h/ZSecondBrain", "d/e/f/g/h/i/WSecondBrain", "fora/FSecondBrain", "Z/zSecondBrain", "semSecondBrain"):
    os.makedirs(os.path.join(tmp, d))
    if d.split("/")[-1].endswith("SecondBrain") and d != "semSecondBrain":
        open(os.path.join(tmp, d, "_secondbrain.md"), "w").write("---\n---\n")
for f in ("a/ASecondBrain/devtrack/b.md", "a/ASecondBrain/devtrack/A.md", "a/ASecondBrain/z.md", "a/ASecondBrain/README.md",
          "a/ASecondBrain/.obsidian/no.md", "a/ASecondBrain/imports/no.md", "a/x.txt"):
    open(os.path.join(tmp, f), "w").write("x")
open(os.path.join(tmp, "a/ASecondBrain/_secondbrain.md"), "w").write("---\n---\n")
os.symlink(os.path.join(tmp, "a"), os.path.join(tmp, "link"))
xmem.prune_extra = lambda: {"fora"}
esp_v, esp_md = xmem.find_vaults(tmp), _vault.md_files(tmp)

r = subprocess.run(["cargo", "run", "-q", "--example", "dump_vault"], cwd=os.path.join(RAIZ, "core"), capture_output=True, text=True,
                   input=json.dumps({"manifestos": manifestos, "textos": textos, "raiz": tmp, "extra": ["fora"]}))
shutil.rmtree(tmp)
if r.returncode:
    sys.exit(r.stderr[-3000:])
real, falhas = json.loads(r.stdout), 0
for nome, esp in (("manifestos", esp_m), ("segredos", esp_s), ("vaults", esp_v), ("md", esp_md)):
    dif = [(i, a, b) for i, (a, b) in enumerate(zip(esp, real[nome])) if a != b]
    n = len(dif) + abs(len(esp) - len(real[nome]))
    falhas += n
    print(f"{nome}: {len(esp)} casos, {n} diferenças", *dif[:3], sep="\n")
sys.exit(1 if falhas else 0)
