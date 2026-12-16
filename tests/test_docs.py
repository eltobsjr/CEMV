"""Os números que a documentação afirma têm de bater com o repositório (a auditoria achou vários desencontros)."""
import json
import os
import re
import unittest

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))


def ler(*p):
    with open(os.path.join(RAIZ, *p), encoding="utf-8") as fh:
        return fh.read()


class DocsTest(unittest.TestCase):
    def test_numero_de_skills(self):
        n = len([d for d in os.listdir(os.path.join(RAIZ, "skills")) if d.startswith("cemv-") and os.path.isfile(os.path.join(RAIZ, "skills", d, "SKILL.md"))])
        for arq in ("README.md", "CLAUDE.md", ".claude-plugin/plugin.json", ".claude-plugin/marketplace.json"):
            achados = {int(x) for x in re.findall(r"\b(\d+) skills\b", ler(*arq.split("/")))}
            self.assertTrue(achados, f"{arq} deveria dizer quantas skills existem")
            self.assertEqual(achados, {n}, f"{arq} diz {achados}, existem {n}")

    def test_versoes_iguais(self):
        v = json.loads(ler("package.json"))["version"]
        self.assertEqual(json.loads(ler(".claude-plugin", "plugin.json"))["version"], v)
        self.assertEqual(json.loads(ler(".claude-plugin", "marketplace.json"))["plugins"][0]["version"], v)
        self.assertEqual(json.loads(ler("desktop", "tauri.conf.json"))["version"], v)
        self.assertIn(f'version = "{v}"', ler("desktop", "Cargo.toml"))
        self.assertIn(f'version = "{v}"', ler("core", "Cargo.toml"))
        ultima = re.search(r"^## \[(\d+\.\d+\.\d+(?:-rc\.\d+)?)\]", ler("CHANGELOG.md"), re.M).group(1)
        self.assertEqual(ultima, v, "a versão mais nova do CHANGELOG é a do plugin")

    def test_licenca_mit_existe_e_bate_com_o_plugin(self):
        lic = ler("LICENSE")
        self.assertTrue(lic.startswith("MIT License"))
        self.assertEqual(json.loads(ler(".claude-plugin", "plugin.json"))["license"], "MIT")

    def test_arquitetura_na_versao_atual(self):
        v = json.loads(ler("package.json"))["version"]
        self.assertIn(f"versao: {v}", ler("docs", "ARQUITETURA-MEMORIA-CRUZADA.md")[:200])

    def test_decisoes_citadas_existem_no_numero_certo(self):
        # CLAUDE.md cita o intervalo das decisões do vault local (que não está no repositório): ao menos o formato é válido
        m = re.search(r"decisions/(\d{3})` a `(\d{3})", ler("CLAUDE.md"))
        self.assertTrue(m and int(m.group(1)) < int(m.group(2)))

    def test_secoes_da_arquitetura_em_ordem(self):
        nums = re.findall(r"^## (\d+(?:\.\d+)?)[. ]", ler("docs", "ARQUITETURA-MEMORIA-CRUZADA.md"), re.M)
        chaves = [tuple(int(x) for x in n.split(".")) for n in nums]
        self.assertEqual(chaves, sorted(chaves), f"seções fora de ordem: {nums}")


if __name__ == "__main__":
    unittest.main()


class FontesTest(unittest.TestCase):
    def test_priority_nao_gera_caixas_e_skills_apontam_para_a_tabela(self):
        pri = ler("skills", "cemv-board", "SKILL.md")
        modelo = pri[pri.index("## Prioridades escritas"):]
        import re
        self.assertIsNone(re.search(r"^\s*- \[ \]", modelo, re.M), "a visão de prioridades não pode ter caixas: o quadro as leria de volta")
        for s in ("resume", "standup"):
            self.assertIn("board show", ler("skills", f"cemv-{s}", "SKILL.md"), s)
        self.assertTrue(os.path.isfile(os.path.join(RAIZ, "references", "fontes-de-verdade.md")))


class DevtrackEnxutoTest(unittest.TestCase):
    def test_skill_do_devtrack_abaixo_de_120_linhas_e_usa_o_motor(self):
        txt = ler("skills", "cemv-devtrack", "SKILL.md")
        self.assertLess(len(txt.splitlines()), 120)
        self.assertIn("session-close", txt)


class ModelosTest(unittest.TestCase):
    def test_modelos_tirados_das_skills_existem_nas_referencias(self):
        import re
        for skill in ("analyze", "setup", "audit"):
            txt = ler("skills", f"cemv-{skill}", "SKILL.md")
            ref = ler("references", f"{skill}-modelos.md")
            for n in re.findall(r"\*\*Modelo (\d+)\*\*", txt):
                self.assertIn(f"## Modelo {n} —", ref, f"{skill}: modelo {n} sem texto na referência")
            self.assertLess(len(txt.splitlines()), 300 if skill != "audit" else 260)


class FeatureVerificarTest(unittest.TestCase):
    def test_feature_tem_verificacao_tamanho_e_modo_verificar(self):
        txt = ler("skills", "cemv-feature", "SKILL.md")
        for trecho in ("| Verificação |", "NEEDS CLARIFICATION", "Mini-spec", "Modo `verificar`", "references/feature-verificar.md", "✅ exige prova"):
            self.assertIn(trecho, txt, trecho)
        self.assertTrue(os.path.isfile(os.path.join(RAIZ, "references", "feature-verificar.md")))

    def test_recall_ensina_reformulacao(self):
        self.assertIn("--tambem", ler("skills", "cemv-recall", "SKILL.md"))

    def test_evals_existem_com_casos_e_graders(self):
        base = os.path.join(RAIZ, "evals")
        casos = [d for d in os.listdir(base) if os.path.isfile(os.path.join(base, d, "prompt.md"))]
        self.assertGreaterEqual(len(casos), 8)
        for d in casos:
            gr = os.path.join(base, d, "graders")
            self.assertTrue(os.path.isdir(gr) and os.listdir(gr), f"{d}: caso sem grader nem carrega")
            for g in os.listdir(gr):
                self.assertRegex(ler("evals", d, "graders", g), r"^---\ntype: (tool_used|regex|file_exists|llm)\n", f"{d}/{g}")
        self.assertIn("evals/results/", ler(".gitignore"))

    def test_todo_caminho_de_references_resolve_a_partir_da_pasta_da_skill(self):
        """A skill roda com a pasta dela como base: `references/x.md` (na raiz do plugin) não existe ali; `../../references/x.md` sim."""
        vistos = 0
        for d in sorted(os.listdir(os.path.join(RAIZ, "skills"))):
            txt = ler("skills", d, "SKILL.md")
            self.assertIsNone(re.search(r"(?<!\.\./)references/[A-Za-z0-9_-]+\.md", txt), f"{d}: caminho de references/ sem ../../")
            for ref in re.findall(r"\.\./\.\./(references/[A-Za-z0-9_.-]+\.md)", txt):
                vistos += 1
                self.assertTrue(os.path.isfile(os.path.normpath(os.path.join(RAIZ, "skills", d, "..", "..", ref))), f"{d}: {ref} não existe")
        self.assertGreater(vistos, 20)

    def test_descriptions_dentro_do_limite_e_sem_linha_que_e_so_o_nome_do_comando(self):
        for d in sorted(os.listdir(os.path.join(RAIZ, "skills"))):
            txt = ler("skills", d, "SKILL.md")
            fm = re.match(r"---\n(.*?)\n---", txt, re.S).group(1)
            self.assertLess(len(fm), 1024 + 400, d)
            self.assertIsNone(re.search(r'^\s+- "/[a-z-]+"\s*$', fm, re.M), f"{d}: a invocação por /nome não depende da description")

    def test_skills_ensinam_marcador_numero_por_script_e_acoes_do_postmortem(self):
        self.assertIn("#tarefa", ler("skills", "cemv-devtrack", "SKILL.md"))
        for s in ("decision", "feature", "rfc", "postmortem"):
            self.assertIn("proximo", ler("skills", f"cemv-{s}", "SKILL.md"), s)
            self.assertIn("/cemv\" check --nota", ler("skills", f"cemv-{s}", "SKILL.md"), s)
        pm = ler("skills", "cemv-postmortem", "SKILL.md")
        self.assertIn("Passo 5 — Ações viram cartões", pm)
        self.assertIn("board add", pm)
        b = ler("skills", "cemv-board", "SKILL.md")
        for cmd in ("board ready", "board verificar"):
            self.assertIn(cmd, b)
        self.assertIn("board ready", ler("skills", "cemv-context", "SKILL.md"))

    def test_frontmatter_dos_evals_e_yaml_valido(self):
        """O `claude plugin eval` recusa o caso inteiro se o frontmatter de um prompt.md ou de um grader não for YAML válido."""
        try:
            import yaml
        except ImportError:
            self.skipTest("sem PyYAML")
        base = os.path.join(RAIZ, "evals")
        n = 0
        for raiz, _, arqs in os.walk(base):
            for a in arqs:
                if not a.endswith(".md") or a == "README.md" or "results" in raiz.split(os.sep):
                    continue
                with open(os.path.join(raiz, a), encoding="utf-8") as fh:
                    txt = fh.read()
                m = re.match(r"---\n(.*?)\n---", txt, re.S)
                self.assertTrue(m, f"{raiz}/{a}: sem frontmatter")
                try:
                    self.assertIsInstance(yaml.safe_load(m.group(1)), dict)
                except yaml.YAMLError as e:
                    self.fail(f"{os.path.relpath(os.path.join(raiz, a), RAIZ)}: YAML inválido: {e}")
                n += 1
        self.assertGreater(n, 20)



class CemvVerificacaoTest(unittest.TestCase):
    def test_feature_usa_o_motor_e_nunca_aprova_pelo_dono(self):
        txt = ler("skills", "cemv-feature", "SKILL.md")
        for trecho in ("spec status", "spec verificar", "spec aprovar", "nunca sua", "Passo manual não roda"):
            self.assertIn(trecho, txt, trecho)

    def test_skills_de_leitura_enxergam_reconferir(self):
        for s in ("context", "resume", "standup", "board"):
            self.assertIn("reconferir", ler("skills", f"cemv-{s}", "SKILL.md"), s)

    def test_excecao_do_comando_de_nota_esta_na_regra(self):
        txt = ler("references", "vault-resolve.md")
        sec = txt[txt.index("## 4."):txt.index("## 5.")]
        for trecho in ("texto exato", "aprovacoes.json", "versionado: true", "passo manual nunca roda"):
            self.assertIn(trecho, sec, trecho)


class TddProporcionalTest(unittest.TestCase):
    def test_feature_aponta_a_referencia_de_tdd(self):
        self.assertIn("../../references/tdd-proporcional.md", ler("skills", "cemv-feature", "SKILL.md"))
        ref = ler("references", "tdd-proporcional.md")
        for trecho in ("Mini", "Padrão", "Grande", "falhando", "contrato", "fatias", "tdd-hook", "## Arquivos por critério"):
            self.assertIn(trecho, ref, trecho)


class CemvMemoriaTest(unittest.TestCase):
    def test_feature_consulta_precedente_e_propoe_sistema(self):
        txt = ler("skills", "cemv-feature", "SKILL.md")
        for trecho in ("/cemv\" precedentes", "referencia: <ref>", "spec sistema", "aprendizado_proposto"):
            self.assertIn(trecho, txt, trecho)
        self.assertIn("um erro acontece", ler("skills", "cemv-learn", "SKILL.md"))
        self.assertIn("| sistema | `SISTEMA.md` |", ler("references", "vault-resolve.md"))


class SetupCompletoTest(unittest.TestCase):
    def test_perfil_em_todas_as_skills(self):
        for nome in os.listdir(os.path.join(RAIZ, "skills")):
            if nome.startswith("cemv-"):
                self.assertIn("../../references/perfis.md", ler("skills", nome, "SKILL.md"), nome)
        self.assertIn("--definir", ler("skills", "cemv-setup", "SKILL.md"))
        self.assertIn("reversão", ler("references", "perfis.md"))


    def test_setup_usa_deteccao_modos_modelos_e_conferencia(self):
        txt = ler("skills", "cemv-setup", "SKILL.md")
        for trecho in ("/cemv\" detectar", "rápido", "completo", "../../references/setup-entrevista.md", "cemv modelos", "conferir", "nunca sobrescreve"):
            self.assertIn(trecho, txt, trecho)
        ref = ler("references", "setup-entrevista.md")
        for trecho in ("mobile", "web-banco", "cli", "verificacao_sugerida", "templates/{papel}.md", "fonte-de-verdade"):
            self.assertIn(trecho, ref, trecho)


class GatilhosTest(unittest.TestCase):
    def descricao(self, s):
        fm = re.match(r"---\n(.*?)\n---", ler("skills", f"cemv-{s}", "SKILL.md"), re.S).group(1)
        return fm[fm.index("description:"):]

    def test_context_e_resume_nao_disputam_o_gatilho(self):
        """Diagnóstico estático do eval context-dispara: as frases dele estão na description do /cemv-context, e a do /cemv-resume manda
        para o /cemv-context quando é só retomar o trabalho."""
        ctx, res = self.descricao("context"), self.descricao("resume")
        for frase in ("por onde eu estava", "me coloca no contexto"):
            self.assertIn(frase, ctx)
            self.assertNotIn(frase, res)
        self.assertIn("/cemv-context", res)

    def test_frases_antigas_guardadas_para_os_evals(self):
        g = ler("evals", "GATILHOS.md")
        for s in ("analyze", "board", "context", "feature", "recall", "setup"):
            self.assertIn(f"## /{s}", g)
        self.assertIn("ex-/priority", self.descricao("board"))
        self.assertIn("ex-/changelog", self.descricao("release"))


class AutomacaoDocsTest(unittest.TestCase):
    def test_devtrack_aponta_o_rascunho_e_agendamento_documentado(self):
        self.assertIn("auto rascunho-devtrack", ler("skills", "cemv-devtrack", "SKILL.md"))
        ag = ler("docs", "exemplos", "agendar.md")
        for trecho in ("OnCalendar", "cron", "auto semanal", "nunca é automatizado"):
            self.assertIn(trecho, ag)


class CemvNomeTest(unittest.TestCase):
    def test_readme_agrupa_as_skills_pelo_ciclo_e_explica_quem_chega(self):
        r = ler("README.md")
        for g in ("### C — Contexto", "### E — Especificação", "### M — Memória", "### V — Verificação"):
            self.assertIn(g, r)
        n = len([d for d in os.listdir(os.path.join(RAIZ, "skills")) if d.startswith("cemv-") and os.path.isfile(os.path.join(RAIZ, "skills", d, "SKILL.md"))])
        sec = r[r.index("### C — Contexto"):r.index("### Qual usar quando")]
        self.assertEqual(len(re.findall(r"^\| `/", sec, re.M)), n, "toda skill aparece em um grupo")
        for trecho in ("Para quem chega agora", "install-tools.sh --check", "auto migrar", "Idioma"):
            self.assertIn(trecho, r)

    def test_nome_tecnico_mantido_e_guarda_conhece_o_nome_novo(self):
        self.assertEqual(json.loads(ler(".claude-plugin", "plugin.json"))["name"], "cemv", "0.10: o nome técnico virou cemv (aliases secondbrain-* até a 1.0)")
        self.assertIn('"cemv"', ler("core", "src", "guard.rs"))
        self.assertIn("cemv", json.loads(ler(".claude-plugin", "plugin.json"))["keywords"])


class QuadroConviteDocsTest(unittest.TestCase):
    def test_regras_do_convite_nas_skills_e_nos_evals(self):
        ref = ler("references", "quadro-convite.md")
        for trecho in ("uma** pergunta", "board propose", "sim explícito", "uma única pergunta"):
            self.assertIn(trecho, ref, trecho)
        for s in ("context", "board"):
            self.assertIn("../../references/quadro-convite.md", ler("skills", f"cemv-{s}", "SKILL.md"))
        for caso in ("board-nao-adiciona-sem-sim", "board-propoe-ao-entrar"):
            g = os.listdir(os.path.join(RAIZ, "evals", caso, "graders"))
            self.assertIn("nao-adicionou.md", g, caso)
