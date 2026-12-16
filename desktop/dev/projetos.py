"""Projetos fictícios para desenvolver e conferir as telas. Uso: projetos.py HOME BINARIO_CEMV"""
import datetime, json, subprocess, sys
from pathlib import Path

home, cemv = Path(sys.argv[1]), sys.argv[2]
assert "/target/demo/" in str(home), "só dentro de target/demo"
hoje = datetime.date.today()
dia = lambda n: str(hoje - datetime.timedelta(days=n))


def escrever(p, t):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(t.lstrip("\n"))


def rodar(pasta, *a, sim=True):
    r = subprocess.run([cemv, *a], cwd=pasta, capture_output=True, text=True)
    if r.returncode and sim:
        print("falhou:", a[:3], r.stderr.strip()[:300])
    return r.stdout


def projeto(nome, perfil, crossmem, sens, estado_agora, proximo, extra=""):
    pasta = home / "dev" / nome
    v = pasta / f"{nome}SecondBrain"
    escrever(v / "_secondbrain.md", f"""
---
schema: 2
projeto: {nome}
perfil: {perfil}
sensibilidade: {sens}
crossmem: {crossmem}
papeis:
  estado: ESTADO.md
  decisoes: decisions/
  features: features/
  devtrack: devtrack/
  aprendizados: learnings/
{extra}---
""")
    escrever(v / "ESTADO.md", f"""
---
atualizado: {dia(1)}
---
# Estado

## Agora
{estado_agora}

## Próximo passo
{proximo}
""")
    return pasta, v


def decisao(v, num, titulo, data, corpo, **fm):
    extras = "".join(f"{k.replace('_', '-')}: {x}\n" for k, x in fm.items())
    escrever(v / f"decisions/{num:03} - {titulo}.md", f"---\ntipo: decisao\nstatus: aceita\ndata: {data}\n{extras}---\n# {titulo}\n\n## Decisão\n{corpo}\n")


loja, vl = projeto("app-loja", "estruturado", "completo", "normal",
                   "Carrinho com cupom de desconto. A validação de cupom expirado ainda falha.",
                   "Recusar cupom expirado no servidor e provar o CA02.")
with (vl / "ESTADO.md").open("a") as f:
    f.write("\n## Prompt de retomada\nContinue o cupom no app-loja: recuse cupom expirado no servidor. Leia features/014 no vault, "
            "rode testes/expirado.sh para ver a falha, corrija e prove o CA02.\n")
escrever(loja / "package.json", json.dumps({"name": "app-loja", "dependencies": {"node": "20"}}, indent=2))
escrever(loja / "src/cupom.sh", "#!/bin/sh\necho 'cupom valido aplica 10%'\n")
escrever(loja / "testes/cupom.sh", "#!/bin/sh\n. ./src/cupom.sh\necho 'CA01 ok'\n")
escrever(loja / "testes/expirado.sh", "#!/bin/sh\necho 'CA02: cupom expirado foi aceito'\nexit 1\n")
escrever(vl / "features/014 - Cupom de desconto.md", """
---
tipo: feature
status: em andamento
---
# Cupom de desconto

O cliente aplica um cupom no carrinho. Ver [[007 - Gravar pedido e chave juntos]].

## Critérios de aceite

| CA | Critério | Verificação | Status |
|----|----------|-------------|--------|
| CA01 | Cupom válido aplica o desconto | `sh testes/cupom.sh` | 🔲 |
| CA02 | Cupom expirado é recusado | `sh testes/expirado.sh` | 🔲 |
| CA03 | A mensagem explica o motivo | conferir na tela do carrinho | 🔲 |

## Arquivos
- CA01: src/cupom.sh, testes/cupom.sh
- CA02: src/cupom.sh
""")
escrever(vl / "features/015 - Frete por faixa de CEP.md", """
---
tipo: feature
status: planejada
---
# Frete por faixa de CEP

| CA | Critério | Verificação | Status |
|----|----------|-------------|--------|
| CA01 | Cada faixa tem um preço | `true` | 🔲 |
| CA02 | CEP inválido é recusado | conferir no formulário | 🔲 |
""")
decisao(vl, 3, "Validar a compra só na tela", dia(200), "O botão fica desabilitado depois do clique. Ver [[007 - Gravar pedido e chave juntos]].", componente="checkout")
decisao(vl, 4, "Preços em cache por uma hora", dia(120), "Os preços ficam em cache: redis. Aceitamos até uma hora de atraso.", componente="catalogo", tema="precos",
        escolhas="{cache: redis}")
decisao(vl, 7, "Gravar pedido e chave juntos", dia(40),
        "Uma repetição da mesma compra é recusada pela chave de idempotência, gravada na mesma transação do pedido. "
        "Relacionada a [[014 - Cupom de desconto]].", componente="checkout", substitui='"[[003 - Validar a compra só na tela]]"')
decisao(vl, 11, "Preços sempre do banco", dia(20), "Os preços vêm direto do banco, sem cache: nenhum.", componente="catalogo", tema="precos",
        escolhas="{cache: nenhum}")
for n, (t, c) in enumerate([("Fila de e-mails", "Revisar a fila de e-mails de confirmação do pedido."), ("Carrinho no celular", "Ajustar o layout do carrinho em telas pequenas."),
                            ("Busca com acento", "A busca de produtos ignora acento. Ver [[014 - Cupom de desconto]].")]):
    escrever(vl / f"devtrack/{dia(n * 3 + 1)} - {t}.md", f"---\ntipo: devtrack\ndata: {dia(n * 3 + 1)}\n---\n# {t}\n\n{c}\n\n## Pendências\n- [ ] {c}\n")
escrever(vl / "learnings/Deploy manual.md", f"---\ntipo: aprendizado\ndata: {dia(90)}\n---\n# Deploy manual\n\nRodar `scripts/publicar.sh` e conferir o log. Ver [[Fila de e-mails]].\n")
for a in ([["git", "init", "-q"], ["git", "add", "src", "testes", "package.json"],
           ["git", "-c", "user.name=Demo", "-c", "user.email=demo", "commit", "-qm", "base"]]):
    subprocess.run(a, cwd=loja, check=True)
escrever(loja / ".gitignore", "*SecondBrain/\n")

api, va = projeto("api-entregas", "completo", "completo", "normal", "API de entregas em produção.", "Medir o tempo de resposta do rastreio.")
escrever(va / "learnings/Pedido duplicado na reconexão.md",
         f"---\ntipo: aprendizado\ndata: {dia(60)}\n---\n# Pedido duplicado na reconexão\n\nO cliente reconecta e o pedido entra duas vezes.\n\n## Correção\nChave de idempotência gravada junto com o pedido, com índice único. Evita cobrar o cliente duas vezes.\n")
decisao(va, 1, "Fila com reprocessamento", dia(150), "Mensagens falhas voltam para a fila até três vezes. Ver [[Pedido duplicado na reconexão]].")
for i, t in enumerate(["Rastreio por código", "Webhook de status", "Limite de requisições", "Fuso nas janelas de entrega", "Relatório diário", "Paginação do histórico"]):
    escrever(va / f"devtrack/{dia(i * 5 + 4)} - {t}.md", f"---\ntipo: devtrack\ndata: {dia(i * 5 + 4)}\n---\n# {t}\n\nTrabalho em {t.lower()}. Ver [[001 - Fila com reprocessamento]].\n")

cli, vc = projeto("cli-backup", "essencial", "titulos", "media", "Script de cópia diária.", "Testar a restauração.")
escrever(vc / "learnings/Cópia interrompida.md", f"---\ntipo: aprendizado\ndata: {dia(30)}\n---\n# Cópia interrompida deixa arquivo parcial\n\nGravar em arquivo temporário e renomear no fim.\n")

res, vr = projeto("app-reservas", "estruturado", "nenhum", "alta", "Reservas com dados sensíveis.", "Revisar permissões.")
decisao(vr, 1, "Dados de hóspede fora do índice", dia(70), "Nada deste projeto aparece nos outros.")


legado = home / "dev/blog-antigo/blog-antigoSecondBrain"
escrever(legado / "decisions/001 - Gerar o site estático.md", "# Gerar o site estático\n\nSem servidor para manter.\n")
escrever(legado / "devtrack/2025-11-02 - Primeiro post.md", "# Primeiro post\n\nPublicado.\n")


def solucao(pasta, titulo, sintoma, causa, correcao, **mais):
    a = ["solucao", "registrar", "--titulo", titulo, "--sintoma", sintoma, "--causa", causa, "--correcao", correcao,
         "--restricoes", mais.get("restricoes", "o banco precisa de índice único"), "--stack", "node", "--versao", "20",
         "--condicao", "indice-unico", "--sim", "--json"]
    if "descartada" in mais:
        a += ["--descartada", mais["descartada"], "--motivo", mais["motivo"]]
    r = rodar(pasta, *a)
    try:
        j = json.loads(r)
        return j.get("id") or j.get("solucao", {}).get("id")
    except ValueError:
        return None


s1 = solucao(api, "Pedido duplicado na reconexão", "Cliente reconecta e o pedido entra duas vezes", "A requisição era repetida sem identificador",
             "Chave de idempotência gravada junto com o pedido", descartada="Desabilitar o botão após o clique", motivo="não cobre a repetição feita pela rede")
if s1:
    rodar(api, "solucao", "validar", s1, "--evidencia", "teste de repetição passou", "--sim", "--json")
    rodar(api, "solucao", "compartilhar", s1, "--escopo", "resumo", "--resumo", "Recusar a segunda requisição com a mesma chave de idempotência", "--confirmo", "--sim", "--json")
solucao(loja, "Data errada no relatório", "Pedidos aparecem no dia seguinte", "Data gravada em UTC e lida como local", "Converter na leitura")

(home / ".claude").mkdir(exist_ok=True)
for pasta, extra in ((loja, "Preço sempre calculado no servidor, nunca na tela."), (api, "Toda escrita repetível leva chave de idempotência.")):
    escrever(pasta / "CLAUDE.md", f"# Regras\n\n- Rodar os testes antes de propor um commit.\n- {extra}\n")
escrever(vl / "learnings/Compra repetida ao reconectar.md",
         f"---\ntipo: aprendizado\ndata: {dia(55)}\n---\n# Compra repetida ao reconectar\n\nO cliente reconecta e o pedido entra duas vezes. Chave de idempotência gravada junto com o pedido, com índice único, evita cobrar o cliente duas vezes.\n")
rodar(home, "index", sim=False)
print("projetos fictícios em", home / "dev")
