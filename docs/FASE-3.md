# Fase 3 — base de avaliação e duplicatas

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

Canais residuais, a tratar no item 3.9: os pesos IDF e as estatísticas BM25 continuam calculados sobre o índice inteiro (podem deslocar levemente a ordenação); as arestas automáticas `related_to` usam o texto completo; `mapa`, `related`, `insights`, `patterns`, `dups` e `continuidade` não foram auditados.

## Duplicatas no projeto atual

Execute `cemv duplicatas` na pasta de um projeto com manifesto. Use `--json` para integração, `--limit 20` para limitar pares e `--min 0.75` para ajustar o limiar padrão. O comando lê notas Markdown e soluções locais, inclusive privadas, sem consultar o índice global. O comando anterior `dups` continua disponível para notas indexadas.

A similaridade de Jaccard divide a quantidade de termos comuns pelo total de termos distintos dos dois textos. Textos diferentes precisam compartilhar pelo menos quatro termos (cada palavra conta uma vez). Textos sem termos indexáveis ficam fora. Para soluções, a comparação usa título, sintoma, causa, correção e restrições. O resultado sugere conferir versões e condições antes de escolher a referência principal. Não há fusão ou exclusão automática.

O registro de uma solução com todos os mesmos campos de entrada é recusado com o ID existente. Uma solução com ambiente ou tentativa diferente pode ser cadastrada. A verificação de duplicatas é lexical e pode perder paráfrases ou sinalizar textos com sentidos opostos.
