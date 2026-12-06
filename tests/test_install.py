"""install-tools.sh e a conferência `--check` (P1-3), num HOME isolado."""
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
INSTALL = os.path.join(HERE, "..", "scripts", "install-tools.sh")


class InstallTest(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="install-")
        self.env = dict(os.environ, HOME=self.home)
        self.sb = os.path.join(self.home, ".local/share/secondbrain/bin")

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def run_(self, *args):
        return subprocess.run(["bash", INSTALL, *args], env=self.env, capture_output=True, text=True, timeout=60)

    def test_check_acusa_falta_instala_e_acusa_defasagem(self):
        r = self.run_("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("falta:", r.stdout)
        self.assertEqual(self.run_().returncode, 0)
        self.assertEqual(self.run_("--check").returncode, 0, self.run_("--check").stdout)
        with open(os.path.join(self.sb, "xmem.py"), "a") as fh:
            fh.write("\n# versão antiga\n")
        r = self.run_("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("defasado:   xmem.py", r.stdout)

    def test_todo_script_esta_na_lista_e_e_instalado(self):
        """Script novo em scripts/ que não entra em FILES fica fora de ~/.local/share/secondbrain/bin e as skills não o acham."""
        import re
        texto = open(INSTALL, encoding="utf-8").read()
        lista = set(re.search(r'^FILES="([^"]+)"', texto, re.M).group(1).split())
        pasta = os.path.dirname(INSTALL)
        scripts = {f for f in os.listdir(pasta) if f.endswith((".py", ".sh")) and f != "install-tools.sh"}
        self.assertEqual(scripts - lista, set(), "scripts fora da lista FILES do instalador")
        self.assertEqual(self.run_().returncode, 0)
        for f in sorted(scripts):
            self.assertTrue(os.path.isfile(os.path.join(self.sb, f)), f)
        os.remove(os.path.join(self.sb, "orcamento.py"))
        r = self.run_("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("falta:      orcamento.py", r.stdout)

    def test_modelos_instalados_e_conferidos(self):
        self.assertEqual(self.run_().returncode, 0)
        r = subprocess.run(["python3", "-I", os.path.join(self.sb, "modelos.py"), "listar"], env=self.env, capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("doc/runbook", r.stdout)
        os.remove(os.path.join(self.sb, "modelos", "doc", "runbook.md"))
        r = self.run_("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("defasado:   modelos/", r.stdout)

    def test_instalar_grava_a_versao(self):
        self.run_()
        self.assertTrue(open(os.path.join(self.sb, "VERSION")).read().strip())


if __name__ == "__main__":
    unittest.main()
