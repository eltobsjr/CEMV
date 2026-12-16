"""backup.sh com ponto de montagem que tem espaço no nome (P1-3). Usa uma pasta comum no lugar do HD e um HOME isolado."""
from pathlib import Path
import hashlib
import re
import os
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "..", "scripts", "backup.sh")


@unittest.skipUnless(shutil.which("rsync") and shutil.which("bash"), "precisa de rsync e bash")
class BackupTest(unittest.TestCase):
    def setUp(self):
        self.base = tempfile.mkdtemp(prefix="backup-")
        self.home = os.path.join(self.base, "home")
        self.hd = os.path.join(self.base, "HD externo")          # espaço no nome
        os.makedirs(self.hd)
        v = os.path.join(self.home, "dev/proj_a/ASecondBrain")
        os.makedirs(v)
        with open(os.path.join(v, "_secondbrain.md"), "w") as fh:
            fh.write("---\nschema: 2\n---\n")
        with open(os.path.join(v, "ESTADO.md"), "w") as fh:
            fh.write("# Estado\n")
        self.env = dict(os.environ, HOME=self.home, XDG_STATE_HOME=os.path.join(self.home, ".state"), SECONDBRAIN_TEST_DRIVE=self.hd)

    def tearDown(self):
        shutil.rmtree(self.base, ignore_errors=True)

    def sb(self, *args):
        return subprocess.run(["bash", SCRIPT, *args], env=self.env, capture_output=True, text=True, timeout=60)

    def test_politica_de_memoria_e_provas(self):
        home = Path(self.home)
        for projeto, permitido in (("loja", True), ("privado", False)):
            raiz = home / "dev" / projeto
            v = raiz / "VaultSecondBrain"
            v.mkdir(parents=True)
            (v / "_secondbrain.md").write_text("---\nbackup: " + str(permitido).lower() + "\n---\n")
            mem = home / ".claude/projects" / re.sub("[^a-zA-Z0-9]", "-", str(raiz)) / "memory"
            mem.mkdir(parents=True)
            (mem / "MEMORY.md").write_text(projeto)
            slug = v.name + "-" + hashlib.sha1(str(v).encode()).hexdigest()[:10]
            for tipo in ("provas", "prevencao"):
                arq = home / ".local/share/cemv" / tipo / (slug + ".json")
                arq.parent.mkdir(parents=True, exist_ok=True)
                arq.write_text(projeto)
        self.assertNotIn(".json", self.sb("sources").stdout)
        self.env["CEMV_BACKUP_PROVAS"] = "1"
        self.assertEqual(self.sb("init", self.hd).returncode, 0)
        self.assertEqual(self.sb("run", "--force").returncode, 0)
        self.assertEqual(self.sb("verify", "--all").returncode, 0)
        atual = Path(self.dest()) / "current"
        for padrao, n in (("MEMORY.md", 1), ("*.json", 2)):
            self.assertEqual([x.read_text() for x in atual.rglob(padrao)], ["loja"] * n)

    def test_copia_para_hd_com_espaco_no_nome(self):
        self.assertEqual(self.sb("init", self.hd).returncode, 0)
        r = self.sb("run", "--force")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        host = subprocess.run(["hostname", "-s"], capture_output=True, text=True).stdout.strip()
        copiado = os.path.join(self.hd, "secondbrain-backup", host, "current", "dev/proj_a/ASecondBrain/ESTADO.md")
        self.assertTrue(os.path.isfile(copiado), "o ESTADO.md foi copiado para o HD com espaço no nome")

    def test_status_mostra_o_hd_com_espaco(self):
        self.sb("init", self.hd)
        r = self.sb("status")
        self.assertIn("HD externo", r.stdout)
        self.assertIn("último em", r.stdout)

    def dest(self):
        host = subprocess.run(["hostname", "-s"], capture_output=True, text=True).stdout.strip()
        return os.path.join(self.hd, "secondbrain-backup", host)

    def test_manifesto_verify_e_restore_test(self):
        self.sb("init", self.hd)
        self.assertEqual(self.sb("run", "--force").returncode, 0)
        man = os.path.join(self.dest(), "MANIFEST.sha256")
        self.assertTrue(os.path.isfile(man), "o backup gera o manifesto")
        self.assertIn("ESTADO.md", Path(man).read_text(encoding="utf-8"))
        r = self.sb("verify", "--all")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("ok", r.stdout)
        r = self.sb("restore-test")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("restaurado", r.stdout)

    def test_verify_acusa_arquivo_corrompido_no_hd(self):
        self.sb("init", self.hd)
        self.sb("run", "--force")
        for raiz, _, arqs in os.walk(os.path.join(self.dest(), "current")):          # todos: o restore-test sorteia um
            for nome in arqs:
                with open(os.path.join(raiz, nome), "a", encoding="utf-8") as fh:
                    fh.write("corrompido\n")
        r = self.sb("verify", "--all")
        self.assertEqual(r.returncode, 1, r.stdout)
        self.assertIn("ERRO", r.stdout)
        r = self.sb("restore-test")
        self.assertIn("ERRO", r.stdout)

    def test_avisa_do_arquivo_grande_que_ficou_de_fora(self):
        self.env["SECONDBRAIN_BACKUP_MAX_SIZE"] = "1M"
        with open(os.path.join(self.home, "dev/proj_a/ASecondBrain/grande.bin"), "wb") as fh:
            fh.write(b"0" * (2 * 1024 * 1024))
        self.sb("init", self.hd)
        r = self.sb("run", "--force")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("AVISO: 1 arquivo(s) acima de 1M", r.stdout + r.stderr)
        self.assertFalse(os.path.exists(os.path.join(self.dest(), "current", "dev/proj_a/ASecondBrain/grande.bin")))

    def test_verify_sem_manifesto_avisa(self):
        self.sb("init", self.hd)
        r = self.sb("verify")
        self.assertEqual(r.returncode, 1)
        self.assertIn("sem MANIFEST", r.stdout)


if __name__ == "__main__":
    unittest.main()
