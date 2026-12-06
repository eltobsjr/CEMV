"""Quadro por convite (`quadro: manual | derivado | off`): em manual nada entra no quadro sem `board add`; `board propose`
só sugere (ESTADO e caixas recentes que ainda não estão no quadro), nunca grava."""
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
RAIZ = os.path.abspath(os.path.join(HERE, ".."))
SCRIPTS = os.path.join(RAIZ, "scripts")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def ler(p):
    with open(p, encoding="utf-8") as fh:
        return fh.read()


def manifesto(modo=None):
    q = f"quadro: {modo}\n" if modo else ""
    return f"---\nschema: 2\n{q}modulos: [devtrack, features]\npapeis:\n  devtrack: devtrack/\n  features: features/\n  estado: ESTADO.md\n---\n"


ESTADO = ("---\ntipo: estado\natualizado: {d}\n---\n\n# Estado\n\n## Agora\nCheckout em testes.\n\n## Próximo passo\n"
          "1. Integrar o pagamento por cartão\n2. Revisar o cálculo do frete\n\n## Bloqueios e dependências\n- Chave do provedor de pagamento pendente\n")
SPEC = ("# 001 — Cupom\n\n| # | Critério | Verificação | Status |\n|---|---|---|---|\n| CA01 | Aplica o desconto | `true` | 🔲 Pendente |\n")


class QuadroConviteTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="convite-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB", "SECONDBRAIN_SEM_USO")}
        os.environ.update(HOME=cls.home, SECONDBRAIN_XMEM_DB=os.path.join(cls.home, "xmem.db"), SECONDBRAIN_SEM_USO="1")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "specs", "painel", "automacao"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.board = importlib.import_module("board")
        hoje = date.today()
        cls.d1, cls.d30 = (hoje - timedelta(days=1)).isoformat(), (hoje - timedelta(days=30)).isoformat()
        cls.v = {}
        for nome, modo in (("app-manual", "manual"), ("app-derivado", None), ("app-off", "off")):
            v = os.path.join(cls.home, "dev", nome, nome.title().replace("-", "") + "SecondBrain")
            cls.v[nome] = v
            write(v + "/_secondbrain.md", manifesto(modo))
            write(v + "/ESTADO.md", ESTADO.format(d=cls.d1))
            write(v + f"/devtrack/{cls.d1} - Recente.md", f"---\ntipo: devtrack\ndata: {cls.d1}\n---\n\n# Recente\n\n- [ ] Escrever os testes do carrinho\n- [ ] Revisar o cálculo do frete\n")
            write(v + f"/devtrack/{cls.d30} - Antigo.md", f"---\ntipo: devtrack\ndata: {cls.d30}\n---\n\n# Antigo\n\n- [ ] Trocar o ícone do app\n")
            write(v + "/features/001 - Cupom.md", SPEC)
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

    def cards(self, p):
        return self.board.build(self.c, p, ocultos=True)

    def test_modo_lido_do_manifesto_com_compatibilidade(self):
        self.assertEqual(self.board.modo_quadro(self.c, "app-manual"), "manual")
        self.assertEqual(self.board.modo_quadro(self.c, "app-derivado"), "derivado", "sem a chave: derivado")
        self.assertEqual(self.board.modo_quadro(self.c, "app-off"), "off")
        d = tempfile.mkdtemp(prefix="conv-m-")
        try:
            for valor, esperado in (("false", "derivado"), ("true", "derivado"), ("talvez", "manual")):
                write(d + "/_secondbrain.md", f"---\nschema: 2\nquadro: {valor}\n---\n")
                ms = self.xmem.manifest_scalars(d)
                self.assertEqual(ms["quadro_modo"], esperado, valor)
            self.assertTrue(any("quadro" in x for x in ms["invalidos"]), "valor inválido acusado pelo check_vault")
        finally:
            shutil.rmtree(d, ignore_errors=True)

    def test_derivado_continua_igual(self):
        tit = {k["titulo"] for k in self.cards("app-derivado")}
        self.assertIn("Escrever os testes do carrinho", tit)
        self.assertTrue(any(k["tipo"] == "criterio-spec" for k in self.cards("app-derivado")))

    def test_manual_ignora_caixas_e_criterios_e_mostra_so_o_quadro_md(self):
        self.assertEqual(self.cards("app-manual"), [])
        write(self.v["app-manual"] + f"/devtrack/{self.d1} - Nova.md", f"---\ntipo: devtrack\ndata: {self.d1}\n---\n\n# Nova\n\n- [ ] Caixa nova que não entra\n")
        self.c = self.xmem.index(quiet=True)
        self.assertEqual(self.cards("app-manual"), [], "em manual, caixa nova em devtrack não vira cartão")
        self.board.apply_changes(self.c, "app-manual", [{"id": "m000001", "titulo": "Integrar o pagamento por cartão", "col": "a-fazer",
                                                        "prioridade": "", "etiquetas": [], "campos": {}}])
        k = self.cards("app-manual")
        self.assertEqual([x["titulo"] for x in k], ["Integrar o pagamento por cartão"])
        self.assertFalse(k[0]["orfao"])
        os.remove(self.v["app-manual"] + "/quadro.md")
        os.remove(self.v["app-manual"] + f"/devtrack/{self.d1} - Nova.md")
        self.c = self.xmem.index(quiet=True)

    def test_off_fica_vazio_e_nao_grava(self):
        self.assertEqual(self.cards("app-off"), [])
        with self.assertRaises(SystemExit):
            self.board.apply_changes(self.c, "app-off", [{"id": "m000002", "titulo": "x", "col": "a-fazer", "prioridade": "", "etiquetas": [], "campos": {}}])

    def test_leitores_de_caixa_respeitam_o_modo(self):
        self.assertEqual(self.xmem.open_items(self.c, "app-manual"), [])
        self.assertNotIn("app-manual", self.board.continuidade(self.c))
        ins = self.xmem.insights_data(self.c)
        self.assertNotIn("app-manual", json.dumps(ins.get("parados_por_projeto", {})))
        import painel
        self.assertEqual(sum(painel.painel(self.c, "app-manual")["quadro"]["colunas"].values()), 0)
        import specs
        self.assertTrue(specs.situacao(self.v["app-manual"]), "os critérios continuam na tela de Specs")

    def test_propose_so_sugere_e_respeita_o_que_ja_esta_ou_foi_descartado(self):
        antes = os.path.exists(self.v["app-manual"] + "/quadro.md")
        p = self.board.propor(self.c, "app-manual")
        tit = [x["titulo"] for x in p]
        self.assertLessEqual(len(p), 5)
        self.assertIn("Integrar o pagamento por cartão", tit)
        self.assertIn("Chave do provedor de pagamento pendente", tit)
        self.assertIn("Escrever os testes do carrinho", tit)
        self.assertEqual(tit.count("Revisar o cálculo do frete"), 1, "ESTADO e caixa com o mesmo texto viram uma candidata só")
        self.assertNotIn("Trocar o ícone do app", tit, "caixa de 30 dias passa do padrão de 14")
        self.assertEqual(os.path.exists(self.v["app-manual"] + "/quadro.md"), antes, "propose nunca grava")
        # o que já está no quadro (inclusive descartado) não volta a ser proposto
        cid = self.board.card_id("app-manual", self.board._norm_txt("Escrever os testes do carrinho"))
        self.board.apply_changes(self.c, "app-manual", [{"id": cid, "titulo": "Escrever os testes do carrinho", "col": "descartado",
                                                        "prioridade": "", "etiquetas": [], "campos": {}}], propagar_notas=False)
        tit = [x["titulo"] for x in self.board.propor(self.c, "app-manual")]
        self.assertNotIn("Escrever os testes do carrinho", tit)
        os.remove(self.v["app-manual"] + "/quadro.md")

    def test_propose_cli_json_curto(self):
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "xmem.py"), "board", "propose", "app-manual", "--json"],
                           env=dict(os.environ), capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        d = json.loads(r.stdout)
        self.assertLessEqual(len(d["candidatas"]), 5)
        self.assertLess(len(r.stdout), 2500)
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "xmem.py"), "board", "propose", "app-manual"],
                           env=dict(os.environ), capture_output=True, text=True, timeout=60)
        self.assertIn("todas, escolher ou nenhuma", r.stdout)

    def test_hook_mostra_onde_paramos_para_onde_vamos_e_uma_pergunta(self):
        buf = io.StringIO()
        proj = os.path.dirname(self.v["app-manual"])
        with redirect_stdout(buf):
            self.xmem.cmd_hook_context(SimpleNamespace(cwd=proj, max_chars=3000), self.c)
        out = buf.getvalue()
        self.assertIn("Checkout em testes", out)
        self.assertIn("Integrar o pagamento", out)
        self.assertIn("Candidatas ao quadro", out)
        self.assertEqual(out.count("todas, escolher ou nenhuma"), 1, "uma única pergunta")

    def test_hook_nao_lista_o_quadro_como_nota_relevante(self):
        self.board.apply_changes(self.c, "app-derivado", [{"id": "m000009", "titulo": "Integrar o pagamento por cartão no checkout", "col": "a-fazer",
                                                          "prioridade": "", "etiquetas": [], "campos": {}}])
        self.c = self.xmem.index(quiet=True)
        self.assertTrue(self.c.execute("select 1 from notes where project='app-derivado' and kind='quadro'").fetchone(), "o quadro.md está no índice")
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_hook_context(SimpleNamespace(cwd=os.path.dirname(self.v["app-derivado"]), max_chars=3000), self.c)
        rel = [ln for ln in buf.getvalue().splitlines() if ln.startswith("Notas relevantes")]
        self.assertTrue(rel)
        self.assertNotIn("app-derivado:quadro", rel[0])
        os.remove(self.v["app-derivado"] + "/quadro.md")
        self.c = self.xmem.index(quiet=True)

    def test_manifesto_modelo_inferencia_e_setup(self):
        self.assertIn("quadro: manual", ler(os.path.join(RAIZ, "references", "manifest-template.md")))
        self.assertIn('"quadro: derivado', ler(os.path.join(SCRIPTS, "infer_manifest.py")))
        self.assertIn("quadro: manual", ler(os.path.join(RAIZ, "skills", "secondbrain-setup", "SKILL.md")))


if __name__ == "__main__":
    unittest.main()
