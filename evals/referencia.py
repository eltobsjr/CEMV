"""Executa a referência sintética com HOME e banco descartáveis.

Uso: referencia.py BINARIO [--gravar-base] [--modelo PASTA] [--validacao] [--sims]. Com --modelo, mede a
busca por significado (binário com a feature `vetores`). --validacao usa os casos separados em validacao.txt. Compara com evals/linha-base.json e sai com código 1
em falha de isolamento. Latência depende da máquina: serve de acompanhamento, não de aprovação.
"""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import time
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


LINHA_BASE = Path(__file__).with_name("linha-base.json")


def percentil95(tempos):
    ordenados = sorted(tempos)
    return ordenados[max(0, -(-95 * len(ordenados) // 100) - 1)]


def relatorio(categorias, posicoes, tempos):
    medidas = dict(
        passou=sum(categorias.values()), categorias=categorias,
        hit3=round(sum(1 for p in posicoes if p and p <= 3) / len(posicoes), 4),
        hit5=round(sum(1 for p in posicoes if p and p <= 5) / len(posicoes), 4),
        mrr=round(sum(1 / p for p in posicoes if p) / len(posicoes), 4),
        abstencao=categorias["ausente"] / METAS["ausente"],
        latencia_p95_ms={k: round(percentil95(v), 1) for k, v in tempos.items()},
    )
    antes = json.loads(LINHA_BASE.read_text(encoding="utf8")) if LINHA_BASE.exists() else None
    print("\n== métricas" + (" (atual, e diferença para a base)" if antes else ""))
    for chave in ("passou", "hit3", "hit5", "mrr", "abstencao"):
        delta = f"  ({medidas[chave] - antes[chave]:+.4g})" if antes else ""
        print(f"{chave}: {medidas[chave]}{delta}")
    for nome, ms in medidas["latencia_p95_ms"].items():
        print(f"latência p95 {nome}: {ms} ms")
    if antes:
        for nome, valor in categorias.items():
            if valor < antes["categorias"][nome]:
                print(f"REGRESSÃO em {nome}: {antes['categorias'][nome]} -> {valor}")
    return medidas


def executar(raiz):
    grupos = carregar()
    env = {"HOME": str(raiz), "CEMV_XMEM_DB": str(raiz / "indice.db")}
    if MODELO:
        env["CEMV_MODELO"] = str(MODELO)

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

    categorias, posicoes, tempos = {}, [], {}
    for tipo, lote in lotes.items():
        arq = raiz / (tipo + ".json")
        arq.write_text(json.dumps(lote))
        r = json.loads(cli(destino, "eval", "--local", str(arq), "--json"))
        certos, total = r["por_tipo"][{"ausente": "nenhuma", "atual": "atual"}.get(tipo, "acha")]
        categorias[tipo] = certos
        posicoes += r["posicoes"]
        if "--sims" in sys.argv:
            print("SIMS", json.dumps([[tipo, s] for _, s in r["similaridades"]]))
        tempos["busca " + tipo] = [r["latencia_p95_ms"]]
        print(tipo, f"{certos}/{total}")

    def recall(q):
        return json.loads(cli(destino, "recall", q, "--json", "--limit", "100"))

    acertos, duracoes = 0, []
    for q, _, _ in grupos["precedente"]:
        inicio = time.perf_counter()
        achados = recall(q)
        duracoes.append((time.perf_counter() - inicio) * 1000)
        posicao = next((i for i, r in enumerate(achados, 1) if r.get("id") == ids[q]), None)
        posicoes.append(posicao)
        if posicao and posicao <= 3:
            acertos += 1
        else:
            print("FALHOU", q)
    categorias["precedente"] = acertos
    tempos["comando recall"] = duracoes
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
    categorias["isolamento"] = 15 - len(falhas)
    medidas = relatorio(categorias, posicoes, tempos)
    if "--gravar-base" in sys.argv:
        if falhas:
            print("base não gravada: há falha de isolamento")
        else:
            LINHA_BASE.write_text(json.dumps(medidas, ensure_ascii=False, indent=2) + "\n", encoding="utf8")
            print("base gravada em", LINHA_BASE.name)
    if falhas:
        raise SystemExit(1)


def validacao(raiz):
    """Paráfrases e perguntas sem resposta que não foram usadas para ajustar nada."""
    grupos = {}
    for linha in Path(__file__).with_name("validacao.txt").read_text(encoding="utf8").splitlines():
        if linha.startswith("["):
            grupo = grupos.setdefault(linha[1:-1], [])
        else:
            grupo.append(linha.split("|"))
    env = {"HOME": str(raiz), "CEMV_XMEM_DB": str(raiz / "indice.db")}
    if MODELO:
        env["CEMV_MODELO"] = str(MODELO)
    for nome in ("origem", "destino"):
        pasta = raiz / "dev" / nome / (nome + "SecondBrain")
        pasta.mkdir(parents=True)
        (pasta / "_secondbrain.md").write_text("---\nschema: 2\ncrossmem: completo\n---\n")
    origem = raiz / "dev/origem/origemSecondBrain"
    casos = []
    for i, (doc, consulta) in enumerate(grupos["pares"]):
        (origem / f"par-{i:02}.md").write_text("# " + doc)
        casos.append([consulta, f"par-{i:02}.md", None, consulta, "acha"])
    casos += [[q[0], "", None, q[0], "nenhuma"] for q in grupos["ausentes"]]
    arq = raiz / "validacao.json"
    arq.write_text(json.dumps(casos))
    r = json.loads(subprocess.run([BIN, "eval", "--local", str(arq), "--json"], cwd=origem.parent, env=env,
                                  text=True, capture_output=True, check=True).stdout)
    if "--sims" in sys.argv:
        print("SIMS", json.dumps(r["similaridades"]))
    print(json.dumps({k: r[k] for k in ("por_tipo", "hit3", "hit5", "mrr", "abstencao", "latencia_p95_ms", "modelo")}))


if __name__ == "__main__":
    BIN = Path(sys.argv[1]).resolve()
    MODELO = Path(sys.argv[sys.argv.index("--modelo") + 1]).resolve() if "--modelo" in sys.argv else None
    with tempfile.TemporaryDirectory() as tmp:
        (validacao if "--validacao" in sys.argv else executar)(Path(tmp))
