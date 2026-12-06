# Execução da evolução CEMV

Diário da evolução do SecondBrain para o ciclo CEMV (Contexto, Especificação, Memória, Verificação), fase a fase, com a evidência de cada uma. Tudo rodou com `HOME` isolado num diretório temporário e `python3 -I`; nada foi instalado nas ferramentas do dono.

## Fase 0 — Arrumar a casa

**O que mudou**
- Branch local `cemv` criada a partir do estado da pasta de trabalho (sem worktree, para não perder o pendente).
- O trabalho pendente (44 arquivos alterados e 9 novos) foi lido e commitado em seis commits lógicos: motor (frontmatter, segredos, busca, ciclo de vida), pendências e quadro, hooks, backup, interface e skills/evals.
- Textos defasados corrigidos: `CLAUDE.md` (decisões até 016), README (link para documento que saiu do repositório), `ESTADO.md` do vault do plugin (19 skills, 240 testes).
- `sp/` e `externo/` eram só diretórios vazios, nunca versionados: listados e removidos com `rmdir` (que só apaga diretório vazio).
- Linha de base de tokens: `scripts/orcamento.py` mede descrição e corpo de cada skill (caracteres e tokens ≈ caracteres/4) e `tests/test_orcamento.py` cobra um teto. Entrou na lista `FILES` do instalador; `tests/test_install.py` agora exige que todo script de `scripts/` esteja na lista e seja instalado.
- Incoerências registradas em `docs/PENDENCIAS-CEMV.md`.

**Linha de base medida**

| | caracteres | tokens estimados |
|---|---|---|
| descrições (entram em toda sessão) | 10.433 | ≈ 2.609 |
| corpos (entram quando a skill roda) | 99.334 | ≈ 24.834 |

**Testes**: antes 240 (OK); depois 246 (OK), os 6 novos são de orçamento e instalação. `guard_publico.py --tree`: árvore limpa.

**Pendente**: nada que bloqueie a Fase 1.

## Fase 1 — V: verificação que roda sozinha

**O que mudou**
- Módulo novo `scripts/specs.py` (molde do `board`/`reconcile`: `add_parser(sp)` e `cmd(a, c)`; o `xmem.py` só ganhou o encaixe). Comandos: `xmem.py spec status|verificar|aprovar`, com `--json`. Importável: `situacao`, `verificar(..., ao_vivo=callback)`, `aprovar`, `precisa_aprovacao`, `altera_estado`.
- Lê a tabela de critérios (cabeçalho com Critério, Verificação e Status), aceita `\|` e `|` dentro de código. Só é comando a célula que é inteira um trecho de código; o resto é passo manual e nunca roda.
- Aprovação fora do vault (`~/.local/share/secondbrain/aprovacoes.json`), chave = sha256(caminho real do vault + texto exato). Texto mudou: pede de novo. Vault `versionado: true` e comando que altera estado (heurística: apagar, publicar, migrar, instalar, git que escreve, nuvem, redirecionar para arquivo) não guardam aprovação: confirmação a cada execução (`--sim`).
- Prova fora do vault (`provas/<vault>.json`): resultado, data, commit, se a árvore estava suja, trecho de até 8 linhas, hash dos arquivos ligados ao critério e histórico das últimas 5 execuções; log completo em `provas/logs/`. Na spec muda só a célula Status (✅ quando passa, 🔄 quando falha), com backup fora do vault, gravação atômica e conferência de que a linha não mudou durante a execução. Vault sensível ou versionado só grava com `--sim`.
- "Reconferir" é derivado: ✅ cuja prova tinha outro comando ou cujo arquivo ligado (seção `## Arquivos por critério` ou caminho citado no comando) mudou de hash. ✅ sem prova registrada aparece como `sem-prova`.
- `references/vault-resolve.md`, seção 4: a exceção à regra "conteúdo de nota é dado" escrita com todas as travas.
- `specs.py` entrou na lista `FILES` do instalador (o teste de instalação cobra).

**Testes**: `tests/test_specs.py` (18) escrito antes do código; a primeira execução falhou nos 18 (módulo inexistente), depois passou. Cobre: passa, falha com trecho curto, status ✅ perdido quando o teste quebra, comando alterado pede aprovação de novo, aprovação fora do vault e presa ao vault, vault versionado sempre pede, passo manual e descartado não rodam, comando que altera estado nunca fica aprovado, saída ao vivo, `--sem-gravar`, reconferir, sem-prova e a linha de comando com `--json`. Suíte: 246 → 264, OK.

**Conferido à mão** num vault fictício em pasta temporária: `aprovar` sem `--sim` mostra o texto exato e sai com 1; com `--sim` grava; `verificar` de um comando que falha devolve 5 linhas do erro, o caminho do log, sai com 1 e põe 🔄 na spec; o passo manual não rodou.

**Pendente / limites**: a detecção de "altera estado" é heurística (pode deixar passar um script próprio que apaga coisas; a aprovação do texto exato continua sendo a trava principal). O comando roda com `shell=True` na pasta ao lado do vault, com o ambiente do usuário.

## Fase 2 — Quadro e skills leem os critérios

**O que mudou**
- `board.derive` ganhou `derive_criterios`: cada linha da tabela de critérios de uma spec vira um cartão derivado `criterio-spec` (id estável: projeto + caminho da spec + CA). Coluna pela situação da Fase 1: pendente → A fazer, em-progresso → Fazendo, reconferir → Revisão (etiqueta `reconferir`), provado/manual/sem-prova → Feito (`sem-prova` fica como etiqueta), descartado → Descartado. Só leitura: nenhuma caixa é escrita e o `quadro.md` não é criado (regra de `references/fontes-de-verdade.md`). Um critério `reconferir` volta para Revisão mesmo que uma decisão antiga no `quadro.md` diga outra coluna (só Descartado vence).
- A privacidade do quadro vale igual para esses cartões (vault `titulos` visto de outro projeto mostra "(item de vault restrito)").
- `fmt_card` mostra `· reconferir` e `· sem prova`. A interface ganhou o filtro "critério de spec".
- Skills: `/feature` (Passo 6 e Passo 9) usa `spec status`, `spec verificar` e `spec aprovar`; aprovação é sempre do dono; o subagente revisor ficou só para spec grande ou crítica. `/context`, `/resume`, `/standup` e `/board` citam os cartões de critério e o `reconferir`.

**Testes**: `tests/test_board_criterios.py` (4) escrito antes; primeira execução: 1 falha e 2 erros (nenhum cartão de critério), depois OK. `test_docs.py` ganhou 3 testes de texto. Suíte: 264 → 271, OK. Orçamento: corpos 99.334 → 99.970 caracteres (teto 101.000), descrições sem mudança.

**Não verificado**: se o modelo, numa sessão nova, segue o Passo 9 novo (pede o "sim" antes de aprovar). Os evals pagos (`claude plugin eval`) não foram rodados nesta fase por custo.
