"""Melhorias da busca e do log de uso: contexto no FTS, prefixo em português, consultas múltiplas, log com `n`, avaliação com intervalo.

Rodar: python3 -I -m unittest discover -s tests -p 'test_*.py'
"""
import importlib
import io
import json
import os
import shutil
import sys
import tempfile
import time
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
MANIFESTO = "---\nschema: 2\nsensibilidade: normal\nbackup: true\nmodulos: [devtrack, decisoes]\npapeis:\n  devtrack: devtrack/\n  decisoes: decisions/\n  estado: ESTADO.md\n---\n\n# m\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w", encoding="utf-8").write(text)


class PuroTest(unittest.TestCase):
    """Funções sem banco."""

    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, SCRIPTS)
        sys.modules.pop("xmem", None)
        cls.xmem = importlib.import_module("xmem")

    def test_reduz_plural(self):
        r = self.xmem.reduz_plural
        self.assertEqual(r("decisoes"), "decisao")
        self.assertEqual(r("mulheres"), "mulher")
        self.assertEqual(r("animais"), "animal")
        self.assertEqual(r("casas"), "casa")
        for w in ("pais", "lapis", "status", "acesso", "cache", "sql"):
            self.assertEqual(r(w), w, f"{w} fica como está")

    def test_fts_query_usa_prefixo_nas_palavras_longas_e_exato_nos_identificadores(self):
        q = self.xmem.fts_query("autenticar usuários e max_retries")
        self.assertIn('"autenti"*', q)
        self.assertIn('"usuar"*', q)
        self.assertIn('"max_retries"', q)
        self.assertNotIn('"e"', q, "palavra vazia fica de fora")
        self.assertEqual(self.xmem.fts_query("a o de"), "")
        self.assertEqual(self.xmem.fts_query(""), "")

    def test_fts_query_nao_deixa_aspas_nem_operadores_passarem(self):
        q = self.xmem.fts_query('foo" OR bar* NEAR(x) -y')
        self.assertNotIn("NEAR", q.replace('"', ""), "operador do FTS não vira operador")
        for t in q.split(" OR "):
            self.assertRegex(t, r'^"[a-z0-9_]+"\*?$')

    def test_fts_ctx(self):
        self.assertEqual(self.xmem.fts_ctx("Título", "proj", "decisao"), "Título proj decisao")
        self.assertEqual(self.xmem.fts_ctx("Título", "", None), "Título")


class BuscaTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="melhor-home-")
        os.environ["HOME"] = cls.home
        os.environ["SECONDBRAIN_XMEM_DB"] = os.path.join(cls.home, "x.db")
        os.environ["SECONDBRAIN_USO"] = os.path.join(cls.home, "uso.jsonl")
        os.environ.pop("SECONDBRAIN_SEM_USO", None)
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        v = os.path.join(cls.home, "dev/loja/LojaSecondBrain")
        write(v + "/_secondbrain.md", MANIFESTO)
        write(v + "/decisions/001 - Autenticação por token.md",
              "---\ntipo: decisao\ndata: 2026-02-01\nstatus: aceita\n---\n\n# 001 — Autenticação por token\n\n## Contexto\n\nO login do painel usa token de curta duração com renovação silenciosa.\n")
        write(v + "/decisions/002 - Cache em memória.md",
              "---\ntipo: decisao\ndata: 2026-03-02\nstatus: aceita\n---\n\n# 002 — Cache em memória\n\n## Contexto\n\nGuardamos o resultado das consultas pesadas dentro do processo, com expiração curta de dez minutos.\n")
        write(v + "/decisions/003 - Zebrafish.md",
              "---\ntipo: decisao\ndata: 2026-04-02\nstatus: aceita\n---\n\n# 003 — Zebrafish\n\n## Contexto\n\nTexto genérico sobre filas e tempo de espera dos pedidos, sem a palavra do título.\n")
        write(v + "/devtrack/2026-05-01 - Sessão.md", "---\ntipo: devtrack\ndata: 2026-05-01\n---\n\n# 2026-05-01 — Sessão\n\n## O que foi feito\n\nAjustes diversos na tela de pedidos e revisão do carrinho.\n")
        cls.c = cls.xmem.index(quiet=True)

    @classmethod
    def tearDownClass(cls):
        cls.c.close()
        os.environ.pop("SECONDBRAIN_USO", None)
        shutil.rmtree(cls.home, ignore_errors=True)

    def fts(self, consulta):
        return [r[0] for r in self.c.execute("select rowid from chunks_fts where chunks_fts match ?", (consulta,))]

    def test_prefixo_acha_a_flexao(self):
        achou = self.fts(self.xmem.fts_query("autenticar"))
        self.assertTrue(achou, "autenticar casa autenticação")
        self.assertFalse(self.fts('"autenticar"'), "a busca exata de antes não achava")

    def test_plural_acha_o_singular(self):
        self.assertTrue(self.fts(self.xmem.fts_query("decisões de cache")))
        self.assertTrue(self.fts(self.xmem.fts_query("consultas pesadas")))

    def test_titulo_entra_no_fts_como_contexto(self):
        """A palavra só existe no título da nota: o FTS a acha pela coluna de contexto."""
        self.assertTrue(self.fts('"zebrafish"'))
        self.assertTrue(self.fts('ctx:"loja"'), "o projeto também é contexto")
        self.assertTrue(self.fts('ctx:"decisao"'), "e o tipo")

    def test_hybrid_devolve_a_cobertura(self):
        hits = self.xmem.hybrid(self.c, "cache em memória", k=3)
        self.assertTrue(hits and "cover" in hits[0])
        self.assertIn("Cache em memória", hits[0]["row"]["title"])

    def test_uma_consulta_so_e_a_busca_de_sempre(self):
        a = [h["row"]["id"] for h in self.xmem.hybrid(self.c, "cache em memória", k=5)]
        b = [h["row"]["id"] for h in self.xmem.hybrid_multi(self.c, ["cache em memória"], k=5)]
        self.assertEqual(a, b)
        self.assertEqual(self.xmem.hybrid_multi(self.c, [], k=5), [])
        self.assertEqual(self.xmem.hybrid_multi(self.c, ["", "  "], k=5), [])

    def test_reformulacao_resgata_o_que_a_primeira_consulta_nao_acha(self):
        ruim = "memoizacao funcional"
        self.assertFalse([h for h in self.xmem.hybrid(self.c, ruim, k=3) if "Cache" in h["row"]["title"]])
        multi = self.xmem.hybrid_multi(self.c, [ruim, "cache em memória expiração"], k=3)
        self.assertTrue(multi and "Cache em memória" in multi[0]["row"]["title"])
        self.assertEqual(multi[0]["query"], "cache em memória expiração", "diz qual formulação achou")

    def test_cmd_search_com_tambem_e_log_com_n(self):
        os.environ.pop("SECONDBRAIN_SEM_USO", None)
        try:
            os.remove(self.xmem.USO_PATH)
        except OSError:
            pass
        a = SimpleNamespace(query="memoizacao funcional", tambem=["cache em memória expiração"], limit=3, project=None, project_atual="loja",
                            exclude_project=None, kind=None, tipo=None, since=None, all=False, json=True, full=False, todos_projetos=False)
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_search(a, self.c)
        self.assertIn("Cache em memória", buf.getvalue())
        reg = json.loads(open(self.xmem.USO_PATH, encoding="utf-8").read().splitlines()[0])
        self.assertEqual(reg["n"], len(reg["ids"]))
        self.assertNotIn("zero", reg)
        self.assertIn("topo", reg)
        self.assertNotIn("memoizacao", json.dumps(reg), "nunca a consulta")

    def test_busca_vazia_e_registrada_como_zero(self):
        os.environ.pop("SECONDBRAIN_SEM_USO", None)
        try:
            os.remove(self.xmem.USO_PATH)
        except OSError:
            pass
        a = SimpleNamespace(query="xylofone zeppelin", limit=3, project=None, project_atual="loja", exclude_project=None, kind=None, tipo=None,
                            since=None, all=False, json=True, full=False, todos_projetos=False)
        with redirect_stdout(io.StringIO()):
            self.xmem.cmd_search(a, self.c)
        reg = json.loads(open(self.xmem.USO_PATH, encoding="utf-8").read().splitlines()[0])
        self.assertEqual((reg["n"], reg["zero"], reg["ids"]), (0, True, []))
        self.assertNotIn("topo", reg)

    def test_uso_resumo_conta_vazias_e_respeita_a_carencia(self):
        try:
            os.remove(self.xmem.USO_PATH)
        except OSError:
            pass
        self.assertIsNone(self.xmem.uso_resumo(self.c), "sem log, sem resumo")
        self.xmem.registrar_uso("search", "loja", [1, 2], 0.5)
        self.xmem.registrar_uso("recall", "loja", [])
        with open(self.xmem.USO_PATH, "a", encoding="utf-8") as fh:        # registro antigo, sem `n`: o tamanho de ids diz o mesmo
            fh.write(json.dumps({"t": "2026-01-01T10:00:00", "cmd": "search", "proj": "loja", "ids": []}) + "\n")
        self.xmem.registrar_uso("hook", "loja", [])           # hook vazio não é busca
        d = self.xmem.uso_resumo(self.c)
        self.assertEqual((d["registros"], d["buscas"], d["buscas_vazias"], d["pct_vazias"]), (4, 3, 2, 67))
        # as notas do teste são de agora: dentro da carência, nenhuma conta como "nunca voltou"
        self.assertEqual(d["ativas"], 0)
        velho = self.xmem.uso_resumo(self.c, carencia_dias=-1)
        self.assertGreater(velho["ativas"], 0)
        self.assertLessEqual(velho["nunca_voltaram"], velho["ativas"])
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_uso(SimpleNamespace(), self.c)
        self.assertIn("buscas (search/recall) que voltaram vazias: 2 de 3", buf.getvalue())

    def test_insights_traz_o_recall(self):
        self.xmem.registrar_uso("search", "loja", [])
        d = self.xmem.insights_data(self.c)
        self.assertIn("recall", d)
        self.assertGreaterEqual(d["recall"]["buscas"], 1)
        self.assertGreaterEqual(d["recall"]["buscas_vazias"], 1)
        json.dumps(d)


class AvaliacaoTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, SCRIPTS)
        sys.path.insert(0, HERE)
        sys.modules.pop("eval_xmem", None)
        cls.ev = importlib.import_module("eval_xmem")

    @staticmethod
    def hit(rel, projeto="p", cover=1.0):
        return {"row": {"rel": rel, "project": projeto}, "cover": cover}

    def test_wilson(self):
        lo, hi = self.ev.wilson(29, 30)
        self.assertAlmostEqual(lo, 0.833, places=2)
        self.assertAlmostEqual(hi, 0.994, places=2)
        self.assertEqual(self.ev.wilson(0, 0), (0.0, 1.0))
        lo, hi = self.ev.wilson(50, 50)
        self.assertEqual(hi, 1.0)
        self.assertGreater(lo, 0.9)
        self.assertLess(self.ev.wilson(14, 14)[0], self.ev.wilson(50, 50)[0], "menos casos, intervalo mais largo")

    def test_caso_acha(self):
        res = [self.hit("decisions/009 - Outra.md"), self.hit("decisions/001 - Cache.md")]
        ok, pos, tipo = self.ev.avaliar(("q", "cache", None, "d"), res)
        self.assertEqual((ok, pos, tipo), (True, 2, "acha"))
        ok, pos, _ = self.ev.avaliar(("q", "inexistente", None, "d"), res)
        self.assertEqual((ok, pos), (False, None))

    def test_caso_atual_exige_a_nova_e_a_ausencia_da_superada(self):
        nova, velha = self.hit("decisions/002 - Memória.md"), self.hit("decisions/001 - Redis.md")
        caso = ("q", "002", None, "d", "atual", "001")
        self.assertTrue(self.ev.avaliar(caso, [nova])[0])
        self.assertFalse(self.ev.avaliar(caso, [velha, nova])[0], "a superada no top 3 reprova")
        self.assertFalse(self.ev.avaliar(caso, [velha])[0], "sem a nova também reprova")

    def test_caso_nenhuma_e_abstencao(self):
        self.assertTrue(self.ev.avaliar(("q", "", None, "d", "nenhuma"), [])[0])
        self.assertTrue(self.ev.avaliar(("q", "", None, "d", "nenhuma"), [self.hit("x.md", cover=0.2)])[0])
        self.assertFalse(self.ev.avaliar(("q", "", None, "d", "nenhuma"), [self.hit("x.md", cover=0.9)])[0])

    def test_exemplo_publico_e_valido_e_ficticio(self):
        casos = json.load(open(os.path.join(HERE, "eval_local.example.json"), encoding="utf-8"))
        self.assertTrue({"acha", "atual", "nenhuma"} <= {(c[4] if len(c) > 4 else "acha") for c in casos}, "o exemplo mostra os três tipos")
        for c in casos:
            self.assertGreaterEqual(len(c), 4)


if __name__ == "__main__":
    unittest.main()
