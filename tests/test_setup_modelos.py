"""Setup completo: detecção do projeto (testes, CI, linters, docs, monorepo, tipo) e modelos preenchidos por script."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.abspath(os.path.join(HERE, ".."))
SCRIPTS = os.path.join(RAIZ, "scripts")
sys.path.insert(0, SCRIPTS)


def escrever(p, t=""):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as fh:
        fh.write(t)


def ler(p):
    with open(p, encoding="utf-8") as fh:
        return fh.read()


class DetectarTest(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp(prefix="detectar-")
        import detectar
        self.det = detectar

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def test_cli_python_com_pytest_ci_ruff_e_docs(self):
        escrever(self.d + "/pyproject.toml", '[project]\nname = "app-cli"\n[project.scripts]\napp-cli = "app_cli.__main__:main"\n'
                                             "[tool.pytest.ini_options]\ntestpaths = [\"tests\"]\n[tool.ruff]\nline-length = 100\n")
        escrever(self.d + "/tests/test_nucleo.py", "def test_x():\n    pass\n")
        escrever(self.d + "/.github/workflows/ci.yml", "on: push\n")
        escrever(self.d + "/docs/arquitetura.md", "# a\n")
        escrever(self.d + "/README.md", "# app-cli\n")
        r = self.det.detectar(self.d)
        self.assertEqual(r["tipo_sugerido"], "cli")
        self.assertIn("python", r["linguagens"])
        self.assertIn("pytest", [t["ferramenta"] for t in r["testes"]])
        self.assertEqual(r["verificacao_sugerida"], "python3 -m pytest -q")
        self.assertIn(".github/workflows/ci.yml", r["ci"])
        self.assertIn("ruff", r["linters"])
        self.assertIn("README.md", r["docs"])
        self.assertIn("docs/", r["docs"])
        self.assertFalse(r["monorepo"])

    def test_mobile_flutter(self):
        escrever(self.d + "/pubspec.yaml", "name: app_loja\ndependencies:\n  flutter:\n    sdk: flutter\n")
        escrever(self.d + "/test/widget_test.dart", "void main() {}\n")
        escrever(self.d + "/analysis_options.yaml", "include: package:flutter_lints/flutter.yaml\n")
        r = self.det.detectar(self.d)
        self.assertEqual(r["tipo_sugerido"], "mobile")
        self.assertEqual(r["verificacao_sugerida"], "flutter test")
        self.assertIn("flutter analyze", r["linters"])

    def test_web_com_banco_e_monorepo(self):
        escrever(self.d + "/package.json", json.dumps({"name": "loja", "private": True, "workspaces": ["apps/*", "packages/*"],
                                                       "scripts": {"test": "vitest run", "lint": "eslint ."},
                                                       "devDependencies": {"vitest": "1", "eslint": "8"}}))
        escrever(self.d + "/apps/web/package.json", json.dumps({"name": "web", "dependencies": {"next": "14", "@prisma/client": "5"}}))
        escrever(self.d + "/apps/web/prisma/schema.prisma", "datasource db { provider = \"postgresql\" }\n")
        escrever(self.d + "/packages/ui/package.json", json.dumps({"name": "ui"}))
        r = self.det.detectar(self.d)
        self.assertTrue(r["monorepo"])
        self.assertEqual(sorted(r["pacotes"]), ["apps/web", "packages/ui"])
        self.assertEqual(r["tipo_sugerido"], "web-banco")
        self.assertEqual(r["verificacao_sugerida"], "npm test")
        self.assertIn("eslint", r["linters"])

    def test_vazio_nao_inventa(self):
        r = self.det.detectar(self.d)
        self.assertEqual(r["tipo_sugerido"], "desconhecido")
        self.assertEqual(r["verificacao_sugerida"], "")
        self.assertEqual(r["testes"], [])

    def test_cli_json(self):
        escrever(self.d + "/go.mod", "module x\n")
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "detectar.py"), self.d, "--json"], capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(json.loads(r.stdout)["verificacao_sugerida"], "go test ./...")


class ModelosTest(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp(prefix="modelos-")
        import modelos
        self.m = modelos

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def test_biblioteca_tem_os_tres_apps_e_os_oito_documentos(self):
        ids = {x["id"] for x in self.m.listar()}
        for tipo in ("mobile", "web-banco", "cli"):
            for parte in ("estrutura", "spec-inicial", "teste", "verificacao"):
                self.assertIn(f"app/{tipo}/{parte}", ids)
        for doc in ("readme", "visao-geral", "decisao", "rfc", "onboarding", "runbook", "api", "changelog"):
            self.assertIn(f"doc/{doc}", ids)

    def test_todo_documento_tem_fonte_de_verdade_e_data_de_conferencia(self):
        for x in self.m.listar():
            if x["id"].startswith("doc/"):
                txt = ler(x["arquivo"])
                self.assertIn("fonte-de-verdade:", txt, x["id"])
                self.assertIn("conferido-em:", txt, x["id"])

    def test_spec_inicial_de_cada_app_e_lida_pelo_motor_de_verificacao(self):
        import specs
        for tipo in ("mobile", "web-banco", "cli"):
            txt = ler(self.m.achar("app/" + tipo + "/spec-inicial")["arquivo"])
            crit = specs.parse_criterios(txt)
            self.assertGreaterEqual(len(crit), 2, tipo)
            self.assertTrue(any(c["tipo"] == "comando" for c in crit), tipo)

    def test_preenche_e_marca_o_que_falta_sem_chutar(self):
        dest = os.path.join(self.d, "README.md")
        r = self.m.preencher("doc/readme", {"projeto": "app-loja", "descricao": "Loja de exemplo.", "comando_teste": "npm test"}, dest)
        txt = ler(dest)
        self.assertIn("# app-loja", txt)
        self.assertIn("npm test", txt)
        self.assertIn("[NEEDS CLARIFICATION: comando_rodar]", txt)
        self.assertIn("comando_rodar", r["faltando"])
        self.assertNotIn("{{", txt)
        self.assertRegex(txt, r"conferido-em: \d{4}-\d{2}-\d{2}")

    def test_nunca_sobrescreve(self):
        dest = os.path.join(self.d, "README.md")
        escrever(dest, "meu readme\n")
        with self.assertRaises(FileExistsError):
            self.m.preencher("doc/readme", {"projeto": "x"}, dest)
        self.assertEqual(ler(dest), "meu readme\n")

    def test_modelo_do_vault_vence(self):
        vault = os.path.join(self.d, "AppSecondBrain")
        escrever(vault + "/_secondbrain.md", "---\nschema: 2\n---\n")
        escrever(vault + "/templates/runbook.md", "# Meu runbook de {{servico}}\n")
        dest = os.path.join(self.d, "rb.md")
        r = self.m.preencher("doc/runbook", {"servico": "pagamentos"}, dest, vault=vault)
        self.assertEqual(ler(dest), "# Meu runbook de pagamentos\n")
        self.assertTrue(r["do_vault"])

    def test_conferir_acusa_chave_aberta_e_documento_sem_fonte(self):
        escrever(self.d + "/a.md", "---\nfonte-de-verdade: código\nconferido-em: 2026-01-01\n---\n# ok\n")
        escrever(self.d + "/b.md", "# sem fonte {{x}}\n[NEEDS CLARIFICATION: y]\n")
        achados = self.m.conferir([self.d + "/a.md", self.d + "/b.md"], documentos=True)
        self.assertEqual(achados[self.d + "/a.md"], [])
        txt = " ".join(achados[self.d + "/b.md"])
        self.assertIn("{{x}}", txt)
        self.assertIn("NEEDS CLARIFICATION", txt)
        self.assertIn("fonte-de-verdade", txt)

    def test_cli_preenche_com_respostas_em_json(self):
        resp = os.path.join(self.d, "r.json")
        escrever(resp, json.dumps({"projeto": "app-cli", "pacote": "app_cli", "funcionalidade": "Somar", "criterio_1": "soma dois números",
                                   "classe_teste": "SomarTest"}))
        dest = os.path.join(self.d, "tests", "test_somar.py")
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "modelos.py"), "preencher", "app/cli/teste", "--respostas", resp,
                            "--destino", dest], capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        compile(ler(dest), dest, "exec")          # o esqueleto preenchido é Python válido
        r = subprocess.run([sys.executable, "-I", os.path.join(SCRIPTS, "modelos.py"), "preencher", "app/cli/teste", "--respostas", resp,
                            "--destino", dest], capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 1, "segunda vez: já existe, não sobrescreve")


if __name__ == "__main__":
    unittest.main()


class DetectarSubprojetosTest(unittest.TestCase):
    """Projetos com os apps em subpastas (até 2 níveis), Makefile com `test:`, Go/Python/Maven fora da raiz."""
    def setUp(self):
        self.d = tempfile.mkdtemp(prefix="detectar-sub-")
        import detectar
        self.det = detectar

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def sub(self, r):
        return {s["pasta"]: s for s in r["subprojetos"]}

    def test_flutter_e_node_em_pastas_irmas(self):
        escrever(self.d + "/mobile/pubspec.yaml", "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n")
        escrever(self.d + "/backend/package.json", json.dumps({"name": "api", "scripts": {"test": "vitest run"}, "devDependencies": {"vitest": "1"}}))
        r = self.det.detectar(self.d)
        s = self.sub(r)
        self.assertEqual(s["mobile"]["verificacao"], "cd mobile && flutter test")
        self.assertEqual(s["backend"]["verificacao"], "cd backend && npm test")
        self.assertTrue(r["monorepo"])
        self.assertNotEqual(r["tipo_sugerido"], "desconhecido")
        self.assertTrue(r["verificacao_sugerida"])

    def test_dois_apps_flutter_irmaos(self):
        for n in ("app-a", "app-b"):
            escrever(self.d + f"/{n}/pubspec.yaml", "name: x\ndependencies:\n  flutter:\n    sdk: flutter\n")
        r = self.det.detectar(self.d)
        self.assertEqual(r["tipo_sugerido"], "mobile")
        self.assertTrue(r["monorepo"])
        self.assertEqual(len(r["subprojetos"]), 2)

    def test_makefile_com_alvo_test(self):
        escrever(self.d + "/Makefile", "build:\n\tcc x.c\n\ntest:\n\t./rodar-testes.sh\n")
        r = self.det.detectar(self.d)
        self.assertEqual(r["verificacao_sugerida"], "make test")
        escrever(self.d + "/Makefile", "build:\n\tcc x.c\n")
        self.assertEqual(self.det.detectar(self.d)["verificacao_sugerida"], "")

    def test_go_e_python_em_subpastas(self):
        escrever(self.d + "/ponte/go.mod", "module ponte\n")
        escrever(self.d + "/servico/pyproject.toml", "[project]\nname = 'servico'\n[tool.pytest.ini_options]\n")
        r = self.det.detectar(self.d)
        s = self.sub(r)
        self.assertEqual(s["ponte"]["verificacao"], "cd ponte && go test ./...")
        self.assertEqual(s["servico"]["verificacao"], "cd servico && python3 -m pytest -q")
        self.assertIn("go", r["linguagens"])
        self.assertIn("python", r["linguagens"])

    def test_maven_em_subpasta_funda_e_pesado(self):
        escrever(self.d + "/backend/modulo-api/pom.xml", "<project/>\n")
        r = self.det.detectar(self.d)
        s = self.sub(r)
        self.assertEqual(s["backend/modulo-api"]["verificacao"], "cd backend/modulo-api && mvn -q test")
        self.assertTrue(s["backend/modulo-api"]["pesado"])

    def test_ignora_dependencias_vault_e_build(self):
        for p in ("node_modules/lib", "build/out", ".dart_tool/x", "venv/lib", "AppSecondBrain/x", ".git/x"):
            escrever(self.d + f"/{p}/package.json", json.dumps({"name": "x", "scripts": {"test": "jest"}}))
        escrever(self.d + "/app/package.json", json.dumps({"name": "app", "scripts": {"test": "jest"}, "devDependencies": {"jest": "1"}}))
        r = self.det.detectar(self.d)
        self.assertEqual([s["pasta"] for s in r["subprojetos"]], ["app"])
        self.assertFalse(r["monorepo"])

    def test_arvore_grande_tem_limite(self):
        for i in range(60):
            for j in range(20):
                os.makedirs(os.path.join(self.d, f"d{i}", f"e{j}"), exist_ok=True)
        import time
        t0 = time.monotonic()
        self.det.detectar(self.d)
        self.assertLess(time.monotonic() - t0, 3)
        self.assertLessEqual(self.det.MAX_PASTAS, 1000)


class DetectarSegundaRodadaTest(unittest.TestCase):
    """Maven multimódulo e profundo, Flutter em subpasta com android/ios, tipo de projeto misto."""
    def setUp(self):
        self.d = tempfile.mkdtemp(prefix="detectar-r2-")
        import detectar
        self.det = detectar

    def tearDown(self):
        shutil.rmtree(self.d, ignore_errors=True)

    def sub(self, r):
        return {s["pasta"]: s for s in r["subprojetos"]}

    def test_maven_a_tres_niveis(self):
        escrever(self.d + "/servicos/backend/api/pom.xml", "<project/>\n")
        s = self.sub(self.det.detectar(self.d))
        self.assertEqual(s["servicos/backend/api"]["verificacao"], "cd servicos/backend/api && mvn -q test")
        self.assertTrue(s["servicos/backend/api"]["pesado"])

    def test_pom_multimodulo_vira_um_subprojeto_so(self):
        escrever(self.d + "/backend/pom.xml", "<project><modules><module>modulo-api</module><module>modulo-web</module></modules></project>\n")
        escrever(self.d + "/backend/modulo-api/pom.xml", "<project/>\n")
        escrever(self.d + "/backend/modulo-web/pom.xml", "<project/>\n")
        s = self.sub(self.det.detectar(self.d))
        self.assertEqual(list(s), ["backend"])
        self.assertEqual(s["backend"]["verificacao"], "cd backend && mvn -q test")

    def test_flutter_em_subpasta_com_plataformas_e_um_comando_por_pasta(self):
        escrever(self.d + "/app/pubspec.yaml", "name: app\nenvironment:\n  sdk: '>=3.0.0 <4.0.0'\ndependencies:\n  flutter:\n    sdk: flutter\n")
        escrever(self.d + "/app/test/widget_test.dart", "void main() {}\n")
        escrever(self.d + "/app/android/build.gradle", "// gerado\n")
        escrever(self.d + "/app/android/app/build.gradle", "// gerado\n")
        escrever(self.d + "/api/package.json", json.dumps({"name": "api", "scripts": {"test": "jest"}, "devDependencies": {"jest": "1"}}))
        escrever(self.d + "/servidor/pom.xml", "<project/>\n")
        r = self.det.detectar(self.d)
        s = self.sub(r)
        self.assertEqual(sorted(s), ["api", "app", "servidor"], "android/ do app Flutter não é subprojeto")
        self.assertEqual(s["app"]["verificacao"], "cd app && flutter test")
        self.assertEqual(s["api"]["verificacao"], "cd api && npm test")
        self.assertEqual(s["servidor"]["verificacao"], "cd servidor && mvn -q test")

    def test_dart_puro_em_subpasta_com_test(self):
        escrever(self.d + "/pacote/pubspec.yaml", "name: pacote\nenvironment:\n  sdk: '>=3.0.0 <4.0.0'\n")
        escrever(self.d + "/pacote/test/a_test.dart", "void main() {}\n")
        self.assertEqual(self.sub(self.det.detectar(self.d))["pacote"]["verificacao"], "cd pacote && dart test")

    def test_tipo_misto_vira_monorepo_com_a_lista_de_tipos(self):
        escrever(self.d + "/mobile/pubspec.yaml", "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n")
        escrever(self.d + "/backend/package.json", json.dumps({"name": "api", "dependencies": {"express": "4", "pg": "8"},
                                                               "scripts": {"test": "jest"}, "devDependencies": {"jest": "1"}}))
        r = self.det.detectar(self.d)
        self.assertEqual(r["tipo_sugerido"], "monorepo")
        self.assertEqual(r["tipos"], ["mobile", "web-banco"])
        self.assertTrue(r["monorepo"])


class DetectarRaizMultimoduloTest(unittest.TestCase):
    def test_pom_multimodulo_na_raiz(self):
        import detectar
        d = tempfile.mkdtemp(prefix="detectar-mm-")
        try:
            escrever(d + "/pom.xml", "<project><modules><module>nucleo</module></modules></project>\n")
            escrever(d + "/nucleo/pom.xml", "<project/>\n")
            r = detectar.detectar(d)
            self.assertEqual(r["verificacao_sugerida"], "mvn -q test")
            self.assertEqual(r["subprojetos"], [], "os módulos são cobertos pelo mvn da raiz")
            self.assertTrue(r["testes"][0]["pesado"])
        finally:
            shutil.rmtree(d, ignore_errors=True)
