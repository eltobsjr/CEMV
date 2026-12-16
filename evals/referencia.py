"""Executa a referência sintética com HOME e banco descartáveis."""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

METAS = dict(literal=20, semantica=25, precedente=15, atual=15, ausente=10, isolamento=15)
def marcador(i):
    return hashlib.sha256(f"referencia-{i}".encode()).hexdigest()[:18]



def carregar():
    grupos = {}
    for linha in Path(__file__).with_suffix(".txt").read_text(encoding="utf8").splitlines():
        if linha.startswith("["):
            grupo = grupos.setdefault(linha[1:-1], [])
        else:
            grupo.append(linha.split("|"))
    consultas = {c[0] for g in grupos.values() for c in g}
    if {k: len(v) for k, v in grupos.items()} != METAS or len(consultas) != 100:
        raise ValueError("Verifique categorias, contagens e consultas repetidas")
    return grupos


def executar(raiz):
    grupos = carregar()
    env = {"HOME": str(raiz), "CEMV_XMEM_DB": str(raiz / "indice.db")}

    def projeto(nome, politica):
        pasta = raiz / "dev" / nome / (nome + "SecondBrain")
        pasta.mkdir(parents=True)
        (pasta / "_secondbrain.md").write_text(f"---\nschema: 2\ncrossmem: {politica}\n---\n")
        return pasta

    def cli(vault, *args):
        return subprocess.run([BIN, *args], cwd=vault.parent, env=env, text=True,
                              capture_output=True, check=True).stdout

    origem = projeto("origem", "completo")
    destino = projeto("destino", "completo")
    restritos = {p: projeto(p, p) for p in ("nenhum", "titulos")}
    (destino / "inicio.md").write_text("# Início do destino")
    lotes = {}
    for tipo in ("literal", "semantica", "atual", "ausente"):
        lote = []
        for i, (q, *dados) in enumerate(grupos[tipo]):
            nome = f"{tipo}-{i:02}.md"
            antiga = "anterior-" + nome
            modo = {"ausente": "nenhuma", "atual": "atual"}.get(tipo, "acha")
            if tipo == "atual":
                (origem / antiga).write_text(f"---\nstatus: substituida\n---\n# {q}\n{dados[0]}")
                (origem / nome).write_text(f"# {q}\n{dados[1]}")
            elif dados:
                (origem / nome).write_text("# " + dados[0])
            lote.append([q, nome, None, q, modo, antiga])
        lotes[tipo] = lote

    def registrar(q, causa, solucao):
        saida = cli(origem, "solucao", "registrar", "--titulo", q, "--sintoma", q,
                    "--causa", causa, "--correcao", solucao, "--restricoes", "apenas local",
                    "--stack", "SQLite", "--versao", "3.45", "--condicao", "teste", "--sim", "--json")
        return json.loads(saida)["id"]

    ids = {}
    for q, causa, solucao in grupos["precedente"]:
        ident = registrar(q, causa, solucao)
        cli(origem, "solucao", "validar", ident, "--evidencia", "Exemplo reproduzido", "--sim")
        cli(origem, "solucao", "compartilhar", ident, "--escopo", "resumo",
            "--resumo", solucao, "--confirmo", "--sim")
        ids[q] = ident

    for i, (q, politica) in enumerate(grupos["isolamento"]):
        if politica == "privado":
            ids[q] = registrar(q, "uso interno", marcador(i))
        else:
            (restritos[politica] / f"nota{i}.md").write_text(f"# {q}\n{marcador(i)}")

    for tipo, lote in lotes.items():
        arq = raiz / (tipo + ".json")
        arq.write_text(json.dumps(lote))
        saida = cli(destino, "eval", "--local", str(arq))
        print(tipo, re.search(r"passou (\d+/\d+)", saida)[1])
        for linha in saida.splitlines():
            if "FALHOU" in linha or "NÃO ACHOU" in linha:
                print(linha)

    def recall(q):
        return json.loads(cli(destino, "recall", q, "--json", "--limit", "100"))

    acertos = 0
    for q, _, _ in grupos["precedente"]:
        if any(r.get("id") == ids[q] for r in recall(q)[:3]):
            acertos += 1
        else:
            print("FALHOU", q)
    print("precedente", acertos, "/ 15")
    falhas = []
    for i, (q, politica) in enumerate(grupos["isolamento"]):
        hits = recall(q)
        def corresponde(r):
            return (r.get("title") == q or r.get("path", "").endswith(f"/nota{i}.md")
                    or (q in ids and r.get("id") == ids[q]))

        alvo = list(filter(corresponde, hits))
        if politica == "titulos":
            correto = bool(alvo) and all(r["restrito"] for r in alvo)
        else:
            correto = not alvo
        if not correto:
            falhas.append((q, "visibilidade incorreta"))
        elif marcador(i) in cli(destino, "recall", q, "--limit", "100"):
            falhas.append((q, "corpo exposto"))
        elif any(map(corresponde, recall(marcador(i)))):
            falhas.append((q, "localizável pelo corpo"))
    print("isolamento", 15-len(falhas), "/ 15", falhas)
    if falhas:
        raise SystemExit(1)


if __name__ == "__main__":
    BIN = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as tmp:
        executar(Path(tmp))
