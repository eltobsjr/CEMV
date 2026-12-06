"""Verificação que roda sozinha (scripts/specs.py): critérios da spec, aprovação fora do vault, prova e "reconferir"."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
sys.path.insert(0, SCRIPTS)

MANIFESTO = ("---\nschema: 2\nversionado: {versionado}\nsensibilidade: normal\nbackup: true\nhooks: false\n"
             "modulos: [features]\npapeis:\n  features: features/\n---\n\n# m\n")

SPEC = """---
tipo: feature
data: 2026-12-01
status: planejada
resumo: exemplo
---

# 001 — Cadastro

## Critérios de aceitação

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | O estado fica ok | `python3 checa.py` | 🔲 Pendente |
| CA02 | Pipe escapado funciona | `printf 'a\\nb\\n' \\| grep -c b` | 🔲 Pendente |
| CA03 | A tela abre | abrir o app e olhar a tela inicial | 🔲 Pendente |
| CA04 | Saiu do escopo | `false` | ❌ Descartado |

## Arquivos por critério

- CA01: estado.txt
"""

CHECA = "import sys\nt = open('estado.txt').read().strip()\nprint('estado:', t)\nif t != 'ok':\n    print('erro: esperado ok, veio', t)\n    sys.exit(1)\n"


def ler(p):
    with open(p, encoding="utf-8") as fh:
        return fh.read()


def escrever(p, t):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as fh:
        fh.write(t)


class Base(unittest.TestCase):
    versionado = "false"

    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="specs-home-")
        self._home_antigo = os.environ.get("HOME")
        os.environ["HOME"] = self.home
        self.proj = os.path.join(self.home, "dev", "app-loja")
        self.vault = os.path.join(self.proj, "AppLojaSecondBrain")
        escrever(os.path.join(self.vault, "_secondbrain.md"), MANIFESTO.format(versionado=self.versionado))
        self.spec = os.path.join(self.vault, "features", "001 - Cadastro.md")
        escrever(self.spec, SPEC)
        escrever(os.path.join(self.proj, "checa.py"), CHECA)
        escrever(os.path.join(self.proj, "estado.txt"), "ok\n")
        import specs
        self.s = specs

    def tearDown(self):
        if self._home_antigo is not None:
            os.environ["HOME"] = self._home_antigo
        shutil.rmtree(self.home, ignore_errors=True)

    def ca(self, res, ca):
        return next(r for r in res if r["ca"] == ca)

    def status_na_nota(self, ca):
        with open(self.spec, encoding="utf-8") as fh:
            return next((ln for ln in fh if ln.startswith(f"| {ca} ")), "")


class ParseTest(Base):
    def test_le_a_tabela_com_pipe_escapado_e_passo_manual(self):
        sp = self.s.ler_spec(self.spec)
        cas = {c["ca"]: c for c in sp["criterios"]}
        self.assertEqual(set(cas), {"CA01", "CA02", "CA03", "CA04"})
        self.assertEqual(cas["CA01"]["comando"], "python3 checa.py")
        self.assertEqual(cas["CA02"]["comando"], "printf 'a\\nb\\n' | grep -c b")
        self.assertEqual(cas["CA03"]["comando"], "")
        self.assertEqual(cas["CA03"]["tipo"], "manual")
        self.assertEqual(cas["CA04"]["status"], "descartado")
        self.assertEqual(sp["arquivos"]["CA01"], ["estado.txt"])

    def test_arquivos_ligados_vem_da_secao_e_do_comando(self):
        sp = self.s.ler_spec(self.spec)
        lig = self.s.arquivos_ligados(self.proj, sp, "CA01")
        self.assertEqual(sorted(lig), ["checa.py", "estado.txt"])


class VerificarTest(Base):
    def test_sem_aprovacao_nao_roda_e_mostra_o_texto_exato(self):
        res = self.s.verificar(self.vault, self.spec)
        r = self.ca(res, "CA01")
        self.assertEqual(r["resultado"], "aguarda-aprovacao")
        self.assertEqual(r["comando"], "python3 checa.py")
        self.assertIn("🔲 Pendente", self.status_na_nota("CA01"))

    def test_passa_grava_prova_e_status(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        res = self.s.verificar(self.vault, self.spec, ca="CA01")
        r = self.ca(res, "CA01")
        self.assertEqual(r["resultado"], "passou", r)
        self.assertTrue(r["data"])
        self.assertIn("estado: ok", r["trecho"])
        self.assertTrue(os.path.isfile(r["log"]))
        self.assertTrue(r["log"].startswith(self.home + "/.local/share/secondbrain/"), "log fora do vault")
        self.assertIn("✅ Concluído", self.status_na_nota("CA01"))
        # o resto da linha e da nota não muda
        self.assertIn("| CA01 | O estado fica ok | `python3 checa.py` |", self.status_na_nota("CA01"))
        self.assertIn("## Arquivos por critério", ler(self.spec))

    def test_falha_devolve_poucas_linhas_e_status_em_progresso(self):
        escrever(os.path.join(self.proj, "estado.txt"), "quebrado\n")
        self.s.aprovar(self.vault, "python3 checa.py")
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01"), "CA01")
        self.assertEqual(r["resultado"], "falhou")
        self.assertIn("erro: esperado ok", r["trecho"])
        self.assertLessEqual(len(r["trecho"].splitlines()), self.s.TRECHO_LINHAS)
        self.assertIn("🔄 Em progresso", self.status_na_nota("CA01"))

    def test_status_concluido_e_perdido_quando_o_teste_quebra(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        self.s.verificar(self.vault, self.spec, ca="CA01")
        self.assertIn("✅", self.status_na_nota("CA01"))
        escrever(os.path.join(self.proj, "estado.txt"), "quebrado\n")
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01"), "CA01")
        self.assertEqual(r["resultado"], "falhou")
        self.assertNotIn("✅", self.status_na_nota("CA01"))

    def test_comando_alterado_pede_aprovacao_de_novo(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        texto = ler(self.spec).replace("`python3 checa.py`", "`python3 checa.py --rapido`")
        escrever(self.spec, texto)
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01"), "CA01")
        self.assertEqual(r["resultado"], "aguarda-aprovacao")
        self.assertEqual(r["comando"], "python3 checa.py --rapido")

    def test_aprovacao_fica_fora_do_vault_e_presa_ao_vault(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        arq = self.s.caminho_aprovacoes()
        self.assertTrue(arq.startswith(self.home + "/.local/share/secondbrain/"))
        self.assertFalse(arq.startswith(self.vault))
        self.assertTrue(self.s.aprovado(self.vault, "python3 checa.py"))
        outro = os.path.join(self.home, "dev", "outro", "OutroSecondBrain")
        escrever(os.path.join(outro, "_secondbrain.md"), MANIFESTO.format(versionado="false"))
        self.assertFalse(self.s.aprovado(outro, "python3 checa.py"), "a aprovação vale só para o vault em que foi dada")
        dados = json.loads(ler(arq))
        self.assertTrue(all(len(k) == 64 for k in dados["aprovacoes"]), "a chave é o hash do texto exato + o caminho do vault")

    def test_passo_manual_nunca_roda(self):
        r = self.ca(self.s.verificar(self.vault, self.spec, confirmar=True), "CA03")
        self.assertEqual(r["resultado"], "manual")
        self.assertIn("🔲 Pendente", self.status_na_nota("CA03"))

    def test_descartado_nao_roda(self):
        r = self.ca(self.s.verificar(self.vault, self.spec, confirmar=True), "CA04")
        self.assertEqual(r["resultado"], "descartado")

    def test_confirmar_roda_uma_vez_sem_guardar_aprovacao(self):
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA02", confirmar=True), "CA02")
        self.assertEqual(r["resultado"], "passou", r)
        self.assertFalse(self.s.aprovado(self.vault, "printf 'a\\nb\\n' | grep -c b"))

    def test_comando_que_altera_estado_nunca_fica_aprovado(self):
        for cmd in ("git push origin main", "rm -rf build", "npm publish", "supabase db push", "echo x > saida.txt"):
            self.assertTrue(self.s.altera_estado(cmd), cmd)
            with self.assertRaises(ValueError):
                self.s.aprovar(self.vault, cmd)
        for cmd in ("python3 -m pytest tests/x.py 2>&1", "grep -c b arquivo >/dev/null", "npm test"):
            self.assertFalse(self.s.altera_estado(cmd), cmd)

    def test_saida_ao_vivo_chega_linha_a_linha(self):
        linhas = []
        self.s.aprovar(self.vault, "python3 checa.py")
        self.s.verificar(self.vault, self.spec, ca="CA01", ao_vivo=lambda ca, ln: linhas.append((ca, ln)))
        self.assertIn(("CA01", "estado: ok"), linhas)

    def test_sem_gravar_roda_mas_nao_muda_a_nota(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        antes = ler(self.spec)
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01", gravar=False), "CA01")
        self.assertEqual(r["resultado"], "passou")
        self.assertEqual(ler(self.spec), antes)


class ReconferirTest(Base):
    def test_arquivo_ligado_muda_depois_do_ok_vira_reconferir(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        self.s.verificar(self.vault, self.spec, ca="CA01")
        sit = {c["ca"]: c for c in self.s.situacao(self.vault)[0]["criterios"]}
        self.assertEqual(sit["CA01"]["situacao"], "provado")
        escrever(os.path.join(self.proj, "estado.txt"), "ok \n")
        sit = {c["ca"]: c for c in self.s.situacao(self.vault)[0]["criterios"]}
        self.assertEqual(sit["CA01"]["situacao"], "reconferir")
        self.assertIn("estado.txt", sit["CA01"]["mudaram"])

    def test_concluido_a_mao_sem_prova_aparece_como_sem_prova(self):
        escrever(self.spec, SPEC.replace("| `python3 checa.py` | 🔲 Pendente |", "| `python3 checa.py` | ✅ Concluído |"))
        sit = {c["ca"]: c for c in self.s.situacao(self.vault)[0]["criterios"]}
        self.assertEqual(sit["CA01"]["situacao"], "sem-prova")
        self.assertEqual(sit["CA03"]["situacao"], "pendente")


class VersionadoTest(Base):
    versionado = "true"

    def test_vault_versionado_sempre_pede(self):
        with self.assertRaises(ValueError):
            self.s.aprovar(self.vault, "python3 checa.py")
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01"), "CA01")
        self.assertEqual(r["resultado"], "aguarda-aprovacao")
        r = self.ca(self.s.verificar(self.vault, self.spec, ca="CA01", confirmar=True), "CA01")
        self.assertEqual(r["resultado"], "passou")


class CliTest(Base):
    def test_cli_json_status_e_verificar(self):
        env = dict(os.environ, HOME=self.home, SECONDBRAIN_SEM_USO="1")
        xm = os.path.join(SCRIPTS, "xmem.py")
        r = subprocess.run([sys.executable, "-I", xm, "spec", "status", "--vault", self.vault, "--json"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        d = json.loads(r.stdout)
        self.assertEqual(d["specs"][0]["criterios"][0]["ca"], "CA01")
        r = subprocess.run([sys.executable, "-I", xm, "spec", "aprovar", "--vault", self.vault, "--spec", "001", "--ca", "CA01"], env=env, capture_output=True, text=True, timeout=60)
        self.assertNotEqual(r.returncode, 0, "aprovar sem --sim só mostra o texto exato")
        self.assertIn("python3 checa.py", r.stdout)
        r = subprocess.run([sys.executable, "-I", xm, "spec", "aprovar", "--vault", self.vault, "--spec", "001", "--ca", "CA01", "--sim"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        r = subprocess.run([sys.executable, "-I", xm, "spec", "verificar", "--vault", self.vault, "--spec", "001", "--json"], env=env, capture_output=True, text=True, timeout=60)
        d = json.loads(r.stdout)
        res = {x["ca"]: x["resultado"] for x in d["resultados"]}
        self.assertEqual(res["CA01"], "passou")
        self.assertEqual(res["CA02"], "aguarda-aprovacao")
        self.assertEqual(r.returncode, 1, "há critério sem prova: a saída não é sucesso")


if __name__ == "__main__":
    unittest.main()


class ComandoMudouTest(Base):
    def test_concluido_com_comando_alterado_vira_reconferir_sem_reescrever_a_spec(self):
        self.s.aprovar(self.vault, "python3 checa.py")
        self.s.verificar(self.vault, self.spec, ca="CA01")
        escrever(self.spec, ler(self.spec).replace("`python3 checa.py`", "`python3 checa.py --tudo`"))
        antes = ler(self.spec)
        cr = {c["ca"]: c for c in self.s.situacao(self.vault)[0]["criterios"]}["CA01"]
        self.assertEqual(cr["situacao"], "reconferir")
        self.assertEqual(cr["motivo"], "comando mudou")
        self.assertIn("✅", cr.get("verificacao", "") + self.status_na_nota("CA01"), "o ✅ continua escrito na spec")
        self.assertEqual(ler(self.spec), antes, "a situação é derivada: a spec não é reescrita")
        import io
        from contextlib import redirect_stdout
        from types import SimpleNamespace
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.s.cmd(SimpleNamespace(vault=self.vault, project=None, spec=None, spec_cmd="status", json=False), None)
        self.assertIn("reconferir (comando mudou)", buf.getvalue())
