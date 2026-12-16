"""Ensaio offline sobre fixtures sintéticas. Não instala nem ativa modelos."""
import hashlib
import importlib.util
import json
import resource
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
import onnxruntime as ort
from tokenizers import Tokenizer

spec = importlib.util.spec_from_file_location("referencia", Path(__file__).with_name("referencia.py"))
ref = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ref)


def preparar(pasta, validacao):
    (pasta / ".ensaio-cemv").touch()
    if validacao:
        ref.validacao(pasta)
        nomes = ["validacao"]
    else:
        ref.executar(pasta)
        nomes = ["literal", "semantica", "atual"]
    lotes = {}
    for nome in nomes:
        casos = json.loads((pasta / (nome + ".json")).read_text())
        casos = [c for c in casos if c[4] != "nenhuma"]
        env = dict(HOME=str(pasta), CEMV_XMEM_DB=str(pasta / "indice.db"),
                   CEMV_MODELO=str(ref.MODELO))
        proc = subprocess.run([ref.BIN.parent / "examples/candidatos"], cwd=pasta,
                              env=env, text=True, input=json.dumps(casos),
                              stdout=subprocess.PIPE, check=True)
        lotes[nome] = json.loads(proc.stdout)
    return lotes


def posicao(alvo, docs):
    return next((i for i, d in enumerate(docs, 1) if d[0] == alvo), 0)


def medidas(ps):
    return dict(n=len(ps), hit3=sum(0 < p <= 3 for p in ps), hit5=sum(bool(p) for p in ps),
                mrr5=round(sum(1/p for p in ps if p) / len(ps), 4))


def medir(lotes, modelo):
    for nome, esperado in [("model.onnx", "6c2513767fb63d008a4377bef7a7a3555433d9436342bb53e35a3a72ffc52d4b"),
                           ("tokenizer.json", "62c24cdc13d4c9952d63718d6c9fa4c287974249e16b7ade6d5a85e7bbb75626")]:
        with (modelo / nome).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != esperado:
                raise ValueError(nome)
    inicio = time.perf_counter()
    cfg = ort.SessionOptions()
    cfg.intra_op_num_threads = 2
    sessao = ort.InferenceSession(str(modelo / "model.onnx"), cfg, providers=["CPUExecutionProvider"])
    tok = Tokenizer.from_file(str(modelo / "tokenizer.json"))
    tok.enable_truncation(max_length=512)
    tok.enable_padding(pad_id=1, pad_token="<pad>")
    print("carga_ms", round(1000*(time.perf_counter()-inicio), 2))
    tempos = []
    for nome, lote in lotes.items():
        antes, depois = [], []
        for q, alvo, docs in lote:
            antes.append(posicao(alvo, docs))
            if len(docs) > 1:
                inicio = time.perf_counter()
                pares = tok.encode_batch([(q, (titulo + " " + corpo).strip())
                                          for _, titulo, corpo in docs])
                entrada = {"input_ids": np.array([t.ids for t in pares], dtype=np.int64),
                           "attention_mask": np.array([t.attention_mask for t in pares], dtype=np.int64)}
                scores = sessao.run(None, entrada)[0].reshape(-1)
                docs = [docs[i] for i in np.argsort(-scores, kind="stable")]
                tempos.append(1000*(time.perf_counter()-inicio))
            depois.append(posicao(alvo, docs))
        print(nome, medidas(antes), medidas(depois))
    print("pares em lote por consulta", len(tempos), "mediana_ms", round(statistics.median(tempos), 2),
          "p95_ms", round(ref.percentil95(tempos), 2),
          "pico_processo_KiB", resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)


if __name__ == "__main__":
    _, binario, primeiro, segundo = sys.argv
    ref.BIN = Path(binario).resolve(strict=True)
    ref.MODELO = Path(primeiro).resolve(strict=True)
    lotes = {}
    for separado in [False, True]:
        with tempfile.TemporaryDirectory() as tmp:
            lotes.update(preparar(Path(tmp), separado))
    medir(lotes, Path(segundo))
