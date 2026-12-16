"""Atualização e reversão da distribuição Linux em HOME descartável."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = os.environ.get("CEMV_TEST_BIN")


@unittest.skipUnless(BIN, "defina CEMV_TEST_BIN")
class Distribuicao(unittest.TestCase):
    def test_reversao(self):
        with tempfile.TemporaryDirectory(prefix="versao anterior ") as tmp:
            home = Path(tmp)
            base = home / ".local/share/cemv"
            exe = base / "bin/cemv"
            exe.parent.mkdir(parents=True)
            exe.write_text("#!/bin/sh\necho anterior\n")
            exe.chmod(0o755)
            versao = exe.with_name("VERSION")
            versao.write_text("0.10.2")
            dados = base / "aprovacoes.json"
            dados.write_text("{}")
            env = dict(HOME=tmp, PATH="/usr/bin:/bin", CEMV_BIN=str(Path(BIN).resolve()), CEMV_APP="1")

            def instalar(*args, falha=False):
                r = subprocess.run(["bash", ROOT / "scripts/install-tools.sh", *args],
                                   env=env, text=True, capture_output=True, cwd=home)
                self.assertEqual(r.returncode == 0, not falha, r.stdout + r.stderr)

            instalar()
            instalar("--check")
            atalho = base.parent / "applications/io.github.eltobsjr.CEMV.desktop"
            self.assertIn(f'Exec="{exe}"', atalho.read_text())
            if shutil.which("desktop-file-validate"):
                subprocess.run(["desktop-file-validate", atalho], check=True)
            copia, = (base / "backups").glob("versao.*")
            arquivo = copia / "cemv/bin/VERSION"
            arquivo.write_text("alterado")
            instalar("--reverter", copia, falha=True)
            instalar("--check")
            arquivo.write_text("0.10.2")
            instalar("--reverter", copia)
            self.assertEqual(versao.read_text(), "0.10.2")
            self.assertEqual(subprocess.check_output([exe], env=env).strip(), b"anterior")
            self.assertFalse(atalho.exists())
            self.assertEqual(dados.read_text(), "{}")
            instalar()
            instalar("--check")
