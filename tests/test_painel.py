"""`xmem.py painel`: o trabalho mecânico de /context, /resume, /standup e /audit num comando de saída curta."""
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


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


class PainelTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="painel-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB", "SECONDBRAIN_SEM_USO")}
        os.environ.update(HOME=cls.home, SECONDBRAIN_XMEM_DB=os.path.join(cls.home, "xmem.db"), SECONDBRAIN_SEM_USO="1")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "specs", "painel"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.painel = importlib.import_module("painel")
        cls.proj = os.path.join(cls.home, "dev/app-loja")
        cls.v = os.path.join(cls.proj, "AppLojaSecondBrain")
        ontem = (date.today() - timedelta(days=1)).isoformat()
        write(cls.v + "/_secondbrain.md", "---\nschema: 2\nmodulos: [devtrack, features]\npapeis:\n  devtrack: devtrack/\n  features: features/\n  estado: ESTADO.md\n---\n")
        write(cls.v + "/ESTADO.md", f"---\ntipo: estado\natualizado: {ontem}\n---\n\n# Estado\n\n## Agora\nCarrinho quase pronto.\n\n## Próximo passo\n1. Fechar o frete\n")
        write(cls.v + f"/devtrack/{ontem} - Carrinho.md", f"---\ntipo: devtrack\ndata: {ontem}\n---\n\n# Carrinho\n\n- [ ] Fechar o cálculo do frete\n- [x] Somar itens\n")
        write(cls.v + "/features/001 - Carrinho.md", "# 001 — Carrinho\n\n| # | Critério | Verificação | Status |\n|---|---|---|---|\n"
                                                     "| CA01 | Soma os itens | `true` | 🔲 Pendente |\n")
        subprocess.run(["git", "init", "-q", cls.proj], check=True)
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

    def test_dados_do_painel(self):
        d = self.painel.painel(self.c, "app-loja", cwd=self.proj)
        self.assertEqual(d["projeto"], "app-loja")
        self.assertIn("Fechar o frete", d["estado"]["proximo_passo"])
        self.assertEqual(d["devtrack"]["titulo"], "Carrinho")
        self.assertGreaterEqual(d["quadro"]["colunas"]["a-fazer"], 2, "a caixa do devtrack e o critério da spec")
        self.assertEqual(d["specs"]["pendente"], 1)
        self.assertIn("alterados", d["git"])

    def test_texto_curto(self):
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.painel.cmd(SimpleNamespace(project="app-loja", json=False, cwd=self.proj), self.c)
        out = buf.getvalue()
        self.assertIn("Próximo passo", out)
        self.assertLessEqual(len(out.splitlines()), 25)
        self.assertLessEqual(len(out), 2000)

    def test_cli_json(self):
        xm = os.path.join(SCRIPTS, "xmem.py")
        r = subprocess.run([sys.executable, "-I", xm, "painel", "app-loja", "--json"], env=dict(os.environ), capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout)["projeto"], "app-loja")


if __name__ == "__main__":
    unittest.main()
