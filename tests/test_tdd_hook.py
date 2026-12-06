"""Hook opcional de TDD (chave `tdd-hook` no manifesto, desligada por padrão): ao editar um arquivo, aponta quais critérios
e testes ele afeta. Só avisa: nunca roda teste."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.abspath(os.path.join(HERE, ".."))
SCRIPTS = os.path.join(RAIZ, "scripts")
sys.path.insert(0, SCRIPTS)

MANIFESTO = "---\nschema: 2\nsensibilidade: normal\nhooks: false\n{tdd}modulos: [features]\npapeis:\n  features: features/\n---\n\n# m\n"
SPEC = """# 003 — Carrinho

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | Soma os itens | `python3 marca.py` | 🔲 Pendente |

## Arquivos por critério

- CA01: src/loja/carrinho.py
"""


def escrever(p, t):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as fh:
        fh.write(t)


class TddHookTest(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="tdd-home-")
        self.proj = os.path.join(self.home, "dev", "app-loja")
        self.vault = os.path.join(self.proj, "AppLojaSecondBrain")
        escrever(os.path.join(self.vault, "features", "003 - Carrinho.md"), SPEC)
        escrever(os.path.join(self.proj, "src", "loja", "carrinho.py"), "def soma(xs):\n    return sum(xs)\n")
        escrever(os.path.join(self.proj, "src", "loja", "frete.py"), "x = 1\n")
        escrever(os.path.join(self.proj, "tests", "test_carrinho.py"), "def test_soma():\n    pass\n")
        escrever(os.path.join(self.proj, "marca.py"), "open('RODOU', 'w').write('x')\n")
        self.manifesto(True)

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def manifesto(self, ligado, valor=None):
        tdd = f"tdd-hook: {valor if valor is not None else ('true' if ligado else 'false')}\n"
        escrever(os.path.join(self.vault, "_secondbrain.md"), MANIFESTO.format(tdd=tdd))

    def hook(self, arquivo, tool="Edit"):
        env = dict(os.environ, HOME=self.home, CLAUDE_PROJECT_DIR=self.proj, SECONDBRAIN_SEM_USO="1")
        entrada = json.dumps({"hook_event_name": "PostToolUse", "tool_name": tool, "cwd": self.proj, "tool_input": {"file_path": arquivo}})
        t0 = time.monotonic()
        r = subprocess.run(["bash", os.path.join(RAIZ, "hooks", "post-edit.sh")], input=entrada, env=env, capture_output=True, text=True, timeout=20)
        return r, time.monotonic() - t0

    def test_afetados_junta_criterio_ligado_e_teste_por_convencao(self):
        import specs
        d = specs.afetados(self.vault, os.path.join(self.proj, "src", "loja", "carrinho.py"))
        self.assertEqual([(c["ca"], c["comando"]) for c in d["criterios"]], [("CA01", "python3 marca.py")])
        self.assertIn("tests/test_carrinho.py", d["testes"])

    def test_teste_editado_aponta_ele_mesmo(self):
        import specs
        d = specs.afetados(self.vault, os.path.join(self.proj, "tests", "test_carrinho.py"))
        self.assertIn("tests/test_carrinho.py", d["testes"])

    def test_hook_ligado_avisa_sem_rodar_nada(self):
        r, dur = self.hook(os.path.join(self.proj, "src", "loja", "carrinho.py"))
        self.assertEqual(r.returncode, 0, r.stderr)
        d = json.loads(r.stdout)
        self.assertEqual(d["hookSpecificOutput"]["hookEventName"], "PostToolUse")
        ctx = d["hookSpecificOutput"]["additionalContext"]
        self.assertIn("CA01", ctx)
        self.assertIn("tests/test_carrinho.py", ctx)
        self.assertIn("nenhum teste foi rodado", ctx.lower())
        self.assertFalse(os.path.exists(os.path.join(self.proj, "RODOU")), "o hook só avisa: não roda a verificação")
        self.assertLess(dur, 5)

    def test_codigo_sem_teste_ligado_ganha_aviso_curto(self):
        r, _ = self.hook(os.path.join(self.proj, "src", "loja", "frete.py"))
        ctx = json.loads(r.stdout)["hookSpecificOutput"]["additionalContext"]
        self.assertIn("sem teste", ctx)
        self.assertLess(len(ctx), 600)

    def test_desligado_por_padrao_e_com_valor_invalido(self):
        self.manifesto(False)
        r, _ = self.hook(os.path.join(self.proj, "src", "loja", "carrinho.py"))
        self.assertEqual(r.stdout.strip(), "")
        self.manifesto(None, valor="talvez")
        r, _ = self.hook(os.path.join(self.proj, "src", "loja", "carrinho.py"))
        self.assertEqual(r.stdout.strip(), "", "valor inválido vale como desligado")
        escrever(os.path.join(self.vault, "_secondbrain.md"), MANIFESTO.format(tdd=""))
        r, _ = self.hook(os.path.join(self.proj, "src", "loja", "carrinho.py"))
        self.assertEqual(r.stdout.strip(), "", "sem a chave, desligado")

    def test_editar_nota_do_vault_ou_arquivo_de_fora_nao_avisa(self):
        r, _ = self.hook(os.path.join(self.vault, "features", "003 - Carrinho.md"))
        self.assertEqual(r.stdout.strip(), "")
        r, _ = self.hook(os.path.join(self.home, "fora.py"))
        self.assertEqual(r.stdout.strip(), "")


class ChaveDoManifestoTest(unittest.TestCase):
    def test_chave_propria_separada_de_hooks_e_desligada_por_padrao(self):
        import xmem
        d = tempfile.mkdtemp(prefix="tdd-man-")
        try:
            escrever(os.path.join(d, "_secondbrain.md"), "---\nschema: 2\nhooks: true\n---\n")
            ms = xmem.manifest_scalars(d)
            self.assertEqual(ms["tdd_hook"], "false", "hooks: true não liga o tdd-hook")
            escrever(os.path.join(d, "_secondbrain.md"), "---\nschema: 2\ntdd-hook: talvez\n---\n")
            ms = xmem.manifest_scalars(d)
            self.assertEqual(ms["tdd_hook"], "false")
            self.assertTrue(any("tdd-hook" in x for x in ms["invalidos"]), "check_vault acusa o valor inválido")
        finally:
            shutil.rmtree(d, ignore_errors=True)

    def test_modelo_inferencia_e_hooks_json(self):
        with open(os.path.join(RAIZ, "references", "manifest-template.md"), encoding="utf-8") as fh:
            self.assertIn("tdd-hook: false", fh.read())
        with open(os.path.join(SCRIPTS, "infer_manifest.py"), encoding="utf-8") as fh:
            self.assertIn('"tdd-hook: false"', fh.read())
        with open(os.path.join(RAIZ, "hooks", "hooks.json"), encoding="utf-8") as fh:
            h = json.load(fh)["hooks"]
        self.assertEqual(h["SessionStart"][0]["matcher"], "startup|resume|clear|compact", "hooks existentes intactos")
        self.assertIn("SessionEnd", h)
        pt = h["PostToolUse"][0]
        self.assertIn("Edit", pt["matcher"])
        self.assertLessEqual(pt["hooks"][0]["timeout"], 5)
        self.assertTrue(pt["hooks"][0]["command"].endswith("hooks/post-edit.sh"))


if __name__ == "__main__":
    unittest.main()
