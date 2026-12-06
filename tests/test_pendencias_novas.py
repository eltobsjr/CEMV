"""Marcador #tarefa, campo verificado::, `board ready`, `board add --prazo --responsavel` e a convergência de sinais no reconcile."""
import importlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import date, timedelta
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
MANIFESTO = "---\nschema: 2\nsensibilidade: normal\nbackup: true\nmodulos: [devtrack]\npapeis:\n  devtrack: devtrack/\nrepos:\n  - codigo ativo\n---\n\n# m\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def dia(n):
    return (date.today() - timedelta(days=n)).isoformat()


def git(repo, *a, **env):
    return subprocess.run(["git", "-C", repo, "-c", "user.name=Ana Dev", "-c", "user.email=t@t", *a], check=True, capture_output=True, text=True,
                          env=dict(os.environ, **env))


class PendTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "pend"):
            sys.modules.pop(m, None)
        cls.pend = importlib.import_module("pend")

    def test_marcador_e_limpo_do_titulo_e_da_comparacao(self):
        p = self.pend
        self.assertTrue(p.marcada("Migrar o banco para o PG 16 #tarefa"))
        self.assertTrue(p.marcada("#tarefa Migrar o banco"))
        self.assertFalse(p.marcada("Migrar o banco #tarefas-antigas"), "só a etiqueta exata")
        self.assertFalse(p.marcada("nada"))
        self.assertEqual(p.limpa_marcador("Migrar o banco para o PG 16 #tarefa"), "Migrar o banco para o PG 16")
        self.assertEqual(p.tokens("Migrar o banco #tarefa"), p.tokens("Migrar o banco"))

    def test_marcada_nunca_e_ruido(self):
        p = self.pend
        self.assertEqual(p.ruido("O serviço volta sozinho? #tarefa"), "", "vira tarefa por decisão de quem escreveu")
        self.assertEqual(p.ruido("O serviço volta sozinho?"), "pergunta")
        self.assertEqual(p.ruido("Nenhum commit feito #tarefa"), "")
        self.assertEqual(p.ruido("Nenhum commit feito"), "narrativo")

    def test_marcada_nao_vira_sem_sinal_por_silencio(self):
        p = self.pend
        todos = [{"text": "Configurar rotação de logs do servidor #tarefa", "checked": 0, "data": dia(60), "rel": "devtrack/a.md", "kind": "devtrack", "line": 5},
                 {"text": "Configurar balanceador do cluster", "checked": 0, "data": dia(60), "rel": "devtrack/a.md", "kind": "devtrack", "line": 6},
                 {"text": "Outra coisa qualquer sem relação alguma", "checked": 1, "data": dia(1), "rel": "devtrack/b.md", "kind": "devtrack", "line": 3}]
        pj = p.Projeto(todos, dia(1))
        est, evid, _ = pj.classificar(todos[0]["text"], todos[0]["data"], todos[0]["rel"])
        self.assertEqual(est, "")
        self.assertIn("#tarefa", evid)
        est2, _, _ = pj.classificar(todos[1]["text"], todos[1]["data"], todos[1]["rel"])
        self.assertEqual(est2, "sem-sinal", "sem marcador, o silêncio de 14+ dias vale")


class QuadroTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="pnovas-")
        os.environ["HOME"] = cls.home
        os.environ["SECONDBRAIN_XMEM_DB"] = os.path.join(cls.home, "xmem.db")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "pend", "reconcile"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.board = importlib.import_module("board")
        cls.proj = os.path.join(cls.home, "dev/proj_q")
        cls.vault = cls.proj + "/ProjQSecondBrain"
        write(cls.vault + "/_secondbrain.md", MANIFESTO)
        cls.nota = cls.vault + f"/devtrack/{dia(2)} - Sessão.md"
        write(cls.nota, f"---\ntipo: devtrack\ndata: {dia(2)}\n---\n\n# Sessão\n\n## Status\n\n"
              "- [ ] Migrar o banco para o PG 16 #tarefa\n- [ ] Escrever o guia de instalação do módulo\n- [ ] Revisar o contrato do parceiro #tarefa\n")
        os.makedirs(cls.proj + "/codigo")
        git(cls.proj + "/codigo", "init", "-q")
        cls.c = cls.xmem.index(quiet=True)

    @classmethod
    def tearDownClass(cls):
        cls.c.close()
        shutil.rmtree(cls.home, ignore_errors=True)

    def cards(self):
        return {k["titulo"]: k for k in self.board.build(self.c, "proj_q", ocultos=True)}

    def test_titulo_do_cartao_vem_sem_o_marcador(self):
        cs = self.cards()
        self.assertIn("Migrar o banco para o PG 16", cs)
        self.assertTrue(cs["Migrar o banco para o PG 16"]["marcada"])
        self.assertFalse(cs["Escrever o guia de instalação do módulo"]["marcada"])

    def test_verificar_grava_o_campo_e_aparece_no_cartao(self):
        k = self.cards()["Escrever o guia de instalação do módulo"]
        a = SimpleNamespace(board_cmd="verificar", project="proj_q", id=k["id"], como="pytest tests/test_guia.py", dry_run=False, confirmo=False, project_atual="proj_q")
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.board.cmd(a, self.c)
        self.assertIn("verificado = pytest tests/test_guia.py", buf.getvalue())
        txt = open(self.vault + "/quadro.md", encoding="utf-8").read()
        self.assertIn("  verificado:: pytest tests/test_guia.py", txt)
        k2 = self.cards()["Escrever o guia de instalação do módulo"]
        self.assertEqual(k2["verificado"], "pytest tests/test_guia.py")
        self.assertIn("verificado: pytest tests/test_guia.py", self.board.fmt_card(k2))
        a.como = ""
        with redirect_stdout(io.StringIO()):
            self.board.cmd(a, self.c)
        self.assertNotIn("verificado::", open(self.vault + "/quadro.md", encoding="utf-8").read(), "sem texto, limpa")

    def test_add_com_prazo_responsavel_e_id(self):
        a = SimpleNamespace(board_cmd="add", project="proj_q", titulo="Corrigir o plano de ação X", coluna="a-fazer", prioridade="P1", etiqueta=["postmortem-003"],
                            origem="[[postmortems/003 - Falha]]", prazo="2030-01-15", responsavel="Ana", dry_run=False, confirmo=False, sem_sim=False, sem_propagar=True,
                            project_atual="proj_q")
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.board.cmd(a, self.c)
        saida = buf.getvalue()
        self.assertRegex(saida, r"id: m[0-9a-f]{6}")
        txt = open(self.vault + "/quadro.md", encoding="utf-8").read()
        self.assertIn("Corrigir o plano de ação X", txt)
        self.assertIn("#postmortem-003", txt)
        self.assertIn("prazo:: 2030-01-15", txt)
        self.assertIn("responsavel:: Ana", txt)

    def test_ready_exclui_bloqueados_e_ordena_por_prioridade_e_prazo(self):
        base = {"status": "a-fazer", "oculto": "", "bloqueado_por": [], "idade_dias": 1}
        cards = [dict(base, id="a1", prioridade="P2", prazo="2030-02-01", titulo="a"),
                 dict(base, id="b2", prioridade="P0", prazo="", titulo="b"),
                 dict(base, id="c3", prioridade="P2", prazo="2030-01-01", titulo="c"),
                 dict(base, id="d4", prioridade="P1", prazo="", titulo="d", bloqueado_por=["a1"]),            # a1 ainda aberto
                 dict(base, id="e5", prioridade="P1", prazo="", titulo="e", bloqueado_por=["aguardando o fornecedor"]),   # texto livre
                 dict(base, id="f6", prioridade="P3", prazo="", titulo="f", bloqueado_por=["z9"]),
                 {"status": "feito", "id": "z9", "prioridade": "", "prazo": "", "titulo": "z", "oculto": "", "bloqueado_por": [], "idade_dias": 1},
                 dict(base, id="g7", prioridade="P0", prazo="", titulo="g", oculto="sem-sinal"),
                 dict(base, id="h8", prioridade="P0", prazo="", titulo="h", status="fazendo")]
        ids = [k["id"] for k in self.board.prontos(cards)]
        # f6 estava bloqueado por z9, que já está feito: o bloqueio acabou e o cartão entra (por último: P3)
        self.assertEqual(ids, ["b2", "c3", "a1", "f6"], "P0 antes; no P2 o prazo mais perto vem primeiro; bloqueados, ocultos e em andamento ficam de fora")
        self.assertNotIn("d4", ids, "bloqueado por cartão ainda aberto")
        self.assertNotIn("e5", ids, "bloqueio em texto livre só sai quando alguém o limpa")

    def test_ready_pela_linha_de_comando_do_quadro(self):
        a = SimpleNamespace(board_cmd="ready", project="proj_q", limit=0, json=True, project_atual="proj_q")
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.board.cmd(a, self.c)
        d = json.loads(buf.getvalue())
        self.assertTrue(all(k["status"] == "a-fazer" for k in d["cartoes"]))


class ReconcileConvergeTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="reconv-")
        os.environ["HOME"] = cls.home
        os.environ["SECONDBRAIN_XMEM_DB"] = os.path.join(cls.home, "xmem.db")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "pend", "reconcile"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.rec = importlib.import_module("reconcile")
        cls.proj = os.path.join(cls.home, "dev/proj_r")
        cls.vault = cls.proj + "/ProjRSecondBrain"
        write(cls.vault + "/_secondbrain.md", MANIFESTO)
        write(cls.vault + f"/devtrack/{dia(20)} - Sessão.md",
              f"---\ntipo: devtrack\ndata: {dia(20)}\n---\n\n# Sessão\n\n## Status\n\n"
              "- [ ] Corrigir cálculo do frete internacional em `frete.py`\n"
              "- [ ] Documentar o endpoint de pedidos, responsavel Ana\n")
        repo = cls.proj + "/codigo"
        os.makedirs(repo)
        git(repo, "init", "-q")
        write(repo + "/frete.py", "x = 1\n")
        git(repo, "add", "-A")
        git(repo, "commit", "-q", "-m", "Corrige cálculo do frete internacional", GIT_AUTHOR_DATE=dia(5) + "T12:00:00", GIT_COMMITTER_DATE=dia(5) + "T12:00:00")
        cls.c = cls.xmem.index(quiet=True)

    @classmethod
    def tearDownClass(cls):
        cls.c.close()
        shutil.rmtree(cls.home, ignore_errors=True)

    def test_commit_que_bate_no_assunto_e_no_arquivo_converge(self):
        repos = [{"caminho": self.proj + "/codigo", "papel": "ativo", "valido": True, "declarado": True}]
        props, _ = self.rec.propor(self.c, "proj_r", repos)
        p = next(x for x in props if "frete" in x["titulo"])
        self.assertTrue(p["convergem"])
        self.assertIn(p["nivel"], "AB", "o nível não é promovido além do que o texto prova")
        tipos = {e["tipo"] for e in p["evidencias"]}
        self.assertTrue(any("arquivo" in t for t in tipos) or any("commit" in t for t in tipos))
        outra = [x for x in props if "endpoint" in x["titulo"]]
        self.assertFalse(outra and outra[0]["convergem"])

    def test_aplicar_continua_so_no_nivel_a(self):
        src = open(os.path.join(SCRIPTS, "reconcile.py"), encoding="utf-8").read()
        self.assertIn('if a.aplicar != "A":', src)


if __name__ == "__main__":
    unittest.main()
