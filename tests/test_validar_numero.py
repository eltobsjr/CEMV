"""Número sequencial por script (`xmem.py proximo`) e validação de uma nota recém-gravada (`check_vault.py --nota`)."""
import importlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
MANIFESTO = "---\nschema: 2\nsensibilidade: normal\nbackup: true\nmodulos: [decisoes, features]\npapeis:\n  decisoes: decisions/\n  features: HUs/\n---\n\n# m\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def decisao(num, extra="", status="aceita", resumo="uma frase", corpo="## Contexto\n\nTexto.\n"):
    r = f"resumo: {resumo}\n" if resumo else ""
    return f"---\ntipo: decisao\ndata: 2026-05-0{num % 9 + 1}\nstatus: {status}\n{r}{extra}---\n\n# {num:03d}\n\n{corpo}"


class NumeroEValidarTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.base = tempfile.mkdtemp(prefix="validar-")
        os.environ["HOME"] = cls.base
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "check_vault"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.cv = importlib.import_module("check_vault")
        cls.vault = os.path.join(cls.base, "dev/p/PSecondBrain")
        write(cls.vault + "/_secondbrain.md", MANIFESTO)
        d = cls.vault + "/decisions/"
        write(d + "001 - A.md", decisao(1))
        write(d + "002 - B.md", decisao(2))
        write(d + "005 - Com lacuna.md", decisao(5))            # a contagem diria 3; o maior + 1 é 6

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.base, ignore_errors=True)

    def proximo(self, papel, **kw):
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_proximo(SimpleNamespace(papel=papel, vault=kw.get("vault", self.vault), cwd=kw.get("cwd")))
        return buf.getvalue().strip()

    def test_proximo_e_o_maior_mais_um_e_nao_a_contagem(self):
        self.assertEqual(self.proximo("decisoes"), "006")

    def test_proximo_sem_pasta_e_001_e_usa_o_papel_do_manifesto(self):
        self.assertEqual(self.proximo("rfcs"), "001")
        write(self.vault + "/HUs/007 - X.md", "---\ntipo: feature\n---\n\n# x\n")
        self.assertEqual(self.proximo("features"), "008", "a pasta vem do manifesto (HUs/), não do padrão")

    def test_proximo_acha_o_vault_pelo_diretorio(self):
        self.assertEqual(self.proximo("decisoes", vault=None, cwd=os.path.join(self.base, "dev/p")), "006")

    def test_proximo_pela_linha_de_comando_e_sem_vault_falha_com_mensagem(self):
        env = dict(os.environ, HOME=self.base)
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "xmem.py"), "proximo", "decisoes", "--vault", self.vault], capture_output=True, text=True, env=env, timeout=20)
        self.assertEqual((r.returncode, r.stdout.strip()), (0, "006"))
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "xmem.py"), "proximo", "decisoes", "--cwd", self.base], capture_output=True, text=True, env=env, timeout=20)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("não achei o vault", r.stderr)

    # ---- validar_nota
    def val(self, nome, texto):
        p = os.path.join(self.vault, "decisions", nome)
        write(p, texto)
        try:
            return self.cv.validar_nota(p)
        finally:
            os.remove(p)

    def test_nota_boa_passa_limpa(self):
        self.assertEqual(self.val("009 - Boa.md", decisao(9)), ([], []))

    def test_erros_de_frontmatter_e_status(self):
        e, _ = self.val("009 - X.md", "# sem frontmatter\n")
        self.assertIn("sem frontmatter", e[0])
        e, _ = self.val("009 - X.md", "---\ndata: 2026-05-01\n---\n\n# x\n")
        self.assertTrue(any("falta `tipo:`" in x for x in e))
        e, _ = self.val("009 - X.md", decisao(9).replace("data: 2026-05-0", "data: ontem-"))
        self.assertTrue(any("`data:`" in x for x in e))
        e, _ = self.val("009 - X.md", decisao(9, status="talvez"))
        self.assertTrue(any("status" in x and "fora da lista" in x for x in e))
        e, _ = self.val("009 - X.md", decisao(9, status="substituída por 002"))
        self.assertEqual(e, [], "o formato antigo continua valendo")

    def test_numero_repetido_e_referencia_a_numero_que_nao_existe(self):
        e, _ = self.val("002 - Outra.md", decisao(2))
        self.assertTrue(any("repetido" in x for x in e))
        e, _ = self.val("009 - X.md", decisao(9, extra="substitui: 003\n"))
        self.assertTrue(any("aponta para 003" in x for x in e))
        e, _ = self.val("009 - X.md", decisao(9, extra="substitui: 002\n"))
        self.assertEqual(e, [], "002 existe (e o YAML a lê como o número 2)")

    def test_segredo_na_nota_e_erro(self):
        e, _ = self.val("009 - X.md", decisao(9, corpo="## Contexto\n\nusei a chave AKIA" + "A" * 16 + " no teste\n"))
        self.assertTrue(any("possível segredo" in x for x in e))

    def test_avisos(self):
        _, a = self.val("009 - X.md", decisao(9, resumo=""))
        self.assertTrue(any("sem `resumo:`" in x for x in a))
        _, a = self.val("009 - X.md", decisao(9, corpo="## Contexto\n\nVeja [[999 - Não existe]].\n"))
        self.assertTrue(any("não resolve" in x for x in a))
        _, a = self.val("009 - X.md", decisao(9, status="substituida"))
        self.assertTrue(any("substituida-por" in x for x in a))

    def test_feature_sem_verificacao_e_com_marcador_aberto(self):
        f = "---\ntipo: feature\ndata: 2026-05-01\nstatus: planejada\nresumo: x\n---\n\n# 001\n\n| # | Critério | Status |\n|---|---|---|\n| CA01 | algo [NEEDS CLARIFICATION: como?] | 🔲 |\n"
        _, a = self.val("010 - Feat.md", f)
        self.assertTrue(any("Verificação" in x for x in a))
        self.assertTrue(any("NEEDS CLARIFICATION" in x for x in a))
        ok = f.replace("| # | Critério | Status |\n|---|---|---|\n| CA01 | algo [NEEDS CLARIFICATION: como?] | 🔲 |", "| # | Critério | Verificação | Status |\n|---|---|---|---|\n| CA01 | algo | `pytest` | 🔲 |")
        self.assertEqual(self.val("010 - Feat.md", ok), ([], []))

    def test_linha_de_comando_da_nota(self):
        p = os.path.join(self.vault, "decisions", "009 - Cli.md")
        write(p, decisao(9, status="talvez"))
        try:
            r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "check_vault.py"), "--nota", p], capture_output=True, text=True, timeout=20)
            self.assertEqual(r.returncode, 1)
            self.assertIn("ERRO:", r.stdout)
            write(p, decisao(9))
            r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "check_vault.py"), "--nota", p], capture_output=True, text=True, timeout=20)
            self.assertEqual((r.returncode, r.stdout.strip()), (0, "ok"))
        finally:
            os.remove(p)


if __name__ == "__main__":
    unittest.main()
