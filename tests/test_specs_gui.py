"""Lógica da página Specs e da tela Início (sem janela): dados, mensagens, aprovação com o texto exato e execução em thread."""
import importlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
GUI = os.path.join(HERE, "..", "gui")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


SPEC = """# 004 — Cupom

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | Aplica o desconto | `python3 checa.py` | 🔲 Pendente |
| CA02 | Mostra o cupom na tela | abrir a tela do carrinho | 🔲 Pendente |
| CA03 | Publica a versão | `npm publish` | 🔲 Pendente |
"""


class SpecsGuiTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="specs-gui-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB", "SECONDBRAIN_SEM_USO")}
        os.environ.update(HOME=cls.home, SECONDBRAIN_XMEM_DB=os.path.join(cls.home, "xmem.db"), SECONDBRAIN_SEM_USO="1")
        for p in (SCRIPTS, GUI):
            sys.path.insert(0, p)
        for m in ("xmem", "_vault", "board", "specs", "painel", "specs_page", "inicio_page"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.specs = importlib.import_module("specs")
        cls.sp = importlib.import_module("specs_page")
        cls.ini = importlib.import_module("inicio_page")
        cls.proj = os.path.join(cls.home, "dev/app-loja")
        cls.v = os.path.join(cls.proj, "AppLojaSecondBrain")
        write(cls.v + "/_secondbrain.md", "---\nschema: 2\nmodulos: [features]\npapeis:\n  features: features/\n  estado: ESTADO.md\n---\n")
        write(cls.v + "/ESTADO.md", "---\ntipo: estado\natualizado: 2026-12-01\n---\n\n# Estado\n\n## Próximo passo\nTerminar o cupom\n")
        cls.spec = cls.v + "/features/004 - Cupom.md"
        write(cls.spec, SPEC)
        write(cls.proj + "/checa.py", "print('linha 1')\nprint('linha 2')\n")
        cls.c = cls.xmem.index(quiet=True)

    @classmethod
    def tearDownClass(cls):
        cls.c.close()
        for k, v in cls._env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        shutil.rmtree(cls.home, ignore_errors=True)

    def test_payload_traz_criterios_situacao_e_aprovacao(self):
        d = self.sp.payload(self.c, "app-loja")
        s = d["specs"][0]
        self.assertEqual(s["rel"], "features/004 - Cupom.md")
        cas = {x["ca"]: x for x in s["criterios"]}
        self.assertEqual(cas["CA01"]["situacao"], "pendente")
        self.assertTrue(cas["CA01"]["aprovacao"])
        self.assertEqual(cas["CA02"]["tipo"], "manual")
        self.assertEqual(d["reconferir"], [])

    def test_pendencias_de_aprovacao_mostram_o_texto_exato(self):
        pend = self.sp.pendencias_aprovacao(self.v, self.spec)
        por = {p["ca"]: p for p in pend}
        self.assertEqual(por["CA01"]["comando"], "python3 checa.py")
        self.assertTrue(por["CA01"]["pode_guardar"])
        self.assertFalse(por["CA03"]["pode_guardar"], "comando que altera estado nunca fica aprovado")
        self.assertNotIn("CA02", por, "passo manual não pede aprovação: não roda")
        texto = self.sp.texto_dialogo(pend)
        self.assertIn("python3 checa.py", texto)
        self.assertIn("npm publish", texto)

    def test_mensagens_validadas(self):
        ok = {"op": "verificar", "project": "app-loja", "rel": "features/004 - Cupom.md"}
        self.assertEqual(self.sp.validar_msg(self.c, ok), "")
        self.assertTrue(self.sp.validar_msg(self.c, {"op": "apagar"}))
        self.assertTrue(self.sp.validar_msg(self.c, dict(ok, rel="../../etc/passwd")))
        self.assertTrue(self.sp.validar_msg(self.c, dict(ok, project="outro")))
        self.assertTrue(self.sp.validar_msg(self.c, dict(ok, rel="features/nao-existe.md")))

    def test_execucao_em_thread_com_saida_ao_vivo_e_sem_rodar_o_nao_aprovado(self):
        linhas, fim = [], threading.Event()
        res = {}

        def acabou(r):
            res["r"] = r
            fim.set()
        ex = self.sp.Execucao(self.v, self.spec, agendar=lambda f, *a: f(*a), ao_linha=lambda ca, ln: linhas.append((ca, ln)), ao_fim=acabou)
        ex.iniciar()
        self.assertTrue(fim.wait(30))
        por = {r["ca"]: r["resultado"] for r in res["r"]}
        self.assertEqual(por["CA01"], "aguarda-aprovacao")
        self.assertEqual(por["CA03"], "aguarda-aprovacao")
        self.assertEqual(linhas, [])
        self.specs.aprovar(self.v, "python3 checa.py")
        fim.clear()
        ex = self.sp.Execucao(self.v, self.spec, ca="CA01", agendar=lambda f, *a: f(*a), ao_linha=lambda ca, ln: linhas.append((ca, ln)), ao_fim=acabou)
        ex.iniciar()
        self.assertTrue(fim.wait(30))
        self.assertEqual(res["r"][0]["resultado"], "passou")
        self.assertIn(("CA01", "linha 2"), linhas)
        write(self.spec, SPEC)
        self.specs.revogar(self.v, "python3 checa.py")

    def test_inicio_diz_onde_estou_e_o_que_fazer(self):
        d = self.ini.dados(self.c, "app-loja")
        self.assertEqual(d["projeto"], "app-loja")
        self.assertIn("Terminar o cupom", " ".join(d["onde"]))
        self.assertTrue(d["agora"]["texto"])

    def test_proxima_acao_prioriza_reconferir(self):
        base = {"estado": {"proximo_passo": "Fazer X"}, "quadro": {"prontos": [{"id": "c1", "titulo": "Tarefa pronta"}], "fazendo": []},
                "specs": {"reconferir_lista": []}}
        self.assertEqual(self.ini.proxima_acao(base)["texto"], "Fazer X")
        self.assertEqual(self.ini.proxima_acao(dict(base, specs={"reconferir_lista": ["004 CA01"]}))["pagina"], "specs")
        self.assertEqual(self.ini.proxima_acao(dict(base, estado={}))["texto"], "Tarefa pronta")

    def test_js_das_paginas_e_valido(self):
        node = shutil.which("node") or shutil.which("nodejs")
        if not node:
            self.skipTest("node ausente")
        for html_ in (self.sp.SPECS_HTML.replace("{{DATA}}", json.dumps(self.sp.payload(self.c, "app-loja"))),
                      self.ini.INICIO_HTML.replace("{{DATA}}", json.dumps(self.ini.dados(self.c, "app-loja")))):
            js = html_.replace("{{THEME}}", "").split("<script>")[1].split("</script>")[0]
            with tempfile.NamedTemporaryFile("w", suffix=".js", delete=False) as f:
                f.write(js)
            r = subprocess.run([node, "--check", f.name], capture_output=True, text=True)
            os.unlink(f.name)
            self.assertEqual(r.returncode, 0, r.stderr)


class GuiIntegracaoTest(unittest.TestCase):
    def test_janela_registra_as_paginas_novas(self):
        sys.path.insert(0, GUI)
        try:
            import secondbrain_gui as g
        except Exception as e:  # noqa: BLE001
            self.skipTest(f"GTK/WebKit indisponível: {e}")
        import inspect
        src = inspect.getsource(g.Win)
        for marca in ('add_named(self.specs_view, "specs")', 'add_named(self.inicio_view, "inicio")', "sb://specs", "sb://inicio",
                      "def refresh_specs", "def on_specs_msg"):
            self.assertIn(marca, src, marca)
        for antiga in ('"notas"', '"grafo"', '"quadro"', '"insights"'):
            self.assertIn(antiga, src, "as páginas antigas continuam")


if __name__ == "__main__":
    unittest.main()


class QuadroOffGuiTest(unittest.TestCase):
    def test_pagina_do_quadro_some_em_quadro_off(self):
        sys.path.insert(0, GUI)
        try:
            import secondbrain_gui as g
        except Exception as e:  # noqa: BLE001
            self.skipTest(f"GTK/WebKit indisponível: {e}")
        import inspect
        self.assertIn('modo_quadro(self.c, self.project) == "off"', inspect.getsource(g.Win.refresh_board))
