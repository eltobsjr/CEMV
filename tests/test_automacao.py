"""Automação (xmem.py auto): rascunhos a partir do git, avisos de fato velho e spec parada, relatório de critérios para PR/CI,
migração com cópia antes. Nada é gravado sem o sim; nada roda comando de nota."""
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


def git(cwd, *a):
    env = dict(os.environ, GIT_AUTHOR_NAME="Teste", GIT_AUTHOR_EMAIL="teste@users.noreply.github.com", GIT_COMMITTER_NAME="Teste",
               GIT_COMMITTER_EMAIL="teste@users.noreply.github.com")
    subprocess.run(["git", "-C", cwd, *a], check=True, capture_output=True, env=env)


class AutomacaoTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="auto-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB", "SECONDBRAIN_SEM_USO")}
        os.environ.update(HOME=cls.home, SECONDBRAIN_XMEM_DB=os.path.join(cls.home, "xmem.db"), SECONDBRAIN_SEM_USO="1")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "specs", "painel", "automacao"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.auto = importlib.import_module("automacao")
        cls.proj = os.path.join(cls.home, "dev/app-loja")
        cls.v = os.path.join(cls.proj, "AppLojaSecondBrain")
        velho = (date.today() - timedelta(days=60)).isoformat()
        write(cls.v + "/_secondbrain.md", "---\nschema: 2\nmodulos: [devtrack, features]\npapeis:\n  devtrack: devtrack/\n  features: features/\n  estado: ESTADO.md\n---\n")
        write(cls.v + "/ESTADO.md", f"---\ntipo: estado\natualizado: {velho}\n---\n\n# Estado\n\n## Próximo passo\nFrete\n")
        write(cls.v + f"/devtrack/{velho} - Inicio.md", f"---\ntipo: devtrack\ndata: {velho}\n---\n\n# Inicio\n")
        cls.spec = cls.v + "/features/001 - Frete.md"
        write(cls.spec, f"---\ntipo: feature\ndata: {velho}\n---\n\n# 001 — Frete\n\n| # | Critério | Verificação | Status |\n|---|---|---|---|\n"
                        "| CA01 | Calcula o frete por CEP | `python3 -c 'import sys; sys.exit(3)'` | 🔲 Pendente |\n"
                        "| CA02 | Mostra o prazo | abrir a tela | ✅ Concluído |\n")
        antigo = (date.today() - timedelta(days=60))
        ts = __import__("time").mktime(antigo.timetuple())
        os.utime(cls.spec, (ts, ts))               # a spec não é tocada há 60 dias
        write(cls.proj + "/.gitignore", "AppLojaSecondBrain/\n")
        write(cls.proj + "/src/frete.py", "x = 1\n")
        git(cls.proj, "init", "-q")
        git(cls.proj, "add", "-A")
        git(cls.proj, "commit", "-q", "-m", "feat: cálculo de frete por CEP")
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

    def test_rascunho_de_devtrack_vem_do_git_e_nao_grava(self):
        antes = sorted(os.listdir(self.v + "/devtrack"))
        txt = self.auto.rascunho_devtrack(self.c, "app-loja")
        self.assertIn("feat: cálculo de frete por CEP", txt)
        self.assertIn("tipo: devtrack", txt)
        self.assertIn("[NEEDS CLARIFICATION", txt, "o resumo é do dono, não do script")
        self.assertNotIn("- [ ]", txt, "rascunho não cria caixa (o quadro a leria)")
        self.assertEqual(sorted(os.listdir(self.v + "/devtrack")), antes)

    def test_rascunho_de_estado_marcado_como_rascunho(self):
        txt = self.auto.rascunho_estado(self.c, "app-loja")
        self.assertIn("status: rascunho", txt)
        self.assertIn("Frete", txt)

    def test_avisos_de_fato_velho_e_spec_parada(self):
        av = " | ".join(self.auto.avisos(self.c, "app-loja"))
        self.assertIn("ESTADO.md", av)
        self.assertIn("001", av)
        self.assertIn("parada", av)

    def test_relatorio_de_criterios_em_markdown_sem_rodar_nada(self):
        md = self.auto.relatorio_markdown(self.v)
        self.assertIn("| CA01 |", md)
        self.assertIn("pendente", md)
        self.assertIn("Nenhum comando foi rodado", md)

    def test_semanal_junta_avisos_e_propostas_so_leitura(self):
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.auto.cmd(SimpleNamespace(auto_cmd="semanal", project="app-loja", json=True), self.c)
        d = json.loads(buf.getvalue())
        self.assertIn("avisos", d)
        self.assertIn("feito_proposto", d)

    def test_migrar_copia_antes_e_so_com_sim(self):
        antigo = os.path.join(self.home, "dev/legado/LegadoSecondBrain")
        write(antigo + "/devtrack/2026-01-01 - x.md", "# x\n")
        write(antigo + "/decisions/001 - y.md", "# y\n")
        plano = self.auto.migrar(antigo, sim=False)
        self.assertFalse(os.path.exists(antigo + "/_secondbrain.md"))
        self.assertIn("copia", plano)
        r = self.auto.migrar(antigo, sim=True)
        self.assertTrue(os.path.isfile(antigo + "/_secondbrain.md"))
        self.assertTrue(os.path.isfile(os.path.join(r["copia"], "decisions", "001 - y.md")), "cópia completa antes de mexer")
        self.assertTrue(r["copia"].startswith(self.home + "/.local/share/secondbrain/"))
        with self.assertRaises(SystemExit):
            self.auto.migrar(antigo, sim=True)          # já tem manifesto: nada a migrar

    def test_exemplo_de_workflow_de_ci_e_neutro(self):
        wf = ler(os.path.join(RAIZ, "docs", "exemplos", "ci-criterios.yml"))
        self.assertIn("spec relatorio", wf)
        self.assertNotIn("spec verificar", wf, "o CI não roda comando de nota: só relata")
        self.assertIn("app-loja", wf)


if __name__ == "__main__":
    unittest.main()
