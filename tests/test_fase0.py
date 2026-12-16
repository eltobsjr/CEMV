"""Contratos de distribuição e integração com o binário real em HOME isolado."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
BIN = os.environ.get("CEMV_TEST_BIN")


class Distribuicao(unittest.TestCase):
    def test_skills_e_aliases(self):
        pasta = ROOT / "skills"
        nomes = {d.name.removeprefix("cemv-") for d in pasta.glob("cemv-*")}
        self.assertEqual(len(nomes), 19)
        self.assertEqual(nomes, {d.name.removeprefix("secondbrain-") for d in pasta.glob("secondbrain-*")})
        for nome in sorted(nomes):
            for prefixo in ("cemv-", "secondbrain-"):
                chave = prefixo + nome
                texto = (pasta / chave / "SKILL.md").read_text()
                self.assertIn(f"\nname: {chave}\n", texto)
                self.assertNotIn("xmem.py", texto)
                self.assertNotRegex(texto, r"/bin\}/[a-z_]+\.py")
                if prefixo == "secondbrain-":
                    self.assertIn(f"../cemv-{nome}/SKILL.md", texto)
                    self.assertIn("$ARGUMENTS", texto)

    def test_referencias_e_hooks(self):
        for pasta in ("references", "hooks"):
            for p in (ROOT / pasta).glob("*"):
                if p.is_file():
                    self.assertNotRegex(p.read_text(), r"\bxmem\.py\b|\bcemv-bin\b", p.name)
        for p in (ROOT / "hooks").glob("*.sh"):
            self.assertTrue(os.access(p, os.X_OK))
            subprocess.run(["bash", "-n", p], check=True)


@unittest.skipUnless(BIN, "defina CEMV_TEST_BIN com o binário compilado")
class Integracao(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory(prefix="fase 0 ")
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name)
        self.proj = self.home / "dev" / "loja"
        self.proj.mkdir(parents=True)
        self.env = dict(HOME=tmp.name, PATH=os.environ["PATH"], USER="teste",
                        CEMV_BIN=str(Path(BIN).resolve()), CEMV_SEM_USO="1")
        self.bin = self.home / ".local/share/cemv/bin/cemv"
        self.inst = ROOT / "scripts/install-tools.sh"
        self.exec_cmd("bash", self.inst)
        self.exec_cmd("bash", self.inst, "--check")
        if self.atualizar:
            self.simular_atualizacao()

    atualizar = False

    def exec_cmd(self, *args, entrada="", codigo=0):
        r = subprocess.run(args, env=self.env, cwd=self.proj, capture_output=True,
                           text=True, timeout=30, input=entrada)
        self.assertEqual(r.returncode, codigo, r.stdout + r.stderr)
        return r.stdout

    def simular_atualizacao(self):
        anterior = self.home / ".local/share/secondbrain/bin"
        anterior.mkdir(parents=True)
        (anterior / "xmem.py").write_text("legado")
        self.bin.with_name("VERSION").write_text("anterior")
        self.bin.write_text("binário anterior")
        self.exec_cmd("bash", self.inst, "--check", codigo=1)
        self.exec_cmd("bash", self.inst)
        self.exec_cmd("bash", self.inst, "--check")
        self.assertTrue((anterior / "cemv").samefile(self.bin))
        backup = self.home / ".local/share/cemv/backups"
        self.assertEqual([p.read_text() for p in backup.rglob("xmem.py")], ["legado"])
        self.exec_cmd(anterior / "cemv", "index")

    def test_comandos_das_skills(self):
        ajuda = self.exec_cmd(self.bin, "--help")
        comandos = set()
        for p in (ROOT / "skills").glob("cemv-*/SKILL.md"):
            comandos.update(re.findall(r'/cemv" ([a-z][a-z-]*)', p.read_text()))
        self.assertIn("recall", comandos)
        for comando in sorted(comandos):
            self.assertRegex(ajuda, rf"\b{comando}\b")

    def test_hooks_e_recall(self):
        v = self.proj / "lojaSecondBrain"
        v.mkdir()
        (v / "ESTADO.md").write_text("# Estado\n\n## Agora\n\nSincronizar estoque.\n")
        outro = self.home / "dev/fila/filaSecondBrain"
        outro.mkdir(parents=True)
        (outro / "_secondbrain.md").write_text("---\nschema: 2\ncrossmem: completo\n---\n")
        (outro / "Entrega.md").write_text("# Entrega garantida\n\nRepetir eventos sem duplicar pedidos.")
        hooks = ROOT / "hooks"
        evento = json.dumps({"cwd": str(self.proj), "tool_input": {"file_path": "loja.py"}})
        sess = self.home / ".local/share/cemv/sessoes"
        for ligado in ("false", "true"):
            (v / "_secondbrain.md").write_text(
                f"---\nschema: 2\nhooks: {ligado}\ntdd-hook: {ligado}\npapeis:\n  estado: ESTADO.md\n---\n")
            self.exec_cmd(self.bin, "index")
            inicio = self.exec_cmd(hooks / "session-start.sh")
            edicao = self.exec_cmd(hooks / "post-edit.sh", entrada=evento)
            self.exec_cmd(hooks / "session-end.sh")
            self.assertEqual(bool(list(sess.glob("*.json"))), ligado == "true")
            if ligado == "false":
                self.assertEqual(inicio + edicao, "")
            else:
                for saida, tipo in [(inicio, "SessionStart"), (edicao, "PostToolUse")]:
                    dados = json.loads(saida)["hookSpecificOutput"]
                    self.assertEqual(dados["hookEventName"], tipo)
                    self.assertTrue(dados["additionalContext"])
        self.assertIn("Entrega", self.exec_cmd(self.bin, "recall", "duplicar pedidos"))

    def test_restauracao_integral(self):
        if not shutil.which("rsync"):
            self.skipTest("requer rsync")
        drive = self.home / "HD teste"
        drive.mkdir()
        self.env["CEMV_TEST_DRIVE"] = str(drive)
        backup = self.bin.with_name("backup.sh")
        v = self.proj / "lojaSecondBrain"
        v.mkdir()
        v.chmod(0o750)
        (v / "_secondbrain.md").write_text("---\nschema: 2\ncrossmem: titulos\n---\n")
        nota = v / "Estoque.md"
        nota.write_text("# Estoque\nControle de inventário")
        nota.chmod(0o640)
        self.exec_cmd(backup, "init", drive)
        self.exec_cmd(backup, "run", "--force")
        nota.chmod(0o600)
        self.exec_cmd(backup, "run", "--force")
        self.exec_cmd(backup, "verify", "--all")
        self.exec_cmd(backup, "restore-test")
        base = next((drive / "secondbrain-backup").glob("*/current"))
        novo = self.home / "restaurado"
        novo.mkdir()
        self.exec_cmd("rsync", "-a", str(base) + "/", novo)
        for p in [v, *v.iterdir()]:
            copia = novo / p.relative_to(self.home)
            self.assertEqual(p.stat().st_mode, copia.stat().st_mode, p.name)
            if p.is_file():
                self.assertEqual(p.read_bytes(), copia.read_bytes())
        self.env["HOME"] = str(novo)
        self.proj = novo / self.proj.relative_to(self.home)
        self.exec_cmd(self.bin, "index")
        self.assertIn("Estoque", self.exec_cmd(self.bin, "search", "inventário"))


class AposAtualizacao(Integracao):
    atualizar = True
