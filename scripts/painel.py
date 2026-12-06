#!/usr/bin/env python3
"""Painel de um projeto numa chamada só, com saída curta: o trabalho mecânico que /cemv-context, /cemv-resume, /cemv-standup e /cemv-audit
faziam com cinco ou seis comandos (ESTADO, último devtrack, git, quadro, prontos, prazos e specs). Só lê.

Uso (via xmem): xmem.py painel [projeto] [--json] [--cwd PASTA]
"""
import json
import os
import re
import subprocess
import sys

xm = sys.modules.get("xmem") or sys.modules.get("__main__")
if not hasattr(xm, "detect_project"):
    import xmem as xm  # noqa: E402
import board  # noqa: E402
import specs  # noqa: E402

MAX_LINHAS = 25


def _git(cwd, *args):
    try:
        r = subprocess.run(["git", "-C", cwd, *args], capture_output=True, text=True, timeout=3)
        return r.stdout.strip() if r.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def _estado(vault):
    p = xm.dentro_do_vault(vault, "ESTADO.md")
    if not p or not os.path.isfile(p):
        return {}
    with open(p, encoding="utf-8") as fh:
        texto = fh.read()
    fm, corpo = xm.parse_note(texto)
    m = re.search(r"## Próximo passo\s*\n+(.+)", corpo)
    agora = re.search(r"## Agora\s*\n+(.+)", corpo)
    return {"atualizado": xm.flat(fm.get("atualizado", ""))[:10], "rascunho": bool(xm.estado_rascunho(fm)),
            "linhas": len(texto.splitlines()), "agora": (agora.group(1).strip() if agora else "")[:200],
            "proximo_passo": (m.group(1).strip() if m else "")[:200]}


def painel(c, projeto, cwd=None):
    row = c.execute("select min(vault) v from notes where project=?", (projeto,)).fetchone()
    if not row or not row["v"]:
        raise SystemExit(f"painel: projeto desconhecido: {projeto}")
    vault = row["v"]
    proj_dir = cwd or os.path.dirname(vault)
    dt = c.execute("select title, data from notes where project=? and kind='devtrack' order by data desc, rel desc limit 1", (projeto,)).fetchone()
    cards = board.build(c, projeto, projeto, ocultos=True)
    vis = [k for k in cards if not k.get("oculto")]
    cols = {k: 0 for k in board.KEYS}
    for k in vis:
        cols[k["status"]] += 1
    flags = {f: sum(1 for k in vis if k.get("flag") == f and k["status"] not in ("feito", "descartado")) for f in ("atrasado", "hoje", "chegando")}
    sit = specs.situacao(vault)
    resumo = {s: sum(x["resumo"][s] for x in sit) for s in specs.SITUACOES}
    rec = [(f"{x['numero']:03d} " if x["numero"] is not None else "") + cr["ca"] for x in sit for cr in x["criterios"] if cr["situacao"] == "reconferir"]
    status = _git(proj_dir, "status", "--porcelain")
    return {
        "projeto": projeto, "vault": vault,
        "estado": _estado(vault),
        "devtrack": {"titulo": dt["title"], "data": (dt["data"] or "")[:10]} if dt else {},
        "git": {"branch": _git(proj_dir, "branch", "--show-current"), "alterados": len([x for x in status.splitlines() if x.strip()]),
                "commits": _git(proj_dir, "log", "--oneline", "-5").splitlines()},
        "quadro": {"colunas": cols, "ocultos": len(cards) - len(vis), "prazos": flags,
                   "fazendo": [k["titulo"][:80] for k in vis if k["status"] == "fazendo"][:3],
                   "bloqueado": [k["titulo"][:80] for k in vis if k["status"] == "bloqueado"][:3],
                   "prontos": [{"id": k["id"], "titulo": k["titulo"][:80]} for k in board.prontos(vis)[:3]]},
        "specs": dict(resumo, reconferir_lista=rec[:6]),
    }


def texto(d):
    e, g, q, s = d["estado"], d["git"], d["quadro"], d["specs"]
    out = [f"## Painel — {d['projeto']}"]
    if e:
        out.append(f"ESTADO.md: {e['atualizado'] or 's/ data'}" + (" (RASCUNHO de migração: confirme antes de confiar)" if e["rascunho"] else "")
                   + (f", {e['linhas']} linhas (limite 40)" if e["linhas"] > 40 else ""))
        if e["agora"]:
            out.append(f"Agora: {e['agora']}")
        if e["proximo_passo"]:
            out.append(f"Próximo passo: {e['proximo_passo']}")
    else:
        out.append("ESTADO.md: não existe (o /cemv-devtrack o cria)")
    if d["devtrack"]:
        out.append(f"Último devtrack: {d['devtrack']['data']} — {d['devtrack']['titulo']}")
    if g["branch"] or g["commits"]:
        out.append(f"Git: {g['branch'] or '?'}, {g['alterados']} arquivo(s) alterado(s); último commit: {(g['commits'] or ['—'])[0][:80]}")
    cols = ", ".join(f"{board.LABEL[k]} {v}" for k, v in q["colunas"].items() if v and k not in ("feito", "descartado"))
    out.append(f"Quadro: {cols or 'nada aberto'}" + (f" (+{q['ocultos']} ocultos)" if q["ocultos"] else ""))
    pz = [f"{v} {k}" for k, v in q["prazos"].items() if v]
    if pz:
        out.append("Prazos: " + ", ".join(pz))
    for rot, chave in (("Fazendo", "fazendo"), ("Bloqueado", "bloqueado")):
        if q[chave]:
            out.append(f"{rot}: " + "; ".join(q[chave]))
    if q["prontos"]:
        out.append("Pode começar: " + "; ".join(f"{p['titulo']} ({p['id']})" for p in q["prontos"]))
    sp = [f"{s[k]} {k}" for k in ("reconferir", "pendente", "em-progresso", "sem-prova", "provado") if s.get(k)]
    if sp:
        out.append("Specs: " + ", ".join(sp) + (f" — reconferir: {', '.join(s['reconferir_lista'])}" if s["reconferir_lista"] else ""))
    return "\n".join(out[:MAX_LINHAS])


def cmd(a, c):
    projeto = a.project or (c and xm.detect_project(c, getattr(a, "cwd", None)))
    if not projeto:
        raise SystemExit("painel: não sei qual é o projeto (rode na pasta dele ou passe o nome)")
    d = painel(c, projeto, getattr(a, "cwd", None))
    print(json.dumps(d, ensure_ascii=False, indent=1) if a.json else texto(d))


def add_parser(sp):
    s = sp.add_parser("painel", help="estado, último devtrack, git, quadro, prazos e specs de um projeto, em poucas linhas")
    s.add_argument("project", nargs="?"); s.add_argument("--json", action="store_true"); s.add_argument("--cwd")
