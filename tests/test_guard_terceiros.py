"""A tolerância a código de terceiros vale só para e-mail e caminho de exemplo, em arquivo idêntico ao original ou em linha que existe palavra por palavra nele."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "scripts"))
import guard_publico as g  # noqa: E402

MAIL = "autor" + "@" + "exemplo.org"


class TerceirosTest(unittest.TestCase):
    def setUp(self):
        self.repo = tempfile.mkdtemp(prefix="guard-3-")
        self.addCleanup(shutil.rmtree, self.repo, ignore_errors=True)
        self.git("init", "-q")
        os.makedirs(os.path.join(self.repo, "app"))

    def git(self, *a):
        return subprocess.run(["git", "-C", self.repo, *a], capture_output=True, text=True, check=True).stdout.strip()

    def escrever(self, rel, texto):
        with open(os.path.join(self.repo, rel), "w", encoding="utf-8") as fh:
            fh.write(texto)

    def achados(self):
        self.git("add", "-A")
        gen = g.padroes_genericos()
        rx = g.regex_termos({"projeto-exemplo"})
        a, b = g.varrer_staged(self.repo, rx, gen), g.varrer_arvore(self.repo, rx, gen)
        self.assertEqual(sorted(x[:3] for x in a), sorted(x[:3] for x in b))
        return {x[2] for x in a}

    def registrar(self):
        blob = self.git("hash-object", "app/x.txt")
        self.escrever(g.LISTA_TERCEIROS, f"{blob} app/x.txt\n")

    def test_original_tolera_email_mas_nao_o_resto(self):
        self.escrever("app/x.txt", f"{MAIL}\n")
        self.registrar()
        self.assertEqual(self.achados(), set())
        self.escrever("app/x.txt", f"{MAIL}\nprojeto-exemplo\n")
        self.registrar()
        self.assertEqual(self.achados(), {"nome de projeto ou pessoa"})

    def test_arquivo_modificado_volta_a_ser_checado(self):
        self.escrever("app/x.txt", "limpo\n")
        self.registrar()
        self.escrever("app/x.txt", f"{MAIL}\n")
        self.assertEqual(self.achados(), {"e-mail"})

    def test_arquivo_modificado_tolera_so_a_linha_que_veio_do_original(self):
        self.escrever("app/x.txt", f"{MAIL}\nresto\n")
        blob = self.git("hash-object", "-w", "app/x.txt")
        self.escrever(g.LISTA_TERCEIROS, f"{blob} app/x.txt\n")
        self.escrever("app/x.txt", f"{MAIL}\nresto\nlinha nossa\n")
        self.assertEqual(self.achados(), set(), "a linha original continua tolerada e a nova está limpa")
        self.escrever("app/x.txt", f"{MAIL}\nresto\nnossa {MAIL}\n")
        self.assertEqual(self.achados(), {"e-mail"}, "e-mail em linha nova ou alterada é barrado")
        self.escrever("app/x.txt", f"{MAIL}\nprojeto-exemplo\n")
        self.assertEqual(self.achados(), {"nome de projeto ou pessoa"}, "o nome de projeto nunca é tolerado")

    def test_linha_que_comeca_com_mais_mais_nao_escapa(self):
        self.escrever("app/x.txt", f"++ nada\n{MAIL}\n")
        self.assertEqual(self.achados(), {"e-mail"})


if __name__ == "__main__":
    unittest.main()
