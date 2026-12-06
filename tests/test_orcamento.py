"""Orçamento de contexto das skills (scripts/orcamento.py): o total não pode crescer além do teto."""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "scripts"))
import orcamento  # noqa: E402


class OrcamentoTest(unittest.TestCase):
    def test_mede_todas_as_skills(self):
        r = orcamento.medir()
        todas = [d for d in os.listdir(os.path.join(HERE, "..", "skills")) if os.path.isfile(os.path.join(HERE, "..", "skills", d, "SKILL.md"))]
        self.assertEqual(len(r["skills"]), len([d for d in todas if d.startswith("cemv-")]))
        self.assertEqual(r["aliases"], len([d for d in todas if d.startswith(orcamento.ALIAS)]))
        self.assertEqual(len(r["skills"]) + r["aliases"], len(todas), "toda pasta de skill é skill ou alias")
        self.assertTrue(all(s["descricao"] > 0 and s["corpo"] > 0 for s in r["skills"]))

    def test_total_dentro_do_teto(self):
        r = orcamento.medir()
        self.assertLessEqual(r["descricoes"], orcamento.TETO["descricoes"], "descrições cresceram: encurte o gatilho, a lista de frases vai para evals/")
        self.assertLessEqual(r["corpos"], orcamento.TETO["corpos"], "corpos cresceram: mova o mecânico para um comando do motor ou para references/")

    def test_teto_nao_passa_muito_da_base(self):
        for k in ("descricoes", "corpos"):
            self.assertLessEqual(orcamento.TETO[k], orcamento.BASE[k] * 1.02, k)

    def test_descricoes_cairam_pela_metade_desde_a_base(self):
        self.assertLessEqual(orcamento.medir()["descricoes"], orcamento.BASE["descricoes"] * 0.5)

    def test_orcamento_por_skill(self):
        for s in orcamento.medir()["skills"]:
            self.assertLessEqual(s["descricao"], orcamento.TETO_SKILL["descricao"], s["nome"] + ": gatilho em 1 ou 2 frases; a lista vai para evals/GATILHOS.md")
            self.assertLessEqual(s["corpo"], orcamento.TETO_SKILL["corpo"], s["nome"] + ": mova o mecânico para o motor ou para references/")

    def test_tokens_e_estimativa_por_caracteres(self):
        self.assertEqual(orcamento.tokens(0), 0)
        self.assertEqual(orcamento.tokens(9), 3)

    def test_description_em_bloco_e_lida_inteira(self):
        txt = "---\nname: x\ndescription: |\n  linha um\n  linha dois\nargument-hint: \"a\"\n---\n\ncorpo\n"
        d, c = orcamento._partes(txt)
        self.assertIn("linha dois", d)
        self.assertNotIn("argument-hint", d)
        self.assertEqual(c.strip(), "corpo")


if __name__ == "__main__":
    unittest.main()
