"""Contratos locais. Não invoca sessões de assistentes nem plugins instalados."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = os.environ.get("CEMV_TEST_BIN")


class Integracao(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name)

    def test_referencias_no_plugin_e_via_links(self):
        destino = self.home / ".agents/skills"
        destino.mkdir(parents=True)
        for skill in (ROOT / "skills").glob("*-*"):
            (destino / skill.name).symlink_to(skill)
        for raiz in (ROOT / "skills", destino):
            arquivos = list(raiz.glob("*/SKILL.md"))
            self.assertEqual(len(arquivos), 40)
            for arquivo in arquivos:
                real = arquivo.resolve(strict=True)
                texto = real.read_text()
                if arquivo.parent.name.startswith("secondbrain-"):
                    alvo = arquivo.parent.name.replace("secondbrain-", "cemv-", 1)
                    self.assertIn(f"../{alvo}/SKILL.md", texto)
                for rel in re.findall(r'(?:\.\./)+[\w./-]+\.md', texto):
                    with self.subTest(arquivo=arquivo, rel=rel):
                        caminho = (real.parent / rel).resolve()
                        self.assertTrue(caminho.is_relative_to(ROOT) and caminho.is_file())

    def executar(self, cliente, *args, erro=False):
        p = subprocess.run([Path(BIN).resolve(), "assistente", cliente, *args],
                           cwd=self.home / "dev/loja", capture_output=True, text=True,
                           env=dict(HOME=str(self.home), PATH="/usr/bin:/bin",
                                    CEMV_XMEM_DB=str(self.home / "teste.db"), CEMV_SEM_USO="1"))
        self.assertEqual(p.returncode == 0, not erro, p.stderr)
        return p.stdout

    @unittest.skipUnless(BIN, "defina CEMV_TEST_BIN")
    def test_paridade_e_revogacao(self):
        for projeto in ("loja", "origem"):
            v = self.home / "dev" / projeto / (projeto + "SecondBrain")
            v.mkdir(parents=True)
            politica = v / "_secondbrain.md"
            politica.write_text("---\ncrossmem: completo\n---\n")
        (v / "cupom.md").write_text("# Cupom de desconto\n\ncupom de desconto girassol\n")
        args = ("contexto", "cupom de desconto")
        for nivel in ("completo", "titulos", "nenhum"):
            politica.write_text(f"---\ncrossmem: {nivel}\n---\n")
            base = json.loads(self.executar("neutro", *args))
            md = self.executar("neutro", *args, "--markdown")
            for cliente in ("codex", "claude"):
                atual = self.executar(cliente, *args)
                if cliente == "codex":
                    self.assertEqual(json.loads(atual), base)
                else:
                    self.assertEqual(atual, md)
                self.assertEqual(json.loads(self.executar(cliente, *args, "--json")), base)
                self.assertEqual(self.executar(cliente, *args, "--markdown"), md)
                for formato in (str(base), md):
                    self.assertEqual("girassol" in formato, nivel == "completo", formato)
                for opcao in ("--sem-politica", "--sim"):
                    self.executar(cliente, *args, opcao, erro=True)
