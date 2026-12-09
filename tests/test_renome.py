"""Renomeio do produto para CEMV (0.10.0): o vault continua SecondBrain; aliases `secondbrain-*`; dados migram por cópia."""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.abspath(os.path.join(HERE, ".."))
SCRIPTS = os.path.join(RAIZ, "scripts")

# O que pode continuar com o nome antigo. Cada linha diz por quê.
EXCECOES_ARQUIVO = (
    "CHANGELOG.md",                     # histórico: as versões antigas se chamavam SecondBrain
    "docs/EXECUCAO-CEMV.md",            # diário da evolução (histórico)
    "docs/PENDENCIAS-CEMV.md",          # registro histórico das decisões
    "evals/GATILHOS.md",                # frases que usuários diziam ("faz backup do secondbrain") continuam sendo gatilho
    "gui/secondbrain_gui.py",           # invólucro do nome antigo (alias)
    "tests/test_renome.py",             # este teste lista as exceções
    "tests/test_guard.py",              # a guarda precisa continuar aceitando o nome antigo como nome próprio
)
EXCECOES_PREFIXO = ("skills/secondbrain-",)        # skills-alias finas, até a 1.0
EXCECOES_TRECHO = [
    r"[A-Za-z{}*.\]\[-]+SecondBrain\b",          # pasta do vault: {Projeto}SecondBrain, *SecondBrain, GlobalSecondBrain, ProjASecondBrain
    r"_secondbrain\\?\.md",                      # manifesto do vault (o nome do arquivo não muda), também em regex
    r"\[\[_secondbrain\]\]",                      # link para o manifesto do vault
    r"backups-secondbrain",                      # pasta de backups do usuário (antiga) que a busca e o backup pulam
    r"state\}/secondbrain",                      # estado antigo do backup, lido como reserva
    r"\(\"cemv\", \"secondbrain\"\)",              # pares novo/antigo (pasta de dados, chave do plugin instalado)
    r"\bSECONDBRAIN_(?:[A-Z_]+|<nome>|\"|\*)",      # variáveis antigas, aceitas como reserva das CEMV_*
    r"\.local/share/secondbrain",                # pasta de dados antiga: lida como reserva e migrada por cópia
    r"\"share\", \"secondbrain\"",               # idem, montada em partes
    r"\.?secondbrain-backup",                    # formato do backup no HD (marca e pasta) e unidades systemd antigas
    r"io\.github\.eltobsjr\.SecondBrain",        # atalho antigo, removível pelo instalador
    r"secondbrain_gui(\.py)?",                   # invólucro do nome antigo da interface
    r"secondbrain@secondbrain",                  # instalação antiga, citada na migração
    r"eltobsjr/secondbrain",                     # repositório antigo, citado na migração (o GitHub redireciona)
    r"\"secondbrain-\"",                         # prefixo das skills-alias, no código
    r"/?secondbrain-\*",                         # o conjunto dos aliases, citado na documentação
    r"[\"']SecondBrain[\"']",                   # sufixo das pastas de vault, no código ("…SecondBrain")
    r"\bantes SecondBrain\b",                    # "CEMV (antes SecondBrain)"
    r"\bvault SecondBrain\b",                    # o vault mantém o nome
    r"\"secondbrain\", \"cemv\"",                # nomes próprios da guarda de publicação
    r"'secondbrain'",                            # idem, nos testes da guarda
    r"\bsecondbrain-(?:analyze|audit|backup|board|context|decision|devtrack|feature|learn|onboarding|patterns|postmortem|readme|recall|release|resume|rfc|setup|standup)\b(?=.*alias)",
]
TEXTO = (".py", ".md", ".sh", ".json", ".yml", ".yaml", ".txt", ".toml", ".desktop", ".svg", "")


def escrever(p, t=""):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as fh:
        fh.write(t)


def ler(p):
    with open(p, encoding="utf-8") as fh:
        return fh.read()


class SemNomeAntigoTest(unittest.TestCase):
    def test_nome_antigo_so_nas_excecoes(self):
        arqs = subprocess.run(["git", "-C", RAIZ, "ls-files"], capture_output=True, text=True, check=True).stdout.split("\n")
        arqs += subprocess.run(["git", "-C", RAIZ, "ls-files", "--others", "--exclude-standard"], capture_output=True, text=True).stdout.split("\n")
        sobras = []
        for a in sorted({x for x in arqs if x}):
            if a in EXCECOES_ARQUIVO or a.startswith(EXCECOES_PREFIXO) or not a.endswith(TEXTO) or not os.path.isfile(os.path.join(RAIZ, a)):
                continue
            if re.search(r"secondbrain", a, re.I) and not any(re.search(e, a) for e in EXCECOES_TRECHO):
                sobras.append(f"{a} (nome do arquivo)")
            try:
                linhas = ler(os.path.join(RAIZ, a)).splitlines()
            except UnicodeDecodeError:
                continue
            for n, ln in enumerate(linhas, 1):
                limpo = ln
                for e in EXCECOES_TRECHO:
                    limpo = re.sub(e, "", limpo)
                if re.search(r"secondbrain", limpo, re.I):
                    sobras.append(f"{a}:{n}: {ln.strip()[:110]}")
        self.assertEqual(sobras, [], "nome antigo fora das exceções:\n" + "\n".join(sobras[:60]))


class PluginTest(unittest.TestCase):
    def test_nome_versao_e_links(self):
        pj = json.loads(ler(os.path.join(RAIZ, ".claude-plugin", "plugin.json")))
        mk = json.loads(ler(os.path.join(RAIZ, ".claude-plugin", "marketplace.json")))
        pk = json.loads(ler(os.path.join(RAIZ, "package.json")))
        self.assertEqual((pj["name"], pk["name"], mk["name"], mk["plugins"][0]["name"]), ("cemv",) * 4)
        self.assertEqual({pj["version"], pk["version"], mk["plugins"][0]["version"]}, {"0.10.2"})
        self.assertIn("github.com/eltobsjr/cemv", pj["repository"])
        self.assertIn("/plugin install cemv@cemv", ler(os.path.join(RAIZ, "README.md")))

    def test_skills_cemv_e_aliases_finos(self):
        base = os.path.join(RAIZ, "skills")
        cemv = sorted(d for d in os.listdir(base) if d.startswith("cemv-"))
        alias = sorted(d for d in os.listdir(base) if d.startswith("secondbrain-"))
        self.assertEqual(len(cemv), 19)
        self.assertEqual([a.replace("secondbrain-", "cemv-") for a in alias], cemv, "um alias para cada skill")
        self.assertEqual(sorted(os.listdir(base)), sorted(cemv + alias), "nada além das skills e dos aliases")
        for d in cemv:
            fm = re.match(r"---\n(.*?)\n---", ler(os.path.join(base, d, "SKILL.md")), re.S).group(1)
            self.assertIn(f"name: {d}\n", fm + "\n")
        for a in alias:
            txt = ler(os.path.join(base, a, "SKILL.md"))
            fm, corpo = re.match(r"---\n(.*?)\n---\n(.*)", txt, re.S).groups()
            self.assertIn("disable-model-invocation: true", fm, a + ": alias não pode gastar descrição no contexto")
            self.assertIn(f"name: {a}\n", fm + "\n")
            alvo = a.replace("secondbrain-", "cemv-")
            self.assertIn(f"/{alvo}", corpo)
            self.assertIn(f"../{alvo}/SKILL.md", corpo)
            self.assertLessEqual(len([x for x in corpo.splitlines() if x.strip()]), 4, a + ": alias fino")


class DadosTest(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="renome-")
        self._env = {k: os.environ.get(k) for k in ("HOME", "CEMV_XMEM_DB", "SECONDBRAIN_XMEM_DB", "CEMV_DADOS", "SECONDBRAIN_DADOS")}
        for k in self._env:
            os.environ.pop(k, None)
        os.environ["HOME"] = self.home
        sys.path.insert(0, SCRIPTS)
        sys.modules.pop("_vault", None)
        import _vault
        self.v = _vault
        self.novo = os.path.join(self.home, ".local/share/cemv")
        self.antigo = os.path.join(self.home, ".local/share/secondbrain")

    def tearDown(self):
        for k, v in self._env.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v
        shutil.rmtree(self.home, ignore_errors=True)

    def test_caminho_de_dado_novo_com_reserva_no_antigo(self):
        self.assertEqual(self.v.dado("xmem.db"), os.path.join(self.novo, "xmem.db"))
        escrever(os.path.join(self.antigo, "xmem.db"), "x")
        self.assertEqual(self.v.dado("xmem.db"), os.path.join(self.antigo, "xmem.db"), "o antigo vale enquanto o novo não existe")
        escrever(os.path.join(self.novo, "xmem.db"), "y")
        self.assertEqual(self.v.dado("xmem.db"), os.path.join(self.novo, "xmem.db"))

    def test_variaveis_novas_com_reserva_nas_antigas(self):
        os.environ["SECONDBRAIN_XMEM_DB"] = "/tmp/antigo.db"
        self.assertEqual(self.v.env("XMEM_DB"), "/tmp/antigo.db")
        os.environ["CEMV_XMEM_DB"] = "/tmp/novo.db"
        self.assertEqual(self.v.env("XMEM_DB"), "/tmp/novo.db")

    def test_migrar_dados_mostra_o_plano_e_so_copia_com_sim(self):
        escrever(os.path.join(self.antigo, "xmem.db"), "banco")
        escrever(os.path.join(self.antigo, "provas", "a.json"), "{}")
        escrever(os.path.join(self.novo, "aprovacoes.json"), "novo")
        escrever(os.path.join(self.antigo, "aprovacoes.json"), "antigo")
        env = dict(os.environ, HOME=self.home)
        xm = os.path.join(SCRIPTS, "xmem.py")
        r = subprocess.run([sys.executable, "-I", xm, "auto", "migrar-dados"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("xmem.db", r.stdout)
        self.assertFalse(os.path.exists(os.path.join(self.novo, "xmem.db")), "sem --sim nada é copiado")
        r = subprocess.run([sys.executable, "-I", xm, "auto", "migrar-dados", "--sim"], env=env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(ler(os.path.join(self.novo, "xmem.db")), "banco")
        self.assertTrue(os.path.isfile(os.path.join(self.novo, "provas", "a.json")))
        self.assertEqual(ler(os.path.join(self.novo, "aprovacoes.json")), "novo", "nunca sobrescreve o que já existe no novo")
        self.assertEqual(ler(os.path.join(self.antigo, "xmem.db")), "banco", "nunca apaga o antigo")


class InstalacaoTest(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp(prefix="renome-inst-")
        self.env = dict(os.environ, HOME=self.home, CEMV_BIN="")

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def run_(self, *a):
        return subprocess.run(["bash", os.path.join(SCRIPTS, "install-tools.sh"), *a], env=self.env, capture_output=True, text=True, timeout=120)

    def test_instala_no_caminho_novo_e_mantem_o_antigo(self):
        r = self.run_()
        self.assertEqual(r.returncode, 0, r.stderr)
        novo = os.path.join(self.home, ".local/share/cemv/bin")
        antigo = os.path.join(self.home, ".local/share/secondbrain/bin")
        self.assertTrue(os.path.isfile(os.path.join(novo, "xmem.py")))
        self.assertTrue(os.path.isfile(os.path.join(antigo, "xmem.py")), "skills antigas e o systemd ainda chamam o caminho antigo")
        self.assertTrue(os.path.isfile(os.path.join(novo, "gui", "cemv_gui.py")))
        apps = os.path.join(self.home, ".local/share/applications")
        self.assertTrue(os.path.isfile(os.path.join(apps, "io.github.eltobsjr.CEMV.desktop")))
        self.assertIn("cemv_gui.py", ler(os.path.join(apps, "io.github.eltobsjr.CEMV.desktop")))
        self.assertEqual(self.run_("--check").returncode, 0)

    def test_antigo_existente_e_atualizado_e_o_atalho_antigo_so_sai_com_pedido(self):
        antigo = os.path.join(self.home, ".local/share/secondbrain/bin")
        escrever(os.path.join(antigo, "xmem.py"), "# versão velha\n")
        apps = os.path.join(self.home, ".local/share/applications")
        escrever(os.path.join(apps, "io.github.eltobsjr.SecondBrain.desktop"), "[Desktop Entry]\n")
        self.assertEqual(self.run_().returncode, 0)
        self.assertNotIn("versão velha", ler(os.path.join(antigo, "xmem.py")))
        self.assertTrue(os.path.isfile(os.path.join(apps, "io.github.eltobsjr.SecondBrain.desktop")), "sem pedido, nada é removido")
        r = self.run_("--limpar-antigo")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertFalse(os.path.exists(os.path.join(apps, "io.github.eltobsjr.SecondBrain.desktop")))
        self.assertTrue(os.path.isfile(os.path.join(antigo, "xmem.py")), "a cópia antiga das ferramentas fica (skills antigas)")


class BackupUnidadesTest(unittest.TestCase):
    def test_limpar_antigo_tira_so_as_unidades_antigas(self):
        home = tempfile.mkdtemp(prefix="renome-un-")
        try:
            un = os.path.join(home, "units")
            env = dict(os.environ, HOME=home, CEMV_UNIT_DIR=un)
            ib = os.path.join(SCRIPTS, "install-backup.sh")
            for nome in ("secondbrain-backup.service", "secondbrain-backup.path"):
                escrever(os.path.join(un, nome), "[Unit]\n")
            r = subprocess.run(["bash", ib, "install"], env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertIn("unidades antigas", r.stdout, "avisa que as antigas continuam")
            self.assertTrue(os.path.isfile(os.path.join(un, "cemv-backup.path")))
            self.assertIn("%h/.local/share/cemv/backup.sh", ler(os.path.join(un, "cemv-backup.service")))
            r = subprocess.run(["bash", ib, "--limpar-antigo"], env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertFalse(os.path.exists(os.path.join(un, "secondbrain-backup.path")))
            self.assertTrue(os.path.isfile(os.path.join(un, "cemv-backup.path")), "as unidades novas ficam")
            self.assertTrue(os.path.isfile(os.path.join(un, "cemv-backup.service")))
        finally:
            shutil.rmtree(home, ignore_errors=True)


class IntegracaoTest(unittest.TestCase):
    def test_gui_invólucro_backup_e_guarda(self):
        inv = ler(os.path.join(RAIZ, "gui", "secondbrain_gui.py"))
        self.assertIn("cemv_gui", inv)
        self.assertLess(len(inv.splitlines()), 20)
        ib = ler(os.path.join(SCRIPTS, "install-backup.sh"))
        self.assertIn("cemv-backup.service", ib)
        self.assertIn("--limpar-antigo", ib, "as unidades antigas só saem com pedido")
        g = ler(os.path.join(SCRIPTS, "guard_publico.py"))
        self.assertIn("rev-parse --show-toplevel", g, "o hook instalado acha a guarda mesmo com a pasta renomeada")
        for h in ("session-start.sh", "session-end.sh", "post-edit.sh"):
            t = ler(os.path.join(RAIZ, "hooks", h))
            self.assertIn(".local/share/cemv/bin", t, h)
            self.assertIn(".local/share/secondbrain/bin", t, h + ": reserva no caminho antigo")
        for p in ("cemv-icon.svg", "cemv-mark.svg"):
            self.assertTrue(os.path.isfile(os.path.join(RAIZ, "assets", "logo", p)), p)


if __name__ == "__main__":
    unittest.main()
