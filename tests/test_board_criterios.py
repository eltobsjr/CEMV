"""O quadro lê a tabela de critérios das specs (derivado, sem escrever caixa) e mostra "reconferir" como cartão derivado."""
import importlib
import os
import shutil
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def ler(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def manifest(sens="normal"):
    return (f"---\nschema: 2\nsensibilidade: {sens}\nbackup: true\nmodulos: [features]\npapeis:\n  features: features/\n---\n\n# m\n")


SPEC = """---
tipo: feature
data: 2026-11-20
status: em andamento
resumo: busca de produtos
---

# 001 — Busca de produtos

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | A busca acha por nome | `python3 checa.py` | 🔲 Pendente |
| CA02 | A busca ignora acento | `python3 -c 'print(1)'` | 🔄 Em progresso |
| CA03 | A lista pagina de 20 em 20 | abrir a tela e rolar | ✅ Concluído |
| CA04 | Busca por voz | `false` | ❌ Descartado |
| CA05 | Ordena por preço | `python3 -c 'print(2)'` | ✅ Concluído |
"""


class BoardCriteriosTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="board-crit-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB")}
        os.environ["HOME"] = cls.home
        os.environ["SECONDBRAIN_XMEM_DB"] = os.path.join(cls.home, "xmem.db")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "specs"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.board = importlib.import_module("board")
        cls.specs = importlib.import_module("specs")
        cls.proj = os.path.join(cls.home, "dev/app-loja")
        cls.v = os.path.join(cls.proj, "AppLojaSecondBrain")
        write(cls.v + "/_secondbrain.md", manifest())
        cls.spec = cls.v + "/features/001 - Busca de produtos.md"
        write(cls.spec, SPEC)
        write(cls.proj + "/checa.py", "print('ok')\n")
        cls.s = os.path.join(cls.home, "dev/app-segredo/AppSegredoSecondBrain")
        write(cls.s + "/_secondbrain.md", manifest(sens="alta"))
        write(cls.s + "/features/001 - Cofre.md", SPEC.replace("Busca de produtos", "Cofre"))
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

    def criterios(self, project="app-loja", current=None):
        return {k["origem"].get("ca"): k for k in self.board.build(self.c, project, current, ocultos=True) if k["tipo"] == "criterio-spec"}

    def test_criterios_viram_cartoes_derivados_nas_colunas_certas(self):
        k = self.criterios()
        self.assertEqual(k["CA01"]["status"], "a-fazer")
        self.assertEqual(k["CA02"]["status"], "fazendo")
        self.assertEqual(k["CA03"]["status"], "feito", "passo manual confirmado por pessoa")
        self.assertEqual(k["CA04"]["status"], "descartado")
        self.assertEqual(k["CA05"]["status"], "feito")
        self.assertIn("sem-prova", k["CA05"]["etiquetas"], "✅ sem prova registrada é avisado, não escondido")
        self.assertEqual(k["CA01"]["modo"], "derivado")
        self.assertEqual(k["CA01"]["origem"]["nota"], "features/001 - Busca de produtos.md")

    def test_ler_criterios_nao_escreve_caixa_nem_quadro(self):
        antes = ler(self.spec)
        self.board.build(self.c, "app-loja", ocultos=True)
        self.assertEqual(ler(self.spec), antes)
        self.assertNotIn("- [ ]", ler(self.spec))
        self.assertFalse(os.path.exists(self.v + "/quadro.md"))

    def test_reconferir_vira_cartao_derivado_em_revisao(self):
        self.specs.aprovar(self.v, "python3 checa.py")
        r = self.specs.verificar(self.v, self.spec, ca="CA01")
        self.assertEqual(r[0]["resultado"], "passou")
        k = self.criterios()["CA01"]
        self.assertEqual(k["status"], "feito")
        self.assertTrue(k["verificado"])
        write(self.proj + "/checa.py", "print('ok, mas mudou')\n")
        k = self.criterios()["CA01"]
        self.assertEqual(k["status"], "revisao")
        self.assertIn("reconferir", k["etiquetas"])
        self.assertIn("reconferir", self.board.fmt_card(k))
        write(self.spec, SPEC)                       # devolve o estado para os outros testes
        write(self.proj + "/checa.py", "print('ok')\n")

    def test_privacidade_de_vault_sensivel_vale_para_criterio(self):
        k = self.criterios("app-segredo", current="app-loja")
        self.assertTrue(k, "o cartão existe")
        self.assertTrue(all(x["titulo"] == "(item de vault restrito)" for x in k.values()))


if __name__ == "__main__":
    unittest.main()
