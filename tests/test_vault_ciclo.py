"""Leitor único de frontmatter, ciclo de vida das notas (resumo, substituida-por, revisar-em) e o check_vault que o vigia."""
import importlib
import io
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from datetime import date, timedelta
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.join(HERE, "..", "scripts")
MANIFESTO = "---\nschema: 2\nsensibilidade: normal\nbackup: true\nhooks: true\nmodulos: [decisoes]\npapeis:\n  decisoes: decisions/\n  estado: ESTADO.md\n---\n\n# m\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)


def dia(n):
    return (date.today() + timedelta(days=n)).isoformat()


class LeitorTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, SCRIPTS)
        sys.modules.pop("_vault", None)
        cls.v = importlib.import_module("_vault")

    TIPICO = ('---\ntipo: decisao\ndata: 2026-02-01\nstatus: aceita   # comentário\ntags: [busca, "cache local", índice]\n'
              'resumo: "Usar SQLite: sem servidor"\nrelacionado:\n  - "[[001 - A]]"\n  - proj:decisions/002\nmetadata:\n  type: feedback\n  origem: teste\nvazio:\n'
              'ligado: true\nversao: 3\n---\n\n# Corpo\n')

    def test_leitor_simples_entende_listas_mapas_aspas_e_comentarios(self):
        fm = self.v.frontmatter_simples(self.v._FM.match(self.TIPICO).group(1))
        self.assertEqual(fm["status"], "aceita")
        self.assertEqual(fm["tags"], ["busca", "cache local", "índice"])
        self.assertEqual(fm["resumo"], "Usar SQLite: sem servidor")
        self.assertEqual(fm["relacionado"], ["[[001 - A]]", "proj:decisions/002"])
        self.assertEqual(fm["metadata"], {"type": "feedback", "origem": "teste"})
        self.assertEqual(fm["vazio"], "")
        self.assertIs(fm["ligado"], True)

    def test_sem_divergencia_com_e_sem_pyyaml_no_caso_tipico(self):
        try:
            import yaml  # noqa: F401
        except ImportError:
            self.skipTest("sem PyYAML")
        self.assertEqual(self.v.divergencias_frontmatter(self.TIPICO), [])

    def test_divergencia_aparece_quando_yaml_11_le_diferente(self):
        try:
            import yaml  # noqa: F401
        except ImportError:
            self.skipTest("sem PyYAML")
        # o problema da Noruega: `no` sem aspas é falso no YAML 1.1 e texto no leitor simples
        self.assertEqual(self.v.divergencias_frontmatter("---\ntipo: nota\npais: no\n---\n\ncorpo\n"), ["pais"])

    def test_regressao_valor_vazio_e_chave_sem_valor(self):
        fm, corpo = self.v.parse_frontmatter("---\na:\nb: \nc: ''\nd: \"\"\n---\n\nx\n", usar_yaml=False)
        self.assertEqual((fm["a"], fm["b"], fm["c"], fm["d"]), ("", "", "", ""))
        self.assertEqual(corpo.strip(), "x")

    def test_yaml_invalido_cai_no_leitor_simples(self):
        fm, _ = self.v.parse_frontmatter("---\ntipo: nota\ntitulo: a: b: c\n---\n\ncorpo\n")
        self.assertEqual(fm["tipo"], "nota")

    def test_split_frontmatter_devolve_so_texto(self):
        fm, body = self.v.split_frontmatter(self.TIPICO)
        self.assertEqual(fm["tags"], "busca, cache local, índice")
        self.assertEqual(fm["ligado"], "true")
        self.assertEqual(fm["metadata"], "")
        self.assertTrue(all(isinstance(x, str) for x in fm.values()))
        self.assertEqual(self.v.split_frontmatter("sem frontmatter")[0], {})

    def test_xmem_usa_o_mesmo_leitor(self):
        sys.modules.pop("xmem", None)
        xmem = importlib.import_module("xmem")
        fm, _ = xmem.parse_note(self.TIPICO)
        self.assertEqual(fm["resumo"], "Usar SQLite: sem servidor")
        self.assertEqual(fm["metadata"]["type"], "feedback")


class CicloTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.home = tempfile.mkdtemp(prefix="ciclo-home-")
        os.environ["HOME"] = cls.home
        os.environ["SECONDBRAIN_XMEM_DB"] = os.path.join(cls.home, "x.db")
        sys.path.insert(0, SCRIPTS)
        for m in ("xmem", "_vault", "check_vault"):
            sys.modules.pop(m, None)
        cls.xmem = importlib.import_module("xmem")
        cls.cv = importlib.import_module("check_vault")
        cls.vault = os.path.join(cls.home, "dev/proj_c/ProjCSecondBrain")
        d = cls.vault + "/decisions/"
        write(cls.vault + "/_secondbrain.md", MANIFESTO)
        write(d + "001 - Cache em Redis.md", "---\ntipo: decisao\ndata: 2026-01-10\nstatus: substituida\nsubstituida-por: 002\nresumo: Redis para o cache\n---\n\n# 001\n\n## Contexto\n\nUsamos Redis.\n")
        write(d + "002 - Cache em memória.md", "---\ntipo: decisao\ndata: 2026-03-02\nstatus: aceita\nsubstitui: \"[[001 - Cache em Redis]]\"\nresumo: Cache em memória do processo\n---\n\n# 002\n\n## Contexto\n\nTroca do [[001 - Cache em Redis]] por memória.\n")
        write(d + "003 - Relatórios.md", "---\ntipo: decisao\ndata: 2026-04-01\nstatus: aceita\nresumo: Relatórios mensais\n---\n\n# 003\n\n## Contexto\n\nSegue o cache descrito em [[001 - Cache em Redis]].\n")
        write(d + "004 - Licença.md", f"---\ntipo: decisao\ndata: 2026-05-01\nstatus: aceita\nresumo: Licença por assento\nrevisar-em: {dia(-10)}\n---\n\n# 004\n\n## Contexto\n\nA tabela de preços muda.\n")
        write(d + "005 - Sem resumo.md", "---\ntipo: decisao\ndata: 2026-05-02\nstatus: aceita\n---\n\n# 005\n\n## Contexto\n\nNada de resumo; palavra zebrafish só no resumo da 006.\n")
        write(d + "006 - Fila.md", "---\ntipo: decisao\ndata: 2026-05-03\nstatus: aceita\nresumo: Fila de pedidos com narval\n---\n\n# 006\n\n## Contexto\n\nTexto sem a palavra rara.\n")
        write(cls.vault + "/ESTADO.md", "---\ntipo: estado\natualizado: " + dia(-1) + "\n---\n\n" + "\n".join(f"linha {i}" for i in range(45)) + "\n")
        cls.c = cls.xmem.index(quiet=True)

    @classmethod
    def tearDownClass(cls):
        cls.c.close()
        shutil.rmtree(cls.home, ignore_errors=True)

    def nota(self, trecho):
        return self.c.execute("select * from notes where rel like ?", (f"%{trecho}%",)).fetchone()

    def test_substituida_por_inativa_a_nota_e_cria_a_aresta_na_direcao_certa(self):
        velha, nova = self.nota("001 - Cache"), self.nota("002 - Cache")
        self.assertEqual(velha["inactive"], 1)
        self.assertEqual(nova["inactive"], 0)
        arestas = [(r["src"], r["dst"]) for r in self.c.execute("select src,dst from edges where type='supersedes'")]
        self.assertIn((nova["id"], velha["id"]), arestas, "quem substitui é a origem da aresta")

    def test_numero_sem_aspas_funciona_mesmo_que_o_yaml_o_leia_sem_zeros(self):
        """`substituida-por: 002` e `substitui: 003` são números para o YAML 1.1: a aresta não pode depender de zeros à esquerda."""
        self.assertEqual(self.v_num("002"), {2})
        d = os.path.join(self.vault, "decisions")
        write(d + "/008 - Alvo.md", "---\ntipo: decisao\nstatus: aceita\nsubstituida-por: 009\nresumo: x\n---\n\n# 008\n\n## Contexto\n\nTexto longo o bastante para entrar no índice direito.\n")
        write(d + "/009 - Novo.md", "---\ntipo: decisao\nstatus: aceita\nsubstitui: 008\nresumo: y\n---\n\n# 009\n\n## Contexto\n\nTexto longo o bastante para entrar no índice direito também.\n")
        write(d + "/010 - Terceiro.md", "---\ntipo: decisao\nstatus: aceita\nresumo: z\n---\n\n# 010\n\n## Contexto\n\nTexto longo o bastante para entrar no índice direito ainda.\n")
        self.xmem.index(quiet=True)
        velho, novo = self.nota("008 - Alvo"), self.nota("009 - Novo")
        self.assertEqual(velho["inactive"], 1)
        n = self.c.execute("select count(*) from edges where type='supersedes' and src=? and dst=?", (novo["id"], velho["id"])).fetchone()[0]
        self.assertGreaterEqual(n, 1)
        r = self.cv.check(self.vault)
        self.assertEqual(r["frontmatter_divergente"], [], "002 e 2 são o mesmo número para o check")
        self.assertFalse([x for x in r["vigente_cita_substituida"] if x[0].startswith("decisions/009")])

    def v_num(self, texto):
        import _vault
        return _vault.numeros_citados(texto)

    def test_substituida_por_sozinha_basta_mesmo_com_status_antigo(self):
        write(os.path.join(self.vault, "decisions/007 - Velha.md"), "---\ntipo: decisao\nstatus: aceita\nsubstituida-por: \"[[006 - Fila]]\"\nresumo: x\n---\n\n# 007\n\n## Contexto\n\nTexto longo o bastante para indexar direito aqui.\n")
        self.xmem.index(quiet=True)
        velha = self.nota("007 - Velha")
        self.assertEqual(velha["inactive"], 1)
        self.assertTrue(self.c.execute("select 1 from edges where type='supersedes' and dst=?", (velha["id"],)).fetchone())

    def test_resumo_e_indexado_como_a_description(self):
        achou = [h["row"]["rel"] for h in self.xmem.hybrid(self.c, "narval", k=3)]
        self.assertTrue(any("006" in r for r in achou), "a palavra só existe no resumo")

    def test_vigencia_vencida_no_rotulo_e_no_meta(self):
        n = self.nota("004 - Licença")
        fm = self.xmem._fm_meta(self.c, n["id"])
        self.assertEqual(fm["revisar-em"], dia(-10))
        self.assertIn("revisão vencida", self.xmem.rotulo_nota(n, fm=fm))
        self.assertNotIn("vencida", self.xmem.rotulo_nota(self.nota("003 - Rel"), fm=self.xmem._fm_meta(self.c, self.nota("003 - Rel")["id"])))
        self.assertEqual(self.xmem.vigencia_vencida({"valido-ate": "2020-01-01"}, date(2026, 1, 1)), "válida só até 2020-01-01")
        self.assertEqual(self.xmem.vigencia_vencida({}), "")

    def test_check_vault_acha_o_que_deve_e_poupa_o_que_declara_a_substituicao(self):
        r = self.cv.check(self.vault)
        cita = {(a, b) for a, b in r["vigente_cita_substituida"]}
        self.assertIn(("decisions/003 - Relatórios.md", "decisions/001 - Cache em Redis.md"), cita)
        self.assertFalse([x for x in cita if x[0].startswith("decisions/002")], "a 002 declara que substitui a 001: citar é o ponto")
        self.assertEqual([(a, b) for a, b, _ in r["revisao_vencida"]], [("decisions/004 - Licença.md", "revisar-em")])
        self.assertEqual(r["sem_resumo"], ["decisions/005 - Sem resumo.md"])
        self.assertEqual(r["estado_longo"], 50)
        self.assertEqual(r["frontmatter_divergente"], [])

    def test_check_vault_imprime_os_avisos(self):
        buf = io.StringIO()
        sys.argv = ["check_vault.py", self.vault]
        with redirect_stdout(buf):
            self.cv.main()
        txt = buf.getvalue()
        self.assertIn("nota vigente cita nota substituída", txt)
        self.assertIn("revisar-em vencido", txt)
        self.assertIn("ESTADO.md tem 50 linhas", txt)
        self.assertIn("sem `resumo:`", txt)

    def test_memoria_grande_e_apontada(self):
        mem = self.cv.mem_dir(os.path.dirname(self.vault))
        write(os.path.join(mem, "MEMORY.md"), "".join(f"- [t{i}](t{i}.md) — x\n" for i in range(230)))
        self.assertTrue(self.cv.memory_issues(os.path.dirname(self.vault))["grande"])
        write(os.path.join(mem, "MEMORY.md"), "- [a](a.md) — x\n")
        self.assertFalse(self.cv.memory_issues(os.path.dirname(self.vault))["grande"])

    def test_add_frontmatter_continua_lendo_o_manifesto(self):
        import add_frontmatter
        papeis, _ = add_frontmatter._read_manifest(self.vault)
        self.assertEqual(papeis["decisoes"], "decisions/")
        self.assertEqual(add_frontmatter.plan(self.vault, papeis), [], "as notas do teste já têm tipo e data")


if __name__ == "__main__":
    unittest.main()
