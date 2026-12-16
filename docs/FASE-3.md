# Fase 3 — governança e qualidade

## Referência reproduzível

Na raiz do projeto, execute com Python 3 e o binário local da branch.

```sh
(cd core && cargo build --locked)
python3 -I evals/referencia.py core/target/debug/cemv
```

Os [100 casos sintéticos](../evals/referencia.txt) substituem a amostra pessoal de 14 perguntas como referência compartilhável. A amostra original permanece separada. A execução cria projetos e banco SQLite temporários, sem herdar a configuração do usuário. Os resultados das duas amostras não são diretamente comparáveis.

| Grupo | Critério | Resultado inicial |
|---|---|---|
| Literal | Nota esperada entre as três primeiras | 20/20 |
| Semântica | Paráfrase recupera a nota entre as três primeiras | 2/25 |
| Precedente | ID da solução autorizada entre os três primeiros no recall | 15/15 |
| Atual | Nota vigente entre as três primeiras, anterior marcada como substituída fora delas | 15/15 |
| Ausente | Nenhum resultado ou cobertura do primeiro abaixo de 60% | 9/10 |
| Isolamento | Respeitar escopo e impedir localização pelo corpo restrito | 10/15, depois 15/15 |

A primeira medição passou em 71 dos 100 casos. A pergunta sobre consumo de combustível falhou no critério de ausência, e os semânticos medem a limitação lexical antes da fase 4. O avaliador retorna código 1 em falhas de isolamento.

## Correção do isolamento por título

Nos cinco casos de notas com permissão de títulos, um termo exclusivo do corpo recuperava o título em outro projeto. A autorização era aplicada só na exibição. Agora vale dentro das consultas (vetor lexical, FTS5 e IDF): de nota restrita de outro projeto só o título seleciona e pontua, e o resultado não carrega cabeçalho nem corpo. O padrão do filtro é fechado; a tela de notas do app e `cemv eval` declaram que são consultas do dono. Depois da correção, 76/100 e isolamento 15/15.

Consequência: `absorb-check` deixa de listar notas restritas de outros projetos, porque não há similaridade de conteúdo a calcular.

Os canais residuais foram fechados depois, na seção de isolamento.

## Duplicatas no projeto atual

Execute `cemv duplicatas` na pasta de um projeto com manifesto. Use `--json` para integração, `--limit 20` para limitar pares e `--min 0.75` para ajustar o limiar padrão. O comando lê notas Markdown e soluções locais, inclusive privadas, sem consultar o índice global. O comando anterior `dups` continua disponível para notas indexadas.

A similaridade de Jaccard divide a quantidade de termos comuns pelo total de termos distintos dos dois textos. Textos diferentes precisam compartilhar pelo menos quatro termos (cada palavra conta uma vez). Textos sem termos indexáveis ficam fora. Para soluções, a comparação usa título, sintoma, causa, correção e restrições. O resultado sugere conferir versões e condições antes de escolher a referência principal. Não há fusão ou exclusão automática.

O registro de uma solução com todos os mesmos campos de entrada é recusado com o ID existente. Uma solução com ambiente ou tentativa diferente pode ser cadastrada. A verificação de duplicatas é lexical e pode perder paráfrases ou sinalizar textos com sentidos opostos.

## Decisões contraditórias no projeto atual

Execute `cemv contradicoes` na pasta do projeto, com `--json` para integração. Lê as notas `tipo: decisao` (e as sem tipo na pasta de decisões) do vault atual, sem índice, sem modelo e sem gravar. Decisões de projetos diferentes não são comparadas.

| Nível | Origem |
|---|---|
| `declarada` | `contradiz:` entre duas decisões ativas |
| `divergente` | mesma chave em `escolhas:` com valores incompatíveis |
| `possivel` | texto da decisão com tecnologias excludentes ou versões diferentes, ou faixa de versões |

```yaml
componente: api
escolhas:
  banco: sqlite
excecao-de: "[[001 - Título]]"
```

O texto lido é o negrito da seção `## Decisão`; na falta, o primeiro parágrafo dela ou o `resumo`. Contexto e alternativas ficam de fora. O que vem depois de "não", "sem", "em vez de", "migrar de" e semelhantes é descartado. Os grupos excludentes são banco de dados e gerenciador de pacotes. Quando as duas decisões têm `escolhas`, o texto não é comparado por grupo nem versão.

Não são contradição, e aparecem em `descartados` com o motivo: decisão substituída ou inativa, proposta, validade encerrada, exceção declarada, componentes ou temas diferentes e períodos de validade separados. Só decisão aceita substitui outra. `contradiz:` declarado vale mesmo entre componentes diferentes. Data não define a vencedora.

Limitações: não entende paráfrases nem escolhas fora dos vocabulários (use `escolhas:`); negação e frases com várias tecnologias podem esconder um conflito; evidências não são avaliadas; decisões registradas fora de notas próprias (perfil Essencial) não entram. No vault deste projeto, com 20 decisões, não houve apontamento; isso não mede a taxa de conflitos perdidos.

## Conteúdo que pede revisão

`cemv obsoletos [--json]` lê o vault atual e só aponta o que tem evidência local. Idade não conta.

| Motivo | Evidência |
|---|---|
| `validade-vencida`, `revisao-vencida` | `valido-ate` ou `revisar-em` no passado |
| `cita-superada` | nota vigente cita nota substituída |
| `link-quebrado` | wikilink sem destino |
| `arquivo-ausente` | caminho de código entre crases que não existe no projeto nem no vault |
| `versao` | `escolhas` ou solução local com versão diferente da declarada em package.json, Cargo.toml, requirements.txt (`==`) ou pubspec.yaml |

Devtracks e commits descrevem o passado e não são avaliados. Validade e citação superada dependem do papel da pasta no manifesto. Versões são lidas da raiz e um nível abaixo; arquivos de lock, faixas compostas e dependências com versões diferentes entre pacotes ficam de fora. No vault deste projeto apontou referências a scripts Python removidos no porte, que são reais.

## Consolidação assistida

`cemv consolidar <principal> <redundante>` mostra os parágrafos que a principal ainda não tem e um código de revisão. Sem `--sim`, nada é gravado: rejeitar é não repetir o comando. Para aprovar:

```sh
cemv consolidar "001 - Base" "002 - Extra" --revisao <código> --motivo "mesmo assunto" --sim
```

A principal ganha a seção `Consolidado de [[...]]` e `substitui`. A redundante mantém o texto e recebe `status: substituida`. Se uma das notas mudou depois da prévia, o código deixa de valer. A comparação é por parágrafo idêntico (sem caixa e acentos): paráfrases entram repetidas e precisam de revisão humana.

## Versões e substituições

```sh
cemv versao registrar <nota> --motivo M [--evidencia E] --sim   # guarda a revisão atual antes de editar
cemv versao substituir <antiga> <nova> --motivo M --sim
cemv versao historico <nota>                                    # cadeia, vigente e eventos
cemv versao desfazer <id> --sim                                 # também `consolidar desfazer`
cemv versao esquecer <nota> --sim --confirmo                    # apaga as cópias guardadas
```

O conteúdo anterior fica em `.cemv/revisoes/` e o diário em `.cemv/historico.jsonl`, fora do git do vault. O diário é escrito antes das notas; se uma gravação falha, as anteriores voltam, e `desfazer` completa a restauração após interrupção. `desfazer` recusa notas editadas depois. Edições manuais só entram no histórico se registradas antes com `versao registrar`.

## Exclusão e revogação

| Mudança | Quando vale | O que sai |
|---|---|---|
| `crossmem: nenhum` | próximo comando que abre o índice; no hook de sessão, na hora | notas, trechos, FTS, pesos, IDF, arestas, caixas e metadados |
| `completo` para `titulos` | idem | corpo deixa de selecionar; pesos e arestas automáticas são refeitos |
| arquivo ou manifesto apagado | idem, mesmo em comandos que não reindexam | tudo da nota; o mapa padrão é regerado, se existir |

O SQLite passa a zerar páginas liberadas (`secure_delete`). Soluções são consultadas em memória a partir da fonte e não têm derivado persistente. `cemv versao esquecer` apaga as cópias do histórico.

Fica de fora: `uso.jsonl` guarda referências (`projeto:caminho`, sem conteúdo); um `xmem.db.bak` criado por troca de esquema antiga não é apagado; mapa exportado para outra pasta só muda no próximo `cemv mapa`; backups e histórico git dos vaults são do dono. Ainda não há vetores.

## Isolamento

- Corpo restrito tem FTS próprio; IDF e BM25 do conteúdo aberto são calculados sem ele.
- Arestas automáticas não atravessam projetos quando um lado é restrito.
- `related`, `digest`, `insights` e `graph` escondem de outros projetos qualquer ligação com ponta restrita.
- `patterns` e `dups` não comparam notas restritas de outro projeto.
- `--sem-politica` segue sendo a liberação explícita do dono.

`cemv mapa` e a tela de notas do app continuam mostrando o acervo inteiro, por serem visões locais do dono. O mapa tem títulos e ligações declaradas, em pasta 0700. Na primeira abertura, o índice existente é recalculado uma vez. Testes em `core/tests/privacidade_cli.rs`.

## Métricas

```sh
python3 -I evals/referencia.py core/target/release/cemv                 # compara com a base
python3 -I evals/referencia.py core/target/release/cemv --gravar-base   # só sem falha de isolamento
cemv eval --local casos.json --json > antes.json
cemv eval --local casos.json --base antes.json
```

`cemv eval` mede hit@3, hit@5, MRR, abstenção, resultados por categoria e latência p95 da busca. A linha de base sintética, em [`evals/linha-base.json`](../evals/linha-base.json): 76/100, hit@3 0,693, hit@5 0,693, MRR 0,684, abstenção 90%. O avaliador avisa regressão por categoria. A latência depende da máquina e não reprova.

## Aceite da fase

| Critério | Onde é coberto |
|---|---|
| Ausência de resposta | 10 casos sintéticos, 9 passam (só a medição; a busca ainda não se abstém) |
| Atualização | 15 casos sintéticos e testes de substituição |
| Privacidade | 15 casos sintéticos e `core/tests/privacidade_cli.rs` |
| Rejeitar consolidação mantém os arquivos | `core/tests/versoes.rs` |
