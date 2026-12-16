"""Linha de base sintética da CLI Linux. Sem acesso aos vaults da instalação."""
import argparse
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
import tempfile
import time


def medir(binario, home):
    projeto = home / "dev" / "loja"
    pasta = projeto / "lojaSecondBrain"
    pasta.mkdir(parents=True)
    (pasta / "_secondbrain.md").write_text("---\nschema: 2\n---\n")
    for n in range(500):
        (pasta / f"Entrega-{n}.md").write_text(
            f"# Entrega {n}\n\nIdentificador lote{n} para sincronização de eventos.\n")
    env = dict(HOME=str(home), PATH=os.environ["PATH"], CEMV_SEM_USO="1")
    medidas = home / "recursos"
    banco = home / ".local/share/cemv/xmem.db"

    def rodada(*args):
        inicio = time.perf_counter()
        r = subprocess.run(["/usr/bin/time", "-f", "%M %U %S", "-o", medidas, binario, *args],
                           env=env, cwd=projeto, capture_output=True, text=True, check=True, timeout=90)
        ms = (time.perf_counter() - inicio) * 1000
        if args[0] == "search" and "Entrega" not in r.stdout:
            raise RuntimeError("Consulta sem resultado")
        rss, usuario, sistema = medidas.read_text().split()
        return ms, int(rss), float(usuario) + float(sistema)

    def resumo(amostras):
        tempos = sorted(a[0] for a in amostras)
        return dict(n=len(tempos), mediana_ms=round(statistics.median(tempos), 2),
                    p95_ms=round(tempos[math.ceil(.95 * len(tempos)) - 1], 2),
                    pico_rss_kib=max(a[1] for a in amostras),
                    cpu_total_s=round(sum(a[2] for a in amostras), 2))

    inicial = rodada("index")
    if not banco.exists():
        raise RuntimeError("Índice ausente")
    return dict(notas=500, sqlite_bytes=banco.stat().st_size, inicial=resumo([inicial]),
                incremental=resumo([rodada("index") for _ in range(20)]),
                busca=resumo([rodada("search", f"lote{n}", "--project", "loja") for n in range(50)]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binario", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="cemv-metrica-") as tmp:
        print(json.dumps(medir(args.binario.resolve(), Path(tmp)), indent=2))
