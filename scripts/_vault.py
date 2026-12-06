"""Utilitários compartilhados dos scripts do CEMV (somente stdlib)."""
import os
import re

# Dados locais: ~/.local/share/cemv. A pasta antiga (até a 0.9) continua lida como reserva, arquivo por arquivo, até alguém
# rodar `xmem.py auto migrar-dados --sim` (que só copia; nunca apaga a antiga).
PASTA_DADOS = ("cemv", "secondbrain")


def env(nome, padrao=None):
    """Variável `CEMV_<nome>`, com a antiga `SECONDBRAIN_<nome>` como reserva."""
    return os.environ.get("CEMV_" + nome) or os.environ.get("SECONDBRAIN_" + nome) or padrao


def pasta_dados(antiga=False):
    return os.path.join(os.path.expanduser("~"), ".local", "share", PASTA_DADOS[1 if antiga else 0])


def dado(*partes):
    """Caminho de um dado local: `CEMV_DADOS` se definido; senão o novo, a menos que só o antigo exista (reserva)."""
    base = env("DADOS")
    if base:
        return os.path.join(base, *partes)
    novo, antigo = os.path.join(pasta_dados(), *partes), os.path.join(pasta_dados(True), *partes)
    return antigo if (not os.path.exists(novo) and os.path.exists(antigo)) else novo


def plano_migracao_dados():
    """[(origem, destino)] do que existe na pasta antiga e ainda não existe na nova (arquivo por arquivo)."""
    antigo, novo, out = pasta_dados(True), pasta_dados(), []
    for raiz, dirs, arqs in os.walk(antigo):
        dirs[:] = [d for d in dirs if d != "bin"]          # as ferramentas são do instalador, não dados
        for f in arqs:
            o = os.path.join(raiz, f)
            d = os.path.join(novo, os.path.relpath(o, antigo))
            if not os.path.lexists(d) and not os.path.islink(o):
                out.append((o, d))
    return sorted(out)

SKIP_DIRS = {".obsidian", ".git", ".trash", "node_modules", "imports"}
# status que tiram a nota da busca e do quadro (prefixo, sem acento e sem caixa não: o frontmatter é do dono)
INACTIVE_STATUS = ("obsolet", "substitu", "rejeitad", "arquivad", "descartad", "superseded", "deprecated", "cancelad", "encerrad")

# Padrões de segredo, uma lista só para a guarda de publicação e para o `absorb-check`.
# ALTA precisão: formato próprio, quase sem falso positivo (a guarda barra commit com eles).
SEGREDOS_ALTA = [
    (r"AKIA[0-9A-Z]{16}", "chave AWS"),
    (r"-----BEGIN (?:RSA |EC |DSA |OPENSSH )?PRIVATE KEY-----", "chave privada"),
    (r"gh[pousr]_[A-Za-z0-9]{30,}", "token do GitHub"),
    (r"github_pat_[A-Za-z0-9_]{22,}", "token fino do GitHub"),
    (r"xox[baprs]-[A-Za-z0-9\-]{10,}", "token do Slack"),
    (r"Bearer [A-Za-z0-9_\-.]{20,}", "token Bearer"),
    (r"(?<![A-Za-z0-9])sk-[A-Za-z0-9_\-]{32,}", "chave de API"),
]
# RUIDOSOS: pegam texto comum ("senha: ...", 16 dígitos); servem de aviso ao gravar nota, não para barrar commit.
SEGREDOS_RUIDOSOS = [
    (r"(?i)(password|senha)\s*[:=]\s*[^\s]{6,}", "senha em texto"),
    (r"(?i)secret\s*[:=]\s*[^\s]{6,}", "segredo em texto"),
    (r"\b\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}\b", "cartão de crédito"),
]


def read_manifest(vault):
    """Retorna (papeis, extras) lidos do frontmatter de _secondbrain.md."""
    text = open(os.path.join(vault, "_secondbrain.md"), encoding="utf-8").read()
    fm = re.match(r"---\r?\n(.*?)\r?\n---", text, re.S)
    if not fm:
        raise SystemExit("manifesto sem frontmatter")
    papeis, extras, sec = {}, [], None
    for ln in fm.group(1).splitlines():
        if re.match(r"^(papeis|extras):", ln):
            sec = ln.split(":")[0]
            continue
        if ln and not ln.startswith((" ", "\t")):
            sec = None
        if sec == "papeis":
            m = re.match(r"^\s+([a-z]+):\s*([^#\s][^#]*?)\s*(#.*)?$", ln)
            if m:
                papeis[m.group(1)] = m.group(2).strip()
        elif sec == "extras":
            m = re.search(r"path:\s*([^,}]+),\s*descricao:\s*\"([^\"]*)\"", ln)
            if m:
                extras.append((m.group(1).strip(), m.group(2)))
    return papeis, extras


def detectar_repos(proj, vault_abs):
    """Repositórios git até 2 níveis abaixo da pasta do projeto, fora do vault. Os que estão numa pasta `referencias` entram como `referencia`."""
    out = []
    for root, dirs, _ in os.walk(proj):
        depth = root[len(proj):].count(os.sep)
        if os.path.abspath(root) == vault_abs:
            dirs[:] = []
            continue
        if ".git" in dirs or os.path.isfile(os.path.join(root, ".git")):
            ref = any(p in ("referencias", "references", "referencia") for p in os.path.relpath(root, proj).split(os.sep))
            valido = _repo_valido(root)
            out.append({"caminho": root, "papel": "referencia" if ref else "ativo", "declarado": False, "valido": valido})
            if valido:
                dirs[:] = []
                continue
            # `.git` que o git não reconhece: sinaliza e continua descendo, porque os repositórios de dentro podem ser válidos
        dirs[:] = [d for d in dirs if d not in ("node_modules", ".git", "build", "target", ".venv", "venv") and not d.endswith("SecondBrain")] if depth < 2 else []
    return sorted(out, key=lambda r: r["caminho"])


def _repo_valido(path):
    import subprocess
    try:
        return subprocess.run(["git", "-C", path, "rev-parse", "--git-dir"], capture_output=True).returncode == 0
    except OSError:
        return False


def read_repos(vault):
    """[{caminho, papel, declarado, valido}] dos repositórios git do projeto.

    Declarados no manifesto, na chave `repos:` (um por linha, relativo à pasta do projeto, ao lado do vault):
        repos:
          - ds-evidencia ativo
          - referencias/repo-antigo referencia      # só se consulta sob pedido
    `ativo` entra na conciliação; `referencia` só com --incluir-referencias. Sem a chave, detecta repositórios até 2 níveis
    abaixo da pasta do projeto; os que estão numa pasta `referencias`/`references` entram como `referencia`.
    `valido` é falso quando existe `.git` mas o git não o reconhece (repositório quebrado)."""
    proj = os.path.dirname(os.path.abspath(vault))
    text = open(os.path.join(vault, "_secondbrain.md"), encoding="utf-8").read()
    fm = re.match(r"---\r?\n(.*?)\r?\n---", text, re.S)
    decl, sec = [], None
    for ln in (fm.group(1).splitlines() if fm else []):
        if re.match(r"^repos:\s*(#.*)?$", ln):
            sec = "repos"
            continue
        if ln and not ln.startswith((" ", "\t")):
            sec = None
        m = re.match(r"^\s+-\s+(?:\"([^\"]+)\"|'([^']+)'|(\S+))(?:\s+(ativo|referencia))?\s*(#.*)?$", ln) if sec == "repos" else None
        if m:
            decl.append((m.group(1) or m.group(2) or m.group(3), m.group(4) or "ativo"))
    out = []
    if decl:
        for rel, papel in decl:
            path = os.path.normpath(os.path.join(proj, rel))
            # o caminho é relativo à pasta do projeto: absoluto ou `../` que sai dela não vale (o manifesto pode ser alheio)
            if os.path.isabs(rel) or not (path == proj or path.startswith(proj + os.sep)):
                out.append({"caminho": path, "papel": papel, "declarado": True, "valido": False, "aviso": f"fora da pasta do projeto: {rel}"})
            elif not os.path.exists(os.path.join(path, ".git")):
                out.append({"caminho": path, "papel": papel, "declarado": True, "valido": False, "aviso": f"não é um repositório git (sem .git): {rel}"})
            else:
                out.append({"caminho": path, "papel": papel, "declarado": True, "valido": _repo_valido(path)})
        return out
    return detectar_repos(proj, os.path.abspath(vault))


_FM = re.compile(r"---\r?\n(.*?)\r?\n---\r?\n?", re.S)


def _sem_comentario(v):
    """`valor  # comentário` -> `valor`; um `#` dentro de aspas fica."""
    v = v.strip()
    if v and v[0] in "\"'":
        fim = v.find(v[0], 1)
        if fim > 0:
            return v[:fim + 1]
    return re.sub(r"\s+#.*$", "", v).strip()


def _escalar(v):
    v = _sem_comentario(v)
    if len(v) >= 2 and v[0] == v[-1] and v[0] in "\"'":
        return v[1:-1]
    return {"true": True, "false": False}.get(v, v)


def _lista_inline(v):
    """`[a, "b c", d]` -> ['a', 'b c', 'd']."""
    return [(a or b or c).strip() for a, b, c in re.findall(r'\s*"([^"]*)"|\s*\'([^\']*)\'|([^,\[\]]+)', v) if (a or b or c).strip()]


def frontmatter_simples(raw):
    """Frontmatter sem PyYAML (só stdlib): `chave: valor`, listas `[a, b]` e `- item`, mapa de um nível (`metadata:` + filhos),
    aspas e comentários. O que não entende (âncoras, blocos `|`, aninhamento fundo) fica como texto, nunca derruba."""
    fm, atual = {}, None
    for ln in raw.splitlines():
        if not ln.strip() or ln.lstrip().startswith("#"):
            continue
        if not ln.startswith((" ", "\t", "-")):
            if ":" not in ln:
                atual = None
                continue
            k, v = ln.split(":", 1)
            k, v = k.strip(), _sem_comentario(v)
            if not v:
                fm[k] = ""
                atual = k
            elif v.startswith("[") and v.endswith("]"):
                fm[k], atual = _lista_inline(v), None
            else:
                fm[k], atual = _escalar(v), None
            continue
        if atual is None:
            continue
        item = ln.strip()
        if item.startswith("- "):
            if not isinstance(fm[atual], list):
                fm[atual] = []
            fm[atual].append(_escalar(item[2:]))
        elif ":" in item and fm[atual] in ("", {}) or isinstance(fm[atual], dict):
            if not isinstance(fm[atual], dict):
                fm[atual] = {}
            k2, v2 = item.split(":", 1)
            fm[atual][k2.strip()] = _escalar(v2)
    return fm


def parse_frontmatter(text, usar_yaml=True):
    """(frontmatter, corpo): o único leitor de frontmatter das notas. Usa PyYAML se existir e cai no leitor simples se faltar
    ou se o YAML for inválido. `None` vira "". Datas e números chegam como o PyYAML os dá; use `comparavel` para comparar."""
    m = _FM.match(text)
    if not m:
        return {}, text
    raw, fm = m.group(1), {}
    if usar_yaml:
        try:
            import yaml
            data = yaml.safe_load(raw)
            if isinstance(data, dict):
                fm = {str(k): ("" if v is None else v) for k, v in data.items()}
        except Exception:      # YAML inválido (`titulo: a: b`): o leitor simples ainda tira o que dá
            fm = {}
    if not fm:
        fm = frontmatter_simples(raw)
    return fm, text[m.end():]


def comparavel(v):
    """Forma neutra para comparar o que dois leitores entenderam: texto, lista de texto ou mapa de texto."""
    from datetime import date, datetime
    if isinstance(v, (list, tuple)):
        return [comparavel(x) for x in v]
    if isinstance(v, dict):
        return {str(k): comparavel(x) for k, x in v.items()}
    if isinstance(v, (date, datetime)):
        return v.isoformat()[:10]
    if isinstance(v, bool):
        return "true" if v else "false"
    t = "" if v is None else str(v)
    return str(int(t)) if t.isdigit() else t          # `002` (texto) e 2 (o inteiro que o YAML 1.1 lê) são o mesmo número


def numero_da_nota(rel):
    """Número no começo do nome do arquivo (`003 - Título.md` -> 3), ou None."""
    m = re.match(r"(\d+)\b", os.path.basename(rel))
    return int(m.group(1)) if m else None


def numeros_citados(valor):
    """Números de 1 a 4 dígitos num valor de frontmatter, fora de [[links]]. O YAML 1.1 lê `003` sem aspas como o inteiro 3:
    compare por número (`numero_da_nota`), nunca pelo texto com zeros."""
    return {int(x) for x in re.findall(r"\b\d{1,4}\b", re.sub(r"\[\[[^\]]*\]\]", "", str(valor or "")))}


def divergencias_frontmatter(text):
    """Chaves que o PyYAML e o leitor simples entendem de forma diferente (ex.: `no` vira falso no YAML 1.1; mapa fundo).
    [] se for igual ou se não há PyYAML para comparar. Quando há divergência, o resultado depende de ter PyYAML instalado."""
    try:
        import yaml  # noqa: F401
    except ImportError:
        return []
    a, _ = parse_frontmatter(text, usar_yaml=True)
    m = _FM.match(text)
    if not m:
        return []
    b = frontmatter_simples(m.group(1))
    return sorted(k for k in set(a) | set(b) if comparavel(a.get(k, "")) != comparavel(b.get(k, "")))


def split_frontmatter(text):
    """Frontmatter só com valores de texto (listas viram "a, b"), sem PyYAML: para os geradores de índice e de ESTADO."""
    fm, body = parse_frontmatter(text, usar_yaml=False)
    return {k: (", ".join(str(x) for x in v) if isinstance(v, list) else "" if isinstance(v, dict) else
                ("true" if v is True else "false" if v is False else str(v))) for k, v in fm.items()}, body


def first_h1(body):
    for ln in body.splitlines()[:40]:
        if ln.startswith("# "):
            return ln[2:].strip()
    return None


def md_files(path):
    out = []
    for root, dirs, files in os.walk(path):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not d.startswith("."))
        for f in sorted(files):
            if f.endswith(".md") and f not in ("README.md", "_secondbrain.md", "INDEX.md"):
                out.append(os.path.join(root, f))
    return out
