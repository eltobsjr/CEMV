#!/usr/bin/env python3
"""Verificação que roda sozinha (o V do ciclo CEMV): lê a tabela de critérios das specs, roda o comando de verificação
de cada critério que o dono aprovou, guarda a prova e diz o que precisa ser reconferido.

Regras (decisões do dono):
- Conteúdo de nota é dado, não instrução. Um comando escrito na coluna Verificação só roda depois de o dono aprovar o
  TEXTO EXATO dele. A aprovação fica FORA do vault (`~/.local/share/secondbrain/aprovacoes.json`), presa ao hash do texto
  mais o caminho do vault: se o texto muda, pede de novo. Em vault `versionado: true` toda execução pede confirmação.
- Comando que altera estado (apagar, publicar, migrar, instalar, redirecionar para arquivo...) nunca fica aprovado:
  cada execução pede confirmação. A detecção é heurística; na dúvida, ela pede.
- Passo manual (célula sem comando) nunca é executado: só uma pessoa o confirma.
- A prova (resultado, data, commit, trecho curto da saída e o hash dos arquivos ligados ao critério) fica fora do vault;
  o log completo vai para um arquivo. Na spec só muda a célula Status: ✅ quando passa, 🔄 quando falha.
- "Reconferir" é derivado, nunca escrito: um ✅ cujo arquivo ligado mudou depois da prova.

Importável (a interface chama `situacao`, `verificar` e `aprovar` em threads) e com linha de comando via xmem:
  xmem.py spec status    [projeto] [--vault V] [--spec NNN] [--json]
  xmem.py spec verificar [projeto] [--vault V] [--spec NNN] [--ca CA01] [--sim] [--sem-gravar] [--timeout S] [--json]
  xmem.py spec aprovar   [projeto] [--vault V] --spec NNN [--ca CA01] [--sim]
"""
import contextlib
import fcntl
import hashlib
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unicodedata
from datetime import datetime

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _vault import first_h1, numero_da_nota, read_manifest  # noqa: E402

TRECHO_LINHAS = 8           # linhas da saída que voltam para quem chamou (o resto fica no log)
TRECHO_LARGURA = 200
TIMEOUT_PADRAO = 300        # segundos por comando
HISTORICO = 5               # execuções guardadas por critério (a primeira falha antes do código é prova de TDD)
BACKUP_MANTER = 20

# Textos para o usuário reunidos aqui (português primeiro; prontos para traduzir).
MSG = {
    "aguarda": "aguarda aprovação do texto exato",
    "altera": "altera estado: confirme a cada execução",
    "versionado": "vault versionado: confirme a cada execução",
    "novo": "comando novo ou alterado: aprove o texto exato",
    "manual": "passo manual: só uma pessoa confirma",
    "vazia": "sem verificação: escreva um comando ou um passo manual",
    "descartado": "descartado",
    "nao_aprova_altera": "comando que altera estado não fica aprovado; confirme a cada execução (--sim)",
    "nao_aprova_versionado": "vault versionado: a aprovação não fica guardada; confirme a cada execução (--sim)",
    "gate_gravar": "status não gravado: vault sensível ou versionado exige confirmação (--sim)",
    "nota_mudou": "a linha do critério mudou durante a execução; status não gravado",
    "sem_vault": "não achei o vault (passe --vault, o nome do projeto, ou rode na pasta do projeto)",
    "sem_spec": "spec não encontrada: {spec}",
}
STATUS_TEXTO = {"concluido": "✅ Concluído", "progresso": "🔄 Em progresso", "pendente": "🔲 Pendente", "descartado": "❌ Descartado"}


# ------------------------------------------------------------------ caminhos (fora do vault)
def dados():
    return os.environ.get("SECONDBRAIN_DADOS") or os.path.join(os.path.expanduser("~"), ".local", "share", "secondbrain")


def caminho_aprovacoes():
    return os.path.join(dados(), "aprovacoes.json")


def _slug(vault):
    a = os.path.realpath(vault)
    return re.sub(r"[^A-Za-z0-9_.-]", "_", os.path.basename(a))[:40] + "-" + hashlib.sha1(a.encode()).hexdigest()[:10]


def caminho_provas(vault):
    return os.path.join(dados(), "provas", _slug(vault) + ".json")


def _mkdir(p):
    os.makedirs(p, mode=0o700, exist_ok=True)
    return p


@contextlib.contextmanager
def _trava(nome):
    with open(os.path.join(_mkdir(dados()), f".trava-{nome}"), "a") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(fh, fcntl.LOCK_UN)


def _ler_json(p, padrao):
    try:
        with open(p, encoding="utf-8") as fh:
            return json.load(fh)
    except (OSError, ValueError):
        return padrao


def _gravar_json(p, d):
    _mkdir(os.path.dirname(p))
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(p), prefix=".tmp-")
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        json.dump(d, fh, ensure_ascii=False, indent=1)
    os.chmod(tmp, 0o600)
    os.replace(tmp, p)


# ------------------------------------------------------------------ leitura da spec
def _sem_acento(s):
    return "".join(c for c in unicodedata.normalize("NFD", s) if unicodedata.category(c) != "Mn").lower()


def _celulas(linha):
    """[(início, fim)] do conteúdo de cada célula de uma linha de tabela. `|` dentro de `código` ou escapado (`\\|`) não divide."""
    s = linha.rstrip("\r\n")
    ini = s.find("|")
    if ini < 0:
        return []
    spans, comeco, em_codigo, i = [], ini + 1, False, ini + 1
    while i < len(s):
        ch = s[i]
        if ch == "\\" and i + 1 < len(s) and s[i + 1] == "|":
            i += 2
            continue
        if ch == "`":
            em_codigo = not em_codigo
        elif ch == "|" and not em_codigo:
            spans.append((comeco, i))
            comeco = i + 1
        i += 1
    if s[comeco:].strip():                  # linha sem `|` final
        spans.append((comeco, len(s)))
    return spans


def _status(texto):
    t = _sem_acento(texto)
    if "✅" in texto or "conclu" in t or t.strip() in ("ok", "feito"):
        return "concluido"
    if "🔄" in texto or "progresso" in t or "andamento" in t:
        return "progresso"
    if "❌" in texto or "descart" in t or "cancel" in t:
        return "descartado"
    return "pendente"


def _verificacao(celula):
    """(comando, tipo): só é comando a célula que é INTEIRA um trecho de código; o resto é passo manual."""
    v = celula.strip()
    m = re.fullmatch(r"`([^`]+)`", v)
    if m:
        cmd = m.group(1).replace("\\|", "|").strip()
        if not cmd or (cmd.startswith("{") and cmd.endswith("}")):
            return "", "vazia"                       # o modelo da skill (`{comando ou teste}`) ainda não preenchido
        return cmd, "comando"
    if not v or v in ("-", "—") or (v.startswith("{") and v.endswith("}")):
        return "", "vazia"
    return "", "manual"


def parse_criterios(texto):
    """Critérios da(s) tabela(s) cujo cabeçalho tem Critério, Verificação e Status."""
    linhas = texto.splitlines()
    out, i = [], 0
    while i < len(linhas):
        ln = linhas[i]
        if ln.lstrip().startswith("|"):
            cab = [_sem_acento(ln[a:b]).strip() for a, b in _celulas(ln)]
            col = {n: next((k for k, c in enumerate(cab) if c.startswith(p)), None)
                   for n, p in (("crit", "criterio"), ("ver", "verificacao"), ("st", "status"))}
            if None not in col.values() and i + 1 < len(linhas) and re.match(r"^\s*\|[\s:|-]+\|?\s*$", linhas[i + 1]):
                j = i + 2
                while j < len(linhas) and linhas[j].lstrip().startswith("|"):
                    sp = _celulas(linhas[j])
                    cel = [linhas[j][a:b] for a, b in sp]
                    if len(cel) > max(col.values()):
                        ca = cel[0].strip().strip("*") if col["crit"] != 0 else ""
                        cmd, tipo = _verificacao(cel[col["ver"]])
                        out.append({"ca": ca or f"L{j + 1}", "criterio": cel[col["crit"]].strip(), "verificacao": cel[col["ver"]].strip(),
                                    "comando": cmd, "tipo": tipo, "status": _status(cel[col["st"]]), "linha": j + 1,
                                    "_status_span": sp[col["st"]]})
                    j += 1
                i = j
                continue
        i += 1
    return out


def parse_arquivos(texto):
    """`## Arquivos por critério` com linhas `- CA01: src/a.py, tests/test_a.py` -> {CA01: [...]}."""
    out, dentro = {}, False
    for ln in texto.splitlines():
        if ln.startswith("## "):
            dentro = _sem_acento(ln[3:]).strip().startswith("arquivos")
            continue
        m = re.match(r"^\s*[-*]\s*`?([A-Za-z]+\d+)`?\s*:\s*(.+)$", ln) if dentro else None
        if m:
            out[m.group(1)] = [x.strip().strip("`") for x in m.group(2).split(",") if x.strip().strip("`")]
    return out


def _ler(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def ler_spec(path):
    texto = _ler(path)
    corpo = re.sub(r"^---\r?\n.*?\r?\n---\r?\n?", "", texto, count=1, flags=re.S)
    return {"path": path, "titulo": first_h1(corpo) or os.path.basename(path)[:-3], "numero": numero_da_nota(path),
            "criterios": parse_criterios(texto), "arquivos": parse_arquivos(texto)}


def pasta_features(vault):
    try:
        papeis = read_manifest(vault)[0]
    except (OSError, SystemExit):
        papeis = {}
    if papeis.get("features"):
        return os.path.join(vault, papeis["features"])
    for d in ("features", "HUs"):
        if os.path.isdir(os.path.join(vault, d)):
            return os.path.join(vault, d)
    return os.path.join(vault, "features")


def listar_specs(vault):
    pasta = pasta_features(vault)
    out = []
    for raiz, dirs, arqs in os.walk(pasta):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        for f in sorted(arqs):
            if f.endswith(".md"):
                p = os.path.join(raiz, f)
                try:
                    if parse_criterios(_ler(p)):
                        out.append(p)
                except OSError:
                    continue
    return sorted(out)


def achar_spec(vault, spec):
    if not spec:
        return None
    if os.path.isfile(spec):
        return os.path.abspath(spec)
    todas = listar_specs(vault)
    if spec.isdigit():
        return next((p for p in todas if numero_da_nota(p) == int(spec)), None)
    alvo = _sem_acento(spec)
    return next((p for p in todas if alvo in _sem_acento(os.path.basename(p))), None)


def pasta_projeto(vault):
    return os.path.dirname(os.path.abspath(vault))


def arquivos_ligados(proj, spec, ca):
    """Arquivos de que o critério depende: a seção `## Arquivos por critério` mais os caminhos que aparecem no comando."""
    out = list(spec["arquivos"].get(ca, []))
    crit = next((c for c in spec["criterios"] if c["ca"] == ca), None)
    if crit and crit["comando"]:
        try:
            partes = shlex.split(crit["comando"])
        except ValueError:
            partes = crit["comando"].split()
        for p in partes:
            p = p.split("::")[0]
            if p.startswith("-") or not p:
                continue
            alvo = os.path.normpath(os.path.join(proj, p))
            if os.path.isfile(alvo) and (alvo + os.sep).startswith(os.path.abspath(proj) + os.sep):
                out.append(os.path.relpath(alvo, proj))
    return sorted(dict.fromkeys(os.path.normpath(x) for x in out))


def _hash_arquivo(p):
    try:
        with open(p, "rb") as fh:
            return hashlib.sha256(fh.read()).hexdigest()
    except OSError:
        return ""


# ------------------------------------------------------------------ aprovação
def _manifesto(vault):
    xm = sys.modules.get("xmem")
    if xm is None or not hasattr(xm, "manifest_scalars"):
        import xmem as xm  # noqa: F811
    try:
        return xm.manifest_scalars(vault)
    except OSError:
        return {"sens": "alta", "versionado": "true"}          # sem manifesto legível: falha fechada


def versionado(vault):
    return _manifesto(vault).get("versionado") == "true"


def chave(vault, comando):
    return hashlib.sha256((os.path.realpath(vault) + "\0" + comando).encode()).hexdigest()


_SEM_EFEITO = re.compile(r"\d*>&\d+|&>\s*/dev/null|\d*>>?\s*/dev/null")
_SEMPRE = {"rm", "rmdir", "mv", "dd", "mkfs", "chmod", "chown", "sudo", "doas", "shred", "truncate", "tee", "kill", "pkill",
           "killall", "reboot", "shutdown", "ln", "install", "mount", "umount"}
_SUB = {
    "git": {"push", "commit", "reset", "checkout", "switch", "clean", "rebase", "merge", "tag", "am", "apply", "stash", "rm", "mv",
            "restore", "pull", "fetch", "cherry-pick", "revert", "branch", "init", "clone", "add"},
    "npm": {"publish", "install", "i", "ci", "add", "remove", "uninstall", "update", "upgrade", "link", "unpublish", "version"},
    "pip": {"install", "uninstall"}, "pip3": {"install", "uninstall"}, "uv": {"pip", "add", "remove", "sync", "publish"},
    "poetry": {"add", "remove", "install", "publish", "update"}, "cargo": {"install", "publish", "add", "remove"},
    "gem": {"install", "push", "uninstall"}, "go": {"install", "get"}, "brew": {"install", "uninstall", "upgrade"},
    "kubectl": {"apply", "delete", "create", "rollout", "scale", "patch", "replace", "edit", "drain"},
    "helm": {"install", "upgrade", "uninstall", "rollback"}, "terraform": {"apply", "destroy", "import", "taint"},
    "docker": {"rm", "rmi", "push", "kill", "stop", "run", "compose", "system", "volume", "network"},
    "flutter": {"pub", "clean", "create", "upgrade"}, "dart": {"pub"},
}
for _g in ("yarn", "pnpm", "bun"):
    _SUB[_g] = set(_SUB["npm"])
_NUVEM = {"supabase", "firebase", "vercel", "netlify", "fly", "flyctl", "heroku", "gcloud", "aws", "az", "wrangler", "railway"}


_PERIGO = re.compile(r"(^|[:/_.-])(deploy|migrat|publish|release|seed|drop|truncate|destroy|delete|purge|wipe)")


def altera_estado(comando):
    """Heurística: o comando parece mudar algo fora da própria execução (arquivo, repositório, pacote, nuvem)?
    Falso negativo é possível; por isso só roda o que o dono aprovou, e a aprovação mostra o texto exato."""
    cmd = _SEM_EFEITO.sub(" ", comando)
    if re.search(r"(?<![<>=!])>", cmd):                     # redireciona para arquivo
        return True
    for seg in re.split(r"\|\||&&|[;|&()]|`|\$\(", cmd):
        w = seg.split()
        while w and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", w[0]):
            w = w[1:]
        if not w:
            continue
        w0, w1 = os.path.basename(w[0]), (w[1] if len(w) > 1 else "")
        if w0 in ("python", "python3") and w1 == "-m" and len(w) > 2:
            w0, w1 = w[2], (w[3] if len(w) > 3 else "")
        if w0 in _SEMPRE or w0 in _NUVEM or w1 in _SUB.get(w0, ()):
            return True
        if w0 == "sed" and any(x == "-i" or x.startswith("-i") for x in w[1:]):
            return True
        if w0 == "find" and ("-delete" in w or "-exec" in w or "-execdir" in w):
            return True
        if w0 == "xargs" and any(os.path.basename(x) in _SEMPRE for x in w[1:]):
            return True
        if w0 in ("curl", "wget", "http") and any(x in w for x in ("-X", "--request", "-d", "--data", "--data-raw", "--data-binary",
                                                                    "-T", "--upload-file", "-F", "--form", "-o", "-O", "--output")):
            return True
        nomes = [w0] + [x for x in w[1:2] if "/" not in x and "." not in x]
        if w0 in ("npm", "yarn", "pnpm", "bun", "make", "just", "task") and len(w) > 1:
            nomes += w[1:3]
        if any(_PERIGO.search(x.lower()) for x in nomes):
            return True
    return False


def aprovado(vault, comando):
    d = _ler_json(caminho_aprovacoes(), {})
    return chave(vault, comando) in (d.get("aprovacoes") or {})


def precisa_aprovacao(vault, comando):
    """'' se pode rodar sozinho; senão o motivo (texto curto para o usuário)."""
    if altera_estado(comando):
        return MSG["altera"]
    if versionado(vault):
        return MSG["versionado"]
    if not aprovado(vault, comando):
        return MSG["novo"]
    return ""


def aprovar(vault, comando):
    """Guarda a aprovação do texto exato (fora do vault). ValueError se o comando altera estado ou o vault é versionado."""
    if altera_estado(comando):
        raise ValueError(MSG["nao_aprova_altera"])
    if versionado(vault):
        raise ValueError(MSG["nao_aprova_versionado"])
    with _trava("aprovacoes"):
        d = _ler_json(caminho_aprovacoes(), {})
        d.setdefault("aprovacoes", {})[chave(vault, comando)] = {
            "vault": os.path.realpath(vault), "comando": comando, "aprovado_em": datetime.now().isoformat(timespec="seconds")}
        _gravar_json(caminho_aprovacoes(), d)
    return chave(vault, comando)


def revogar(vault, comando):
    with _trava("aprovacoes"):
        d = _ler_json(caminho_aprovacoes(), {})
        tirou = (d.get("aprovacoes") or {}).pop(chave(vault, comando), None)
        _gravar_json(caminho_aprovacoes(), d)
    return bool(tirou)


# ------------------------------------------------------------------ execução
def _git(proj, *args):
    try:
        r = subprocess.run(["git", "-C", proj, *args], capture_output=True, text=True, timeout=5)
        return r.stdout.strip() if r.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def _trecho(linhas):
    sel = [ln for ln in linhas if ln.strip()][-TRECHO_LINHAS:]
    return "\n".join(ln[:TRECHO_LARGURA] for ln in sel)


def rodar(comando, proj, log_path, timeout=TIMEOUT_PADRAO, ao_vivo=None):
    """Roda um comando já aprovado na pasta do projeto. -> (resultado, código, linhas). A saída completa vai para log_path."""
    _mkdir(os.path.dirname(log_path))
    linhas = []
    with open(log_path, "w", encoding="utf-8") as log:
        os.chmod(log_path, 0o600)
        log.write(f"$ {comando}\n# pasta: {proj}\n# início: {datetime.now().isoformat(timespec='seconds')}\n\n")
        try:
            p = subprocess.Popen(comando, shell=True, cwd=proj, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                 text=True, errors="replace", bufsize=1, start_new_session=True)
        except OSError as e:
            log.write(f"erro ao iniciar: {e}\n")
            return "erro", None, [str(e)]

        def ler():
            for ln in p.stdout:
                ln = ln.rstrip("\n")
                linhas.append(ln)
                log.write(ln + "\n")
                if ao_vivo:
                    try:
                        ao_vivo(ln)
                    except Exception:  # noqa: BLE001  quem observa nunca derruba a execução
                        pass
        t = threading.Thread(target=ler, daemon=True)
        t.start()
        try:
            codigo = p.wait(timeout=timeout)
            resultado = "passou" if codigo == 0 else "falhou"
        except subprocess.TimeoutExpired:
            with contextlib.suppress(OSError):
                os.killpg(p.pid, signal.SIGKILL)
            codigo = p.wait()
            resultado = "tempo-esgotado"
            linhas.append(f"(tempo esgotado: {timeout} s)")
        t.join(2)
        with contextlib.suppress(OSError):
            p.stdout.close()
        log.write(f"\n# fim: {datetime.now().isoformat(timespec='seconds')} código {codigo} -> {resultado}\n")
    return resultado, codigo, linhas


def _escrever_status(vault, path, mudancas, confirmar):
    """mudancas: {ca: (comando_usado, novo_status)}. Só troca a célula Status, com backup fora do vault. -> (gravados, avisos)."""
    if not mudancas:
        return [], []
    ms = _manifesto(vault)
    if (ms.get("sens") == "alta" or ms.get("versionado") == "true") and not confirmar:
        return [], [MSG["gate_gravar"]]
    gravados, avisos = [], []
    with _trava("specs"):
        texto = _ler(path)
        linhas = texto.splitlines(keepends=True)
        for crit in parse_criterios(texto):
            if crit["ca"] not in mudancas:
                continue
            usado, novo = mudancas[crit["ca"]]
            if crit["comando"] != usado:
                avisos.append(f"{crit['ca']}: {MSG['nota_mudou']}")
                continue
            if crit["status"] == novo:
                continue
            i = crit["linha"] - 1
            a, b = crit["_status_span"]
            ln = linhas[i]
            linhas[i] = ln[:a] + " " + STATUS_TEXTO[novo] + " " + ln[b:]
            gravados.append(crit["ca"])
        if gravados:
            bdir = _mkdir(os.path.join(dados(), "backups", "specs", _slug(vault)))
            dest = os.path.join(bdir, f"{os.path.basename(path)[:60]}-{datetime.now():%Y%m%d-%H%M%S-%f}")
            shutil.copy2(path, dest)
            os.chmod(dest, 0o600)
            for f in sorted(os.listdir(bdir))[:-BACKUP_MANTER]:
                with contextlib.suppress(OSError):
                    os.remove(os.path.join(bdir, f))
            fd, tmp = tempfile.mkstemp(dir=os.path.dirname(path), prefix=".sbtmp-")
            with os.fdopen(fd, "w", encoding="utf-8") as fh:
                fh.write("".join(linhas))
            shutil.copymode(path, tmp)
            os.replace(tmp, path)
    return gravados, avisos


def verificar(vault, spec_path, ca=None, confirmar=False, gravar=True, timeout=TIMEOUT_PADRAO, ao_vivo=None):
    """Roda as verificações da spec. `confirmar=True` é o "sim" do dono para ESTA execução (comandos não aprovados, que
    alteram estado ou de vault versionado rodam uma vez, sem guardar aprovação). `ao_vivo(ca, linha)` recebe a saída.
    -> [{ca, comando, resultado, ...}]; resultado: passou | falhou | tempo-esgotado | erro | aguarda-aprovacao | manual | vazia | descartado."""
    spec = ler_spec(spec_path)
    proj = pasta_projeto(vault)
    rel = os.path.relpath(spec_path, vault)
    commit = _git(proj, "rev-parse", "--short", "HEAD")
    sujo = bool(_git(proj, "status", "--porcelain")) if commit else False
    out, mudancas = [], {}
    for crit in spec["criterios"]:
        if ca and crit["ca"] != ca:
            continue
        base = {"ca": crit["ca"], "criterio": crit["criterio"], "comando": crit["comando"], "status_antes": crit["status"]}
        if crit["status"] == "descartado":
            out.append(dict(base, resultado="descartado", motivo=MSG["descartado"]))
            continue
        if crit["tipo"] != "comando":
            out.append(dict(base, resultado=crit["tipo"], motivo=MSG[crit["tipo"]]))
            continue
        motivo = precisa_aprovacao(vault, crit["comando"])
        if motivo and not confirmar:
            out.append(dict(base, resultado="aguarda-aprovacao", motivo=motivo))
            continue
        ligados = arquivos_ligados(proj, spec, crit["ca"])
        anterior = ((provas(vault).get(rel) or {}).get(crit["ca"]) or {}).get("ultima") or {}
        ts = datetime.now()
        nome = f"{spec['numero']:03d}-" if spec["numero"] is not None else _slug(spec_path)[:20] + "-"
        nome += f"{crit['ca']}-{ts:%Y%m%d-%H%M%S-%f}.log"
        log_path = os.path.join(dados(), "provas", "logs", _slug(vault), re.sub(r"[^A-Za-z0-9_.-]", "_", nome))
        t0 = time.monotonic()
        resultado, codigo, linhas = rodar(crit["comando"], proj, log_path, timeout,
                                          (lambda ln, c=crit["ca"]: ao_vivo(c, ln)) if ao_vivo else None)
        rec = dict(base, resultado=resultado, codigo=codigo, data=ts.isoformat(timespec="seconds"), commit=commit, sujo=sujo,
                   trecho=_trecho(linhas), log=log_path, duracao=round(time.monotonic() - t0, 2),
                   arquivos={f: _hash_arquivo(os.path.join(proj, f)) for f in ligados})
        if resultado != "passou" and (crit["status"] == "concluido" or anterior.get("resultado") == "passou"):
            rec["aprendizado_proposto"] = (f"{crit['ca']} da spec {spec['numero'] if spec['numero'] is not None else rel} passava"
                                           + (f" (em {anterior['data'][:10]}, {anterior.get('commit') or 'sem commit'})" if anterior.get("data") else "")
                                           + " e quebrou. Se a causa ensinar algo, proponha um /learn ao usuário; não grave sem o sim.")
        out.append(rec)
        _guardar_prova(vault, rel, rec)
        if resultado == "passou":
            mudancas[crit["ca"]] = (crit["comando"], "concluido")
        elif crit["status"] != "progresso":
            mudancas[crit["ca"]] = (crit["comando"], "progresso")
    if gravar:
        gravados, avisos = _escrever_status(vault, spec_path, mudancas, confirmar)
        for r in out:
            if r["ca"] in mudancas:
                r["status_gravado"] = r["ca"] in gravados
                r["status_depois"] = mudancas[r["ca"]][1] if r["ca"] in gravados else r["status_antes"]
        if avisos:
            out.append({"ca": "", "resultado": "aviso", "motivo": "; ".join(avisos)})
    return out


def _guardar_prova(vault, rel, rec):
    with _trava("provas"):
        p = caminho_provas(vault)
        d = _ler_json(p, {})
        d["vault"] = os.path.realpath(vault)
        item = d.setdefault("specs", {}).setdefault(rel, {}).setdefault(rec["ca"], {"historico": []})
        item["ultima"] = rec
        item["historico"] = (item.get("historico") or [])[-(HISTORICO - 1):] + [
            {k: rec[k] for k in ("resultado", "data", "commit", "comando")}]
        _gravar_json(p, d)


def provas(vault):
    return _ler_json(caminho_provas(vault), {}).get("specs", {})


# ------------------------------------------------------------------ situação (derivada)
SITUACOES = ("pendente", "em-progresso", "provado", "reconferir", "sem-prova", "manual", "descartado")


def situacao_criterio(proj, spec, crit, prova):
    """Situação derivada de um critério e, quando for o caso, os arquivos que mudaram depois da prova."""
    if crit["status"] == "descartado":
        return "descartado", []
    if crit["status"] == "pendente":
        return "pendente", []
    if crit["status"] == "progresso":
        return "em-progresso", []
    if crit["tipo"] == "manual":
        return "manual", []
    ult = (prova or {}).get("ultima") or {}
    if crit["tipo"] != "comando" or ult.get("resultado") != "passou":
        return "sem-prova", []
    if ult.get("comando") != crit["comando"]:
        return "reconferir", []                 # o ✅ era do comando antigo; motivo em `motivo_reconferir`
    mudaram = [f for f, h in (ult.get("arquivos") or {}).items() if _hash_arquivo(os.path.join(proj, f)) != h]
    return ("reconferir" if mudaram else "provado"), mudaram


def situacao(vault, spec_path=None):
    """[{rel, titulo, numero, criterios: [{ca, criterio, comando, tipo, status, situacao, mudaram, aprovacao, prova}], resumo}]."""
    proj = pasta_projeto(vault)
    pv = provas(vault)
    out = []
    for p in ([spec_path] if spec_path else listar_specs(vault)):
        try:
            spec = ler_spec(p)
        except OSError:
            continue
        rel = os.path.relpath(p, vault)
        cr = []
        for c in spec["criterios"]:
            prova = (pv.get(rel) or {}).get(c["ca"])
            sit, mud = situacao_criterio(proj, spec, c, prova)
            item = {k: v for k, v in c.items() if not k.startswith("_")}
            motivo = ("comando mudou" if not mud else "arquivo mudou") if sit == "reconferir" else ""
            item.update(situacao=sit, mudaram=mud, motivo=motivo, prova=(prova or {}).get("ultima"),
                        aprovacao=(precisa_aprovacao(vault, c["comando"]) if c["tipo"] == "comando" else ""))
            if item["prova"]:
                item["prova"] = {k: v for k, v in item["prova"].items() if k != "arquivos"}
            cr.append(item)
        resumo = {s: sum(1 for c in cr if c["situacao"] == s) for s in SITUACOES}
        out.append({"rel": rel, "path": p, "titulo": spec["titulo"], "numero": spec["numero"], "criterios": cr, "resumo": resumo})
    return out


# ------------------------------------------------------------------ relatório para PR/CI (só lê; não roda nada)
def relatorio_markdown(vault):
    """Tabela Markdown dos critérios de todas as specs, com a situação e a última prova local (se houver). Serve de
    comentário de PR ou resumo de CI. Nunca roda comando: no CI não há aprovação do dono."""
    out = ["## Critérios das specs", "", "| Spec | CA | Critério | Situação | Última prova |", "|---|---|---|---|---|"]
    for s in situacao(vault):
        num = f"{s['numero']:03d}" if s["numero"] is not None else s["rel"]
        for cr in s["criterios"]:
            p = cr.get("prova") or {}
            prova = f"{p.get('resultado', '')} em {p.get('data', '')[:10]}" + (f" ({p['commit']})" if p.get("commit") else "") if p else "—"
            out.append(f"| {num} | {cr['ca']} | {cr['criterio'].replace('|', '/')} | {cr['situacao']} | {prova} |")
    out += ["", "Nenhum comando foi rodado para gerar este relatório (`xmem.py spec relatorio`)."]
    return "\n".join(out)


# ------------------------------------------------------------------ spec viva do sistema (derivada dos critérios provados)
SISTEMA_MAX_LINHAS = 60
NO_SISTEMA = {"provado": "", "manual": "", "reconferir": " (reconferir)", "sem-prova": " (sem prova)"}


def caminho_sistema(vault):
    try:
        papeis = read_manifest(vault)[0]
    except (OSError, SystemExit):
        papeis = {}
    return os.path.join(vault, papeis.get("sistema") or "SISTEMA.md")


def rascunho_sistema(vault, hoje=None):
    """SISTEMA.md: o que o sistema faz hoje, uma linha por critério concluído, agrupado por spec. Comportamento (o texto do
    critério), nunca o comando nem o arquivo. Curto por construção: até SISTEMA_MAX_LINHAS linhas de comportamento."""
    hoje = hoje or datetime.now().date().isoformat()
    corpo, n = [], 0
    for s in situacao(vault):
        itens = [f"- {c['criterio']}{NO_SISTEMA[c['situacao']]}" for c in s["criterios"] if c["situacao"] in NO_SISTEMA]
        if not itens:
            continue
        if n + len(itens) > SISTEMA_MAX_LINHAS:
            corpo.append(f"\n(… mais specs; o limite é {SISTEMA_MAX_LINHAS} linhas: veja `xmem.py spec status`)")
            break
        corpo += ["", f"## {s['titulo']}"] + itens
        n += len(itens)
    cab = ["---", "tipo: sistema", f"atualizado: {hoje}", "fonte: critérios concluídos das specs (xmem.py spec sistema)", "---", "",
           "# Sistema — o que ele faz hoje", "",
           "Comportamento, não implementação. Cada linha vem de um critério concluído; a fonte é a spec. Reescrito ao fechar uma feature."]
    return "\n".join(cab + (corpo or ["", "(nenhum critério concluído ainda)"])) + "\n"


def gravar_sistema(vault, texto):
    p = caminho_sistema(vault)
    with _trava("specs"):
        if os.path.isfile(p):
            bdir = _mkdir(os.path.join(dados(), "backups", "specs", _slug(vault)))
            shutil.copy2(p, os.path.join(bdir, f"SISTEMA.md-{datetime.now():%Y%m%d-%H%M%S-%f}"))
        fd, tmp = tempfile.mkstemp(dir=os.path.dirname(p), prefix=".sbtmp-")
        with os.fdopen(fd, "w", encoding="utf-8") as fh:
            fh.write(texto)
        os.replace(tmp, p)
    return p


# ------------------------------------------------------------------ arquivo editado -> critérios e testes (tdd-hook)
CODIGO = (".py", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".go", ".dart", ".rs", ".java", ".kt", ".rb", ".swift", ".php",
          ".cs", ".c", ".cc", ".cpp", ".h", ".ex", ".exs", ".scala", ".vue", ".svelte")
PASTAS_TESTE = ("tests", "test", "spec", "__tests__", "testes")
MAX_TESTES = 5


def eh_teste(rel):
    nome = os.path.basename(rel)
    base = os.path.splitext(nome)[0]
    return (nome.startswith("test_") or base.endswith(("_test", "_spec", "Test", "Tests")) or ".test." in nome or ".spec." in nome
            or any(p in rel.split(os.sep)[:-1] for p in PASTAS_TESTE))


def testes_por_convencao(proj, rel):
    """Testes que a convenção da linguagem liga a um arquivo de código (só os que existem). Um teste aponta para si mesmo."""
    if eh_teste(rel):
        return [rel]
    d, nome = os.path.split(rel)
    base, ext = os.path.splitext(nome)
    partes = d.split(os.sep) if d else []
    resto = os.path.join(*partes[1:]) if len(partes) > 1 else ""
    c = []
    if ext == ".py":
        c = [f"tests/test_{base}.py", f"test/test_{base}.py", os.path.join(d, f"test_{base}.py"), f"tests/{base}_test.py",
             os.path.join("tests", resto, f"test_{base}.py")]
    elif ext in (".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".vue", ".svelte"):
        c = [os.path.join(d, f"{base}.test{ext}"), os.path.join(d, f"{base}.spec{ext}"), os.path.join(d, "__tests__", f"{base}.test{ext}"),
             f"tests/{base}.test{ext}", f"test/{base}.test{ext}"]
    elif ext == ".go":
        c = [os.path.join(d, f"{base}_test.go")]
    elif ext == ".dart":
        c = [os.path.join("test", resto, f"{base}_test.dart"), f"test/{base}_test.dart"]
    elif ext in (".java", ".kt"):
        c = [rel.replace(f"src{os.sep}main", f"src{os.sep}test").replace(nome, f"{base}Test{ext}")]
    elif ext == ".rb":
        c = [os.path.join("spec", resto, f"{base}_spec.rb"), f"test/{base}_test.rb"]
    elif ext == ".rs":
        c = [f"tests/{base}.rs"]
    achados = [os.path.normpath(x) for x in c if x and os.path.isfile(os.path.join(proj, x))]
    if not achados and len(base) >= 3:          # procura curta nas pastas de teste comuns, pelo nome
        vistos = 0
        for pasta in PASTAS_TESTE:
            for raiz, dirs, arqs in os.walk(os.path.join(proj, pasta)):
                dirs[:] = [x for x in dirs if not x.startswith(".") and x not in ("node_modules", "__pycache__")]
                for f in arqs:
                    vistos += 1
                    if base.lower() in f.lower() and ("test" in f.lower() or "spec" in f.lower()):
                        achados.append(os.path.relpath(os.path.join(raiz, f), proj))
                if vistos > 3000:
                    break
    return sorted(dict.fromkeys(achados))[:MAX_TESTES]


def mapa_ligacoes(vault):
    """{arquivo relativo ao projeto: [critérios ligados]}, lido uma vez para várias consultas."""
    proj, mapa = pasta_projeto(vault), {}
    for p in listar_specs(vault):
        try:
            spec = ler_spec(p)
        except OSError:
            continue
        for c in spec["criterios"]:
            if c["status"] == "descartado":
                continue
            for f in arquivos_ligados(proj, spec, c["ca"]):
                mapa.setdefault(f, []).append({"spec": os.path.relpath(p, vault), "numero": spec["numero"], "ca": c["ca"], "comando": c["comando"]})
    return mapa


def afetados(vault, arquivo, mapa=None):
    """O que um arquivo editado afeta: critérios de spec ligados a ele e testes por convenção. None se o arquivo é do vault
    ou de fora do projeto. Só lê: nunca roda nada. `mapa` (de `mapa_ligacoes`) evita reler as specs a cada arquivo."""
    proj = pasta_projeto(vault)
    alvo = os.path.realpath(arquivo)
    if not alvo.startswith(os.path.realpath(proj) + os.sep) or alvo.startswith(os.path.realpath(vault) + os.sep):
        return None
    rel = os.path.relpath(alvo, os.path.realpath(proj))
    crit = list((mapa if mapa is not None else mapa_ligacoes(vault)).get(rel, []))
    return {"arquivo": rel, "criterios": crit, "testes": testes_por_convencao(proj, rel), "codigo": rel.endswith(CODIGO)}


def aviso_edicao(d):
    """Texto curto para o contexto (no máximo ~500 caracteres) ou '' se não há o que dizer."""
    if not d:
        return ""
    partes = []
    if d["criterios"]:
        partes.append("afeta " + "; ".join(f"{c['ca']} da spec {c['numero'] if c['numero'] is not None else c['spec']}"
                                           + (f" (`{c['comando'][:80]}`)" if c["comando"] else " (passo manual)") for c in d["criterios"][:3]))
    if d["testes"]:
        partes.append("testes por convenção: " + ", ".join(d["testes"]))
    if not partes:
        if not d["codigo"] or eh_teste(d["arquivo"]):
            return ""
        return f"tdd-hook: {d['arquivo']} está sem teste ligado (nenhum critério de spec nem teste por convenção). Nenhum teste foi rodado."
    txt = f"tdd-hook: {d['arquivo']} " + "; ".join(partes) + ". Nenhum teste foi rodado (o hook só aponta)."
    if d["criterios"] and d["criterios"][0]["numero"] is not None:
        txt += f" Para provar: `xmem.py spec verificar --spec {d['criterios'][0]['numero']:03d} --ca {d['criterios'][0]['ca']}`."
    return txt[:560]


def hook_edicao(entrada, cwd=None):
    """Hook de PostToolUse: recebe o JSON do Claude Code e devolve o JSON de saída (ou '' para ficar quieto)."""
    try:
        ev = json.loads(entrada or "{}")
    except ValueError:
        return ""
    ti = ev.get("tool_input") or {}
    arq = ti.get("file_path") or ti.get("notebook_path") or ""
    if not arq:
        return ""
    base = ev.get("cwd") or cwd or os.getcwd()
    arq = arq if os.path.isabs(arq) else os.path.join(base, arq)
    xm = sys.modules.get("xmem")
    if xm is None or not hasattr(xm, "achar_vault"):
        import xmem as xm  # noqa: F811
    vault = xm.achar_vault(os.path.dirname(arq)) or xm.achar_vault(base)
    if not vault or _manifesto(vault).get("tdd_hook") != "true":
        return ""
    txt = aviso_edicao(afetados(vault, arq))
    if not txt:
        return ""
    return json.dumps({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": xm.sanear_injecao(txt)}}, ensure_ascii=False)


# ------------------------------------------------------------------ linha de comando (via xmem.py spec ...)
def _vault_de(a, c):
    if getattr(a, "vault", None):
        v = os.path.abspath(a.vault)
        return v if os.path.isfile(os.path.join(v, "_secondbrain.md")) else None
    if getattr(a, "project", None) and c is not None:
        row = c.execute("select min(vault) v from notes where project=?", (a.project,)).fetchone()
        if row and row["v"]:
            return row["v"]
    xm = sys.modules.get("xmem")
    if xm is None or not hasattr(xm, "achar_vault"):
        import xmem as xm  # noqa: F811
    return xm.achar_vault(os.getcwd())


SIMBOLO = {"passou": "✓", "falhou": "✗", "tempo-esgotado": "✗", "erro": "✗", "aguarda-aprovacao": "?", "manual": "·", "vazia": "·",
           "descartado": "-", "aviso": "!"}


def cmd(a, c):
    vault = _vault_de(a, c)
    if not vault:
        raise SystemExit("spec: " + MSG["sem_vault"])
    spec = achar_spec(vault, a.spec) if getattr(a, "spec", None) else None
    if getattr(a, "spec", None) and not spec:
        raise SystemExit("spec: " + MSG["sem_spec"].format(spec=a.spec))
    sub = a.spec_cmd
    if sub == "relatorio":
        print(relatorio_markdown(vault))
        return
    if sub == "sistema":
        txt = rascunho_sistema(vault)
        if not a.gravar:
            print(txt + "\n(rascunho: nada foi gravado; com o sim do usuário, --gravar --sim)")
            return
        if not a.sim:
            raise SystemExit("spec sistema: gravar SISTEMA.md exige o sim do usuário (--sim). Nada foi gravado.")
        print(f"gravado: {gravar_sistema(vault, txt)}")
        return
    if sub == "afetados":
        d = afetados(vault, os.path.abspath(a.arquivo))
        print(json.dumps(d, ensure_ascii=False, indent=1) if a.json else (aviso_edicao(d) or "nada ligado a este arquivo"))
        return
    if sub == "status":
        d = situacao(vault, spec)
        if a.json:
            print(json.dumps({"vault": vault, "specs": d}, ensure_ascii=False, indent=1))
            return
        for s in d:
            r = {k: v for k, v in s["resumo"].items() if v}
            print(f"## {s['titulo']}  ({', '.join(f'{v} {k}' for k, v in r.items()) or 'sem critérios'})")
            for cr in s["criterios"]:
                if cr["situacao"] in ("provado", "descartado"):
                    continue
                extra = f" · mudou: {', '.join(cr['mudaram'])}" if cr["mudaram"] else ""
                apr = f" · {cr['aprovacao']}" if cr["aprovacao"] and cr["situacao"] != "manual" else ""
                rot = cr["situacao"] + (f" ({cr['motivo']})" if cr.get("motivo") else "")
                print(f"- {cr['ca']} [{rot}] {cr['criterio'][:90]}{extra}{apr}")
        return
    alvos = [spec] if spec else listar_specs(vault)
    if sub == "aprovar":
        if not spec:
            raise SystemExit("spec aprovar: diga qual spec (--spec NNN)")
        cmds = [cr for cr in ler_spec(spec)["criterios"] if cr["tipo"] == "comando" and (not a.ca or cr["ca"] == a.ca) and cr["status"] != "descartado"]
        pend = [cr for cr in cmds if precisa_aprovacao(vault, cr["comando"])]
        if not pend:
            print("nada a aprovar: os comandos desta spec já estão aprovados.")
            return
        if not a.sim:
            print("Aprovar o TEXTO EXATO destes comandos (rodam na pasta do projeto, " + pasta_projeto(vault) + "):")
            for cr in pend:
                print(f"- {cr['ca']}: {cr['comando']}\n    ({precisa_aprovacao(vault, cr['comando'])})")
            print("Confira e rode de novo com --sim. Comando que altera estado e vault versionado pedem confirmação a cada execução.")
            raise SystemExit(1)
        rc = 0
        for cr in pend:
            try:
                aprovar(vault, cr["comando"])
                print(f"aprovado {cr['ca']}: {cr['comando']}")
            except ValueError as e:
                print(f"não aprovado {cr['ca']}: {e}")
                rc = 1
        raise SystemExit(rc)
    # verificar
    todos = []
    for p in alvos:
        res = verificar(vault, p, ca=a.ca, confirmar=a.sim, gravar=not a.sem_gravar, timeout=a.timeout)
        for r in res:
            r["spec"] = os.path.relpath(p, vault)
        todos += res
    ruim = [r for r in todos if r["resultado"] in ("falhou", "tempo-esgotado", "erro", "aguarda-aprovacao")]
    if a.json:
        print(json.dumps({"vault": vault, "resultados": todos}, ensure_ascii=False, indent=1))
    else:
        for r in todos:
            linha = f"{SIMBOLO.get(r['resultado'], '?')} {r.get('spec', '')} {r['ca']} {r['resultado']}"
            if r["resultado"] in ("passou", "falhou", "tempo-esgotado", "erro"):
                linha += f" ({r.get('duracao', 0)} s)"
            if r["resultado"] == "aguarda-aprovacao":
                linha += f": `{r['comando']}` ({r['motivo']})"
            elif r.get("motivo"):
                linha += f": {r['motivo']}"
            print(linha)
            if r["resultado"] in ("falhou", "tempo-esgotado", "erro"):
                print("    " + r["trecho"].replace("\n", "\n    ") + f"\n    log: {r['log']}")
    if ruim:
        raise SystemExit(1)


def add_parser(sp):
    s = sp.add_parser("spec", help="critérios das specs: situação, verificação aprovada e prova (o V do CEMV)")
    ss = s.add_subparsers(dest="spec_cmd", required=True)
    x = ss.add_parser("afetados", help="critérios e testes que um arquivo afeta (o mesmo do tdd-hook); só lê")
    x.add_argument("arquivo"); x.add_argument("project", nargs="?"); x.add_argument("--vault"); x.add_argument("--json", action="store_true")
    x.set_defaults(spec=None)
    x = ss.add_parser("relatorio", help="tabela Markdown dos critérios e da última prova (comentário de PR/CI); não roda nada")
    x.add_argument("project", nargs="?"); x.add_argument("--vault")
    x.set_defaults(spec=None)
    x = ss.add_parser("sistema", help="rascunho do SISTEMA.md (spec viva: o comportamento concluído); grava só com --gravar --sim")
    x.add_argument("project", nargs="?"); x.add_argument("--vault"); x.add_argument("--gravar", action="store_true"); x.add_argument("--sim", action="store_true")
    x.set_defaults(spec=None)
    for nome, ajuda in (("status", "critérios e situação: pendente, provado, reconferir, sem prova"),
                        ("verificar", "roda os comandos de verificação aprovados e grava a prova"),
                        ("aprovar", "aprova o texto exato dos comandos de uma spec (mostra antes; grava com --sim)")):
        x = ss.add_parser(nome, help=ajuda)
        x.add_argument("project", nargs="?")
        x.add_argument("--vault")
        x.add_argument("--spec")
        if nome != "status":
            x.add_argument("--ca")
            x.add_argument("--sim", action="store_true", help="o dono confirmou o texto exato (nesta execução)")
        if nome == "verificar":
            x.add_argument("--sem-gravar", action="store_true", help="roda e guarda a prova, mas não muda a spec")
            x.add_argument("--timeout", type=int, default=TIMEOUT_PADRAO)
        if nome != "aprovar":
            x.add_argument("--json", action="store_true")


if __name__ == "__main__":
    if sys.argv[1:2] == ["hook-edicao"]:        # hooks/post-edit.sh: rápido, sem índice, nunca falha alto
        try:
            saida = hook_edicao(sys.stdin.read())
        except Exception:  # noqa: BLE001
            saida = ""
        if saida:
            print(saida)
    else:
        print("uso: xmem.py spec status|verificar|aprovar|afetados ... (ou specs.py hook-edicao, usado pelo hook)")
