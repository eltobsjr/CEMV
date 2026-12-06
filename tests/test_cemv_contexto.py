"""C, E e M do CEMV: contexto com orçamento fixo (specs, testes afetados, precedentes), precedentes que respeitam a
política de privacidade, spec viva do sistema e erro que vira aprendizado PROPOSTO."""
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
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def ler(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def manifest(crossmem="completo", sens="normal"):
    return (f"---\nschema: 2\nsensibilidade: {sens}\ncrossmem: {crossmem}\nhooks: true\nmodulos: [features, decisoes]\n"
            "papeis:\n  features: features/\n  decisoes: decisions/\n  estado: ESTADO.md\n---\n\n# m\n")


DECISAO = "---\ntipo: decisao\ndata: 2026-10-01\nstatus: aceita\n---\n\n# 001 — Paginação por cursor na listagem\n\nUsamos paginação por cursor com índice composto; offset ficou lento acima de 10 mil linhas. SEGREDO-DO-TRECHO\n"
SPEC = """---
tipo: feature
data: 2026-12-01
status: em andamento
---

# 002 — Listagem paginada

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | A listagem pagina de 20 em 20 | `python3 checa.py` | 🔲 Pendente |
| CA02 | A listagem mostra o total | `python3 -c 'print(3)'` | 🔲 Pendente |

## Arquivos por critério

- CA01: src/lista.py
"""


class CemvContextoTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="cemv-ctx-")
        cls._env = {k: os.environ.get(k) for k in ("HOME", "SECONDBRAIN_XMEM_DB", "SECONDBRAIN_SEM_USO")}
        os.environ.update(HOME=cls.home, SECONDBRAIN_XMEM_DB=os.path.join(cls.home, "xmem.db"), SECONDBRAIN_SEM_USO="1")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "board", "specs"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.specs = importlib.import_module("specs")
        cls.proj = os.path.join(cls.home, "dev/app-loja")
        cls.v = os.path.join(cls.proj, "AppLojaSecondBrain")
        write(cls.v + "/_secondbrain.md", manifest())
        write(cls.v + "/ESTADO.md", "---\ntipo: estado\natualizado: 2026-12-01\n---\n\n# Estado\n\n## Próximo passo\nPaginação da listagem\n")
        cls.spec = cls.v + "/features/002 - Listagem paginada.md"
        write(cls.spec, SPEC)
        write(cls.proj + "/checa.py", "print('ok')\n")
        write(cls.proj + "/src/lista.py", "x = 1\n")
        write(cls.proj + "/tests/test_lista.py", "def test_x():\n    pass\n")
        for nome, pol in (("app-aberto", "completo"), ("app-restrito", "titulos"), ("app-oculto", "nenhum")):
            v = os.path.join(cls.home, "dev", nome, nome.title().replace("-", "") + "SecondBrain")
            write(v + "/_secondbrain.md", manifest(crossmem=pol))
            write(v + "/decisions/001 - Paginação por cursor.md", DECISAO.replace("SEGREDO-DO-TRECHO", f"trecho-de-{nome}"))
        subprocess.run(["git", "init", "-q", cls.proj], check=True)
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

    # ---------------------------------------------------------------- precedentes (esbarrão 8)
    def test_precedente_de_vault_restrito_so_titulo_e_link(self):
        d = self.xmem.precedentes(self.c, "paginação por cursor na listagem", "app-loja")
        por = {p["projeto"]: p for p in d}
        self.assertIn("app-aberto", por)
        self.assertIn("app-restrito", por)
        self.assertNotIn("app-oculto", por, "vault `nenhum` não aparece")
        self.assertNotIn("app-loja", por, "o projeto atual não é precedente de si mesmo")
        self.assertIn("trecho-de-app-aberto", por["app-aberto"]["trecho"])
        self.assertEqual(por["app-restrito"]["trecho"], "", "de vault `titulos` nunca sai trecho")
        self.assertTrue(por["app-restrito"]["ref"].startswith("app-restrito:"))
        self.assertTrue(por["app-restrito"]["titulo"])

    def test_precedentes_cli_texto_nao_vaza_trecho_restrito(self):
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_precedentes(SimpleNamespace(tema="paginação por cursor", project_atual="app-loja", limit=5, json=False), self.c)
        out = buf.getvalue()
        self.assertIn("trecho-de-app-aberto", out)
        self.assertNotIn("trecho-de-app-restrito", out)
        self.assertIn("app-restrito:", out)

    # ---------------------------------------------------------------- contexto com orçamento fixo
    def hook(self, max_chars=1500):
        buf = io.StringIO()
        with redirect_stdout(buf):
            self.xmem.cmd_hook_context(SimpleNamespace(cwd=self.proj, max_chars=max_chars), self.c)
        return buf.getvalue()

    def test_hook_traz_specs_afetados_e_precedentes_dentro_do_orcamento(self):
        write(self.proj + "/src/lista.py", "x = 2\n")          # mudança sem commit (repositório sem commits: tudo é novo)
        out = self.hook(max_chars=3000)
        self.assertIn("Specs:", out)
        self.assertIn("2 pendente", out)
        self.assertIn("Mudanças sem commit afetam:", out)
        self.assertIn("CA01", out)
        self.assertIn("Precedentes em outros projetos:", out)
        self.assertNotIn("trecho-de-app-restrito", out)
        self.assertNotIn("scripts/xmem.py", out, "o caminho do repositório do plugin não existe no projeto do usuário")
        self.assertLessEqual(len(self.hook(max_chars=700)), 702)

    # ---------------------------------------------------------------- spec viva do sistema
    def test_sistema_lista_so_o_comportamento_provado(self):
        self.specs.aprovar(self.v, "python3 checa.py")
        self.specs.verificar(self.v, self.spec, ca="CA01")
        txt = self.specs.rascunho_sistema(self.v)
        self.assertIn("A listagem pagina de 20 em 20", txt)
        self.assertNotIn("A listagem mostra o total", txt, "pendente não é comportamento do sistema")
        self.assertNotIn("checa.py", txt, "comportamento, não implementação")
        self.assertLessEqual(len(txt.splitlines()), self.specs.SISTEMA_MAX_LINHAS + 6)
        write(self.spec, SPEC)

    def test_sistema_so_grava_com_sim(self):
        env = dict(os.environ)
        xm = os.path.join(SCRIPTS, "xmem.py")
        r = subprocess.run([sys.executable, "-I", xm, "spec", "sistema", "--vault", self.v], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(os.path.exists(self.v + "/SISTEMA.md"))
        r = subprocess.run([sys.executable, "-I", xm, "spec", "sistema", "--vault", self.v, "--gravar", "--sim"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("tipo: sistema", ler(self.v + "/SISTEMA.md"))
        os.remove(self.v + "/SISTEMA.md")

    # ---------------------------------------------------------------- erro vira aprendizado proposto
    def test_regressao_propoe_aprendizado_sem_gravar_memoria(self):
        self.specs.aprovar(self.v, "python3 checa.py")
        self.specs.verificar(self.v, self.spec, ca="CA01")
        write(self.proj + "/checa.py", "import sys\nprint('quebrou')\nsys.exit(1)\n")
        r = self.specs.verificar(self.v, self.spec, ca="CA01")[0]
        self.assertEqual(r["resultado"], "falhou")
        self.assertIn("/learn", r["aprendizado_proposto"])
        self.assertFalse(os.path.exists(os.path.join(self.home, ".claude")), "nada é gravado na memória sem o sim")
        write(self.proj + "/checa.py", "print('ok')\n")
        write(self.spec, SPEC)


if __name__ == "__main__":
    unittest.main()
