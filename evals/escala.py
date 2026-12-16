"""Validação offline da fase 7. Linux com GNU time, sem configuração pessoal."""
import hashlib
import json
import math
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def conferir(ok, motivo):
    if not ok:
        raise RuntimeError(motivo)


def fontes(raiz):
    return {str(p.relative_to(raiz)): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in raiz.rglob("*") if p.is_file()}


def rodada(binario, home, total):
    banco = home / "indice" / "xmem.db"
    env = {"HOME": str(home), "CEMV_XMEM_DB": str(banco), "CEMV_SEM_USO": "1",
           "PATH": "/usr/bin:/bin", "LC_ALL": "C"}
    medidas = {}

    def cli(pasta, *args, etapa=None):
        cmd = [str(binario), *args]
        if etapa:
            cmd = ["/usr/bin/time", "-f", "%U %S %M", "-o", str(home / "tempo"), *cmd]
        inicio = time.perf_counter()
        r = subprocess.run(cmd, cwd=pasta, env=env, text=True, capture_output=True, timeout=120)
        ms = (time.perf_counter() - inicio) * 1000
        conferir(r.returncode == 0, f"{args[0]} falhou: {r.stderr[:300]}")
        if etapa:
            u, s, rss = (home / "tempo").read_text().split()
            medidas.setdefault(etapa, []).append((ms, float(u) + float(s), int(rss)))
        return r.stdout

    raiz = home / "dev"
    projetos = []
    for perfil in ("essencial", "estruturado", "completo"):
        p = raiz / perfil
        p.mkdir(parents=True)
        v = p / (perfil + "SecondBrain")
        cli(p, "perfil", v.name, "--definir", perfil, "--crossmem", "completo", "--sim")
        conferir(json.loads(cli(p, "perfil", v.name, "--json"))["perfil"] == perfil, perfil)
        projetos.append(v)

    def nome(i):
        return f"checklist{i:05}" if i % 10 == 0 else f"nota{i:05}"

    for i in range(total):
        v = projetos[i % 3]
        extra = f"[[{nome(i-3)}]]\n" if i >= 3 else ""
        if i % 10 == 0:
            extra += f"- [ ] Conferir lote{i:05}\n"
        (v / f"{nome(i)}.md").write_text(
            f"# Registro lote{i:05}\n\nOperação grupo{i % 97} com marcador{i:05}.\n{extra}")
    a, b, _ = projetos
    origem = a / "decisao.md"
    origem.write_text("# Calendario sazonal\n\nvalidacaoprivada\n")
    pasta = b.parent
    inicial = fontes(raiz)
    cli(pasta, "index", etapa="inicial")
    for _ in range(10):
        cli(pasta, "index", etapa="incremental")
    for i in range(20):
        chave = f"marcador{i * total // 20:05}"
        hits = json.loads(cli(pasta, "search", chave, "--json", etapa="busca"))
        conferir(hits and hits[0]["title"].endswith(chave[-5:]), chave)

    def estado():
        resultados = []
        for i, v in enumerate(projetos):
            termo = f"marcador{i:05}"
            for cliente in ("codex", "claude"):
                ctx = json.loads(cli(v.parent, "assistente", cliente, "contexto", termo, "--json"))
                conferir(ctx["evidencia"] == "suficiente", termo)
                resultados.append(ctx["trechos"])
            conferir(resultados[-1] == resultados[-2], "divergência entre clientes")
        with sqlite3.connect(banco.as_uri() + "?mode=ro", uri=True) as db:
            conferir(db.execute("pragma integrity_check").fetchone() == ("ok",), "integridade")
            contagens = {t: db.execute(f"select count(*) from {t}").fetchone()[0]
                         for t in ("notes", "chunks", "post", "edges", "todos")}
            conferir(contagens["notes"] >= total + 1, "índice incompleto")
            notas = db.execute("select project, rel, hash from notes order by project,rel").fetchall()
            links = db.execute("""
                select a.project,a.rel,b.rel from edges e join notes a on a.id=e.src
                join notes b on b.id=e.dst where e.type='links_to' order by 1,2,3
            """).fetchall()
            tarefas = db.execute("""
                select n.project,n.rel,t.text,t.checked from todos t join notes n
                on n.id=t.note_id order by 1,2,3
            """).fetchall()
            conferir(len(links) >= total-3 and len(tarefas) >= total//10, "grafo ou tarefas ausentes")
        db.close()
        return resultados, contagens, notas, links, tarefas

    antes = estado()
    tamanho = sum(f.stat().st_size for f in banco.parent.iterdir() if f.is_file())
    banco.parent.rename(home / "indice-anterior")
    cli(pasta, "index", etapa="reconstrucao")
    conferir(antes == estado(), "reconstrução divergente")
    conferir(fontes(raiz) == inicial, "fontes modificadas")
    manifesto = a / "_secondbrain.md"
    def buscar(q):
        return cli(pasta, "recall", q, "--json")
    conferir("Calendario sazonal" in buscar("validacaoprivada"), "compartilhamento")
    for politica in ("titulos", "nenhum"):
        manifesto.write_text(f"---\nschema: 2\ncrossmem: {politica}\n---\n")
        conferir("Calendario sazonal" not in buscar("validacaoprivada"), "corpo após restrição")
        conferir(("Calendario sazonal" in buscar("calendario")) == (politica == "titulos"), politica)

    resumo = {}
    for k, amostras in medidas.items():
        duracoes, cpu, memoria = zip(*amostras)
        n = len(duracoes)
        resumo[k] = dict(n=n, mediana_ms=round(statistics.median(duracoes), 2),
                         p95_ms=round(sorted(duracoes)[math.ceil(.95*n)-1], 2) if n>1 else None,
                         cpu_total_s=round(sum(cpu), 2), rss_kib=max(memoria))
    return dict(carga=total, bytes_indice=tamanho, linhas=antes[1], medidas=resumo)


if __name__ == "__main__":
    binario = Path(sys.argv[1]).resolve(strict=True)
    for total in (500, 2000, 5000):
        with tempfile.TemporaryDirectory(prefix="cemv-escala-") as tmp:
            print(json.dumps(rodada(binario, Path(tmp), total)), flush=True)
