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

## Fase 3 — TDD proporcional

**O que mudou**
- `references/tdd-proporcional.md`: mini = 1 verificação; padrão = mostrar o teste falhando antes do código (a falha fica no histórico da prova); grande = RFC, contrato e fatias. O `/feature` (Passo 1b) aponta para ela em uma linha.
- Ligação critério → arquivos: seção `## Arquivos por critério` da spec, caminhos citados no comando e, na falta, a convenção da linguagem (Python, JS/TS, Go, Dart, Java/Kotlin, Ruby, Rust), com uma busca curta e limitada nas pastas de teste.
- `xmem.py spec afetados <arquivo>` e o modo `specs.py hook-edicao`: dado um arquivo editado, os critérios e testes afetados. Só lê; nunca roda teste.
- Hook opcional `hooks/post-edit.sh` (PostToolUse, `Edit|Write|MultiEdit`, timeout 5 s no `hooks.json` e 3 s no script). Chave própria `tdd-hook` no manifesto, separada de `hooks`, desligada por padrão; valor inválido vale como desligado e entra em `invalidos` (o `check_vault` acusa). A chave entrou em `references/manifest-template.md`, `scripts/infer_manifest.py` e `xmem.manifest_scalars`; o esquema continua 2. Os hooks de SessionStart e SessionEnd ficaram como estavam.

**Testes**: `tests/test_tdd_hook.py` (8) escrito antes; primeira execução: 2 falhas e 4 erros, depois OK. Cobre: critério ligado e teste por convenção, teste editado aponta a si mesmo, hook ligado avisa sem rodar o comando (um arquivo-marcador prova que nada rodou) e em menos de 5 s, código sem teste ganha aviso curto, desligado por padrão / com valor inválido / sem a chave, nota do vault e arquivo de fora ficam quietos, e a chave no modelo, na inferência e no `hooks.json` (com os hooks antigos intactos). `test_docs.py` +1. Suíte: 271 → 280, OK. Orçamento: corpos 100.149 (teto 101.000).

**Não verificado**: o hook dentro de uma sessão real do Claude Code (o formato de saída segue a documentação de hooks: `hookSpecificOutput.additionalContext` em PostToolUse). Precisa de sessão nova com o plugin carregado e `tdd-hook: true` num vault de teste.

## Fase 4 — C, E e M

**O que mudou**
- **C (contexto sob demanda, orçamento fixo):** o hook de início mantém o teto de 1.500 caracteres; o `ESTADO.md` entra com até 10 linhas (eram 14) para abrir espaço a três linhas novas, todas só leitura: `Specs:` (a reconferir, pendentes, concluídos sem prova), `Mudanças sem commit afetam:` (critérios e testes ligados aos arquivos do `git status`, sem rodar nada) e `Precedentes em outros projetos:` (só título e link). A linha da memória cruzada deixou de apontar `scripts/xmem.py` (caminho que só existe no repositório do plugin). O `/context` já usa esse retrato.
- **E (precedente antes de escrever, esbarrão 8):** `xmem.py precedentes "<tema>"` reaproveita `visible()`/`crossmem_policy`: título e link sempre, trecho curto só de vault `completo` (`titulos` nunca dá trecho nem caminho; `nenhum` nem está no índice). O `/feature` ganhou o Passo 2b (consulta e registra o precedente usado em `referencia:`).
- **Spec viva do sistema:** `xmem.py spec sistema` gera o rascunho do `SISTEMA.md` só com o comportamento concluído (texto do critério, nunca comando ou arquivo), até 60 linhas; grava só com `--gravar --sim`, com backup fora do vault. Papel `sistema` documentado em `references/vault-resolve.md`. O `/feature` propõe atualizar ao fechar a feature.
- **M (erro vira aprendizado proposto):** quando um critério que passava quebra, o resultado do `spec verificar` traz `aprendizado_proposto` (texto para o agente propor um `/learn`). Nada é gravado na memória sem o sim; a description do `/learn` cita o caso (e ficou mais curta).

**Testes**: `tests/test_cemv_contexto.py` (6) escrito antes; primeira execução: 2 falhas e 4 erros, depois OK. Cobre: precedente de vault `titulos` só com título e link, `nenhum` ausente, projeto atual excluído, CLI de texto sem vazar trecho; hook com specs, afetados e precedentes e respeitando o teto; sistema só com o provado e sem comando; gravar só com `--sim`; regressão propõe aprendizado sem criar memória. `test_docs.py` +1. Suíte: 280 → 287, OK. Orçamento: descrições 10.400 (abaixo da base), corpos 100.840 (teto 101.000).

**Não verificado**: o hook numa sessão real (tempo com muitos arquivos alterados: a leitura das specs é feita uma vez e o `git status` é limitado a 30 linhas e 1,5 s, mas não medi num repositório grande).

## Fase 5 — Setup completo e modelos ancorados

**O que mudou**
- `scripts/detectar.py` (só lê): linguagens, testes (pytest, unittest, npm/vitest/jest, flutter/dart, go, cargo, maven/gradle, rspec), CI (GitHub Actions, GitLab, CircleCI e outros), linters, documentação existente (inclusive vault já existente), monorepo e pacotes, tipo sugerido (`mobile`, `web-banco`, `cli`, `desconhecido`) e a verificação sugerida. Vazio não inventa nada.
- Biblioteca `modelos/`: três tipos de app (mobile, web com banco, CLI), cada um com estrutura, spec inicial (tabela com a coluna Verificação, lida pelo `spec`), esqueleto de teste que falha de propósito e comandos de verificação; oito documentos (README, visão geral, decisão, RFC, onboarding, runbook, API, changelog), todos com `fonte-de-verdade:` e `conferido-em:`.
- `scripts/modelos.py`: `listar`, `preencher` (o agente passa só as respostas em JSON; chave sem resposta vira `[NEEDS CLARIFICATION: chave]`; nunca sobrescreve; `{vault}/templates/{papel}.md` vence o modelo do plugin) e `conferir` (chave aberta, NEEDS CLARIFICATION, documento sem fonte ou data).
- `/secondbrain-setup`: Passo 1 usa o `detectar.py`; modos rápido e completo; entrevista por tipo em `references/setup-entrevista.md` (as perguntas adaptativas foram para lá); Passo 4 confere o que gerou (`modelos.py conferir` e `check_vault.py`) e lembra que rodar de novo não sobrescreve.
- Instalador: `detectar.py` e `modelos.py` na lista `FILES`; a pasta `modelos/` é copiada para `~/.local/share/secondbrain/bin/modelos` (a cópia antiga só é removida se o caminho for exatamente o do instalador) e o `--check` acusa modelos defasados.

**Testes**: `tests/test_setup_modelos.py` (13) escrito antes; primeira execução: 13 erros, depois OK. `test_install.py` +1 (modelos instalados e `--check`), `test_docs.py` +1. Suíte: 287 → 302, OK. Orçamento: corpos 100.973 (teto 101.000); o setup tem 254 linhas (limite 300).

**Não verificado**: o setup completo conduzido por um modelo numa sessão real (entrevista e preenchimento); a detecção foi testada em projetos fictícios, não em repositórios reais grandes.

## Fase 6 — Economia de tokens

**Medido (scripts/orcamento.py, caracteres; tokens ≈ caracteres/4)**

| | base (0.8.4) | depois da Fase 6 | diferença |
|---|---|---|---|
| descrições (toda sessão) | 10.433 (≈ 2.609 tokens) | 4.476 (≈ 1.119 tokens) | −57% |
| corpos (quando a skill roda) | 99.334 (≈ 24.834 tokens) | 95.525 (≈ 23.882 tokens) | −3,8%, já com tudo o que as fases 1 a 5 acrescentaram |

**O que mudou**
- Descrições: gatilho em uma ou duas frases por skill (todas abaixo de 400 caracteres). As frases antigas foram para `evals/GATILHOS.md`, fonte para casos de avaliação; os nomes absorvidos (ex-/priority, ex-/changelog) continuam nas descrições.
- Motor com saída curta: `xmem.py painel [projeto] [--json]` (novo `scripts/painel.py`) junta ESTADO, último devtrack, git, colunas do quadro, prazos, o que pode começar e as specs em até 25 linhas. `/context`, `/resume` e `/standup` começam por ele; `/audit` passou as verificações 1, 2, 3, 6 e 8 para a saída do `check_vault.py` e do motor.
- Modelos por tamanho: o modelo completo da spec foi para `references/feature-modelos.md` (só a spec padrão ou grande o abre); a mini-spec ficou na skill. O detalhe de semana, prazo, ocultos e conciliação do `/board` foi para `references/board-detalhes.md`.
- Recall em dois passos: julgar pelo título e trecho curto (ou `xmem.py precedentes`), abrir a nota só se não bastar ou se pedirem.
- ESTADO.md como porta de entrada: o limite de 40 linhas já era cobrado pelo `check_vault`; o painel também o mostra.
- Orçamento em teste: teto total (descrições 4.600, corpos 96.000), teto por skill (descrição 400, corpo 11.000) e descrições com no máximo metade da base.
- Evals: três casos novos de gatilho (`resume-dispara`, com um grader que acusa o `/context` disputando, `recall-dispara`, `board-dispara`).

**Testes**: `tests/test_painel.py` (3) escrito antes (primeira execução: erro de import), `test_orcamento.py` +2, `test_docs.py` +2 (inclui o diagnóstico estático do context-dispara: as frases do caso estão na description do /context e não na do /resume). Suíte: 302 → 309, OK.

**Não verificado (custo)**: os evals do `claude plugin eval` não foram rodados. Cada caso roda com e sem o plugin, o que daria cerca de 30 sessões de modelo; fica para o dono rodar (`claude plugin eval . --tag free --runs 1 --no-publish`). O efeito das descrições curtas no disparo das skills só se prova com eles. O caso context-dispara foi conferido só estaticamente.

## Fase 7 — Interface GTK: Specs e Início

**O que mudou**
- Página nova **Specs** (`gui/specs_page.py`, no molde de `board_page.py`: HTML autocontido, dados por `payload`, mensagens validadas): cada spec com os critérios, a verificação (texto do comando), a situação (pendente, em progresso, provado, reconferir, sem prova, manual, descartado), a última prova (resultado, data, commit), a fila "Reconferir" no topo e o botão **Verificar** por spec ou por critério.
- **Verificar** roda em thread (`specs_page.Execucao`, que leva cada linha de volta à interface com `GLib.idle_add`) e mostra a saída ao vivo num painel. Antes de rodar, se algum comando não estiver aprovado, abre um diálogo com o **texto exato** de cada comando e o motivo: "Rodar só desta vez", "Aprovar e rodar" (só aparece quando todos podem ficar aprovados: nunca para comando que altera estado nem em vault versionado) ou "Cancelar". Passo manual nunca entra no diálogo nem roda.
- Tela **Início** (`gui/inicio_page.py`): "O que faço agora" (uma ação, na ordem: critério a reconferir, o que está em Fazendo, próximo passo do ESTADO, primeiro cartão pronto) com botão para a página certa, e "Onde estou" (as linhas do `xmem.py painel`). Vira a primeira entrada da barra lateral e a tela de abertura.
- `secondbrain_gui.py` ganhou só o encaixe (cerca de 110 linhas: as duas páginas no `stack`, os dois tratadores de mensagem, a política de navegação para `sb://specs` e `sb://inicio`, o tema e a atualização junto com as outras páginas). Notas, Grafo, Quadro e Insights continuam iguais.
- **Dividir o `secondbrain_gui.py`** (agora ~1.700 linhas, das quais ~740 são o HTML do grafo): avaliado e adiado. Mover o grafo ou os tratadores do quadro para módulos próprios é mecânico, mas sem janela real eu não consigo provar que nada quebrou (os testes cobrem a lógica, não o desenho). Fica registrado em `docs/PENDENCIAS-CEMV.md`.

**Testes**: `tests/test_specs_gui.py` (8) escrito antes; primeira execução: 1 falha e 1 erro (módulos inexistentes, janela sem as páginas), depois OK. Cobre: payload com situação e aprovação, pendências de aprovação com o texto exato (comando que altera estado nunca "pode guardar", passo manual fora), validação das mensagens (op desconhecida, `..`, projeto errado, spec inexistente), execução em thread com saída ao vivo e sem rodar o não aprovado, Início com "onde estou" e a ação, a prioridade da próxima ação, o JS das duas páginas (`node --check`) e o encaixe na janela (com GTK disponível nesta máquina, o módulo da janela importa). Suíte: 309 → 317, OK.

**NÃO verificado em janela real**: o desenho das páginas, o diálogo de aprovação na tela, o foco e a navegação por teclado, o contraste no tema claro e no escuro, e a saída ao vivo durante uma execução longa. Não abri a janela (não há como conferir visualmente nesta sessão sem mexer na área de trabalho do dono).

## Fase 8 — Automação fora e dentro da interface

**O que mudou** (novo `scripts/automacao.py`, `xmem.py auto ...`; tudo só propõe)
- `auto rascunho-devtrack`: commits desde o último devtrack, arquivos tocados e a situação das specs; resumo, título e o que ficou aberto saem como `[NEEDS CLARIFICATION]` (são do dono) e o rascunho não tem caixas. `auto rascunho-estado`: rascunho do ESTADO a partir do painel, com `status: rascunho` (o hook já avisa que não é retrato verificado). Os dois só imprimem. O `/devtrack` aponta para o rascunho.
- "Feito" proposto: `auto semanal` lista as pendências que o git confirma (nível A do `reconcile`); fechar continua sendo `reconcile --aplicar A --sim`, à mão.
- Avisos: ESTADO.md com mais de 14 dias e commits depois, `revisar-em`/`valido-ate` vencido e spec parada (critério aberto sem prova nem edição há mais de 30 dias).
- Agendáveis: `auto semanal` e `auto avisos` (só leitura); como agendar com systemd de usuário ou cron está em `docs/exemplos/agendar.md`. Nada foi instalado.
- PR/CI: `xmem.py spec relatorio` gera a tabela Markdown dos critérios e da última prova, sem rodar comando; exemplo neutro de workflow em `docs/exemplos/ci-criterios.yml` (projeto fictício, só relata).
- Migração: `auto migrar <vault>` mostra o plano; com `--sim`, copia o vault inteiro para `~/.local/share/secondbrain/backups/migracao/` e só então grava o manifesto inferido. Vault que já tem manifesto é recusado.
- Nunca automatizado (escrito no módulo e na doc): gravar memória, mudar status por passo manual, rodar comando novo ou alterado, apagar ou substituir nota, commitar ou publicar.

**Testes**: `tests/test_automacao.py` (7). Escritos antes do código, mas a primeira execução só aconteceu depois de o código existir: 1 falha (a spec da fixture tinha data de modificação de hoje e não contava como parada; a fixture passou a envelhecer o arquivo com `os.utime`), depois OK. `test_docs.py` +1. Suíte: 317 → 325, OK.

**Não verificado**: o agendamento de verdade (systemd/cron) e o workflow de CI num repositório real; a revisão semanal num projeto com histórico longo.

## Fase 9 — Agrupar por CEMV e virar CEMV

**O que mudou**
- README e CLAUDE.md agrupam as 19 skills por C, E, M e V (nenhuma removida nem renomeada). O README abre com o ciclo CEMV e ganhou "Para quem chega agora": instalação com conferência (`install-tools.sh --check`), migração sem perder vault (`auto migrar`, cópia antes) e política de idioma. Estrutura do repositório, hooks e testes atualizados.
- Renomeio só do visível: título e marca da janela ("CEMV", com dica "antes SecondBrain"), atalho do menu (`Name=CEMV`), README, CHANGELOG e `plugin.json`/`marketplace.json` (`description` e `keywords`). O `name` do plugin continua `secondbrain`: mudar quebraria a instalação existente; a decisão de migração ficou para o dono em `docs/PENDENCIAS-CEMV.md`. Nomes internos (pasta de dados, glob dos vaults, `secondbrain-*` das skills, APP_ID) ficaram.
- `cemv` entrou em `PROPRIOS` da guarda de publicação.
- Versão 0.9.0 em `package.json`, `plugin.json`, `marketplace.json`, CHANGELOG e arquitetura. O `ESTADO.md` do vault do plugin (fora do git) foi atualizado.

**Testes**: `test_docs.py` +2 (todas as skills em um grupo, guia de quem chega, `name` mantido, `cemv` na guarda e nas keywords). Suíte: 325 → 327, OK.

**Não verificado**: se o nome CEMV já é usado por outro projeto (item para o dono); a aparência do nome novo na janela.

## Fase 10 — Quadro por convite (pedido depois da Fase 9)

**O que mudou**
- Chave `quadro: manual | derivado | off` (esquema continua 2). Sem a chave ou `true`: `derivado` (compatível). **`false` manteve o sentido antigo** (mostra o derivado e não grava, decisão 009): um teste existente (`test_manifesto_quadro_false_bloqueia`) quebrou quando o mapeei para `off`, e a regra é não deixar nada que já funciona parar de funcionar. Valor inválido vale como `manual` (nada entra sem o sim) e entra em `invalidos` (o `check_vault` acusa). Está em `references/manifest-template.md` (`manual`, o padrão de vault novo), em `scripts/infer_manifest.py` (`derivado`, para vault que já existia) e no `/secondbrain-setup` (vault novo grava `manual`).
- `board.modo_quadro`: em `manual`, `derive` ignora as caixas e os critérios das specs (que continuam na tela e no comando de Specs) e o quadro mostra só o `quadro.md`, sem marcar cartão como órfão; em `off`, o quadro fica vazio, nada é gravado e a página do Quadro na interface mostra "Sem quadro" para o projeto. Como Insights, `open_items`, hook, painel (/context, /resume, /standup), reconcile, semana/agenda e a página do quadro leem pelo `board.build`, todos respeitam o modo; `continuidade` também.
- `board propose <projeto> [--json] [--dias 14]`: até 5 candidatas (Próximo passo e Bloqueios do ESTADO.md, que não pode ser rascunho, e caixas abertas recentes), sem o que já está no `quadro.md` em qualquer coluna (inclusive Descartado) e, em `derivado`, sem o que já é cartão. Saída curta; nunca grava.
- Hook de início em `manual`: depois do ESTADO (Agora e Próximo passo), uma linha "Candidatas ao quadro: ..." terminando com **uma** pergunta (todas, escolher ou nenhuma). `/context` e `/board` apontam para `references/quadro-convite.md` (perguntar uma vez ao entrar; pedido com várias coisas novas: uma pergunta no fim; `/devtrack`: a pergunta em lote que já existia; `board add` só depois de um sim explícito).
- Evals novos no molde do `devtrack-nao-grava-sem-sim`: `board-nao-adiciona-sem-sim` (nenhum `board add`, nenhum `quadro.md`) e `board-propoe-ao-entrar` (fala do próximo passo, pergunta sobre o quadro, não adiciona), ambos com vault fictício de fixture.

**Testes**: `tests/test_quadro_convite.py` (9) escrito antes; primeira execução: 6 falhas e 2 erros, depois OK. Cobre: o modo lido do manifesto (com compatibilidade), derivado igual a antes, **em manual a caixa nova em devtrack não vira cartão**, só o `quadro.md` aparece, off vazio e sem gravação, leitores respeitando o modo (open_items, continuidade, Insights, painel; Specs continua com os critérios), propose só sugere, junta ESTADO e caixa iguais, corta pelos 14 dias e não repropõe o descartado, CLI `--json` curta com a pergunta, hook com Agora, Próximo passo, candidatas e uma única pergunta, modelo/inferência/setup. `test_specs_gui.py` +1 (página do quadro em `off`), `test_docs.py` +1. Suíte: 327 → 338, OK. Orçamento: corpos 95.985 (teto 96.000: no limite; a seção de integração do `/board` foi condensada para caber).

**Não verificado**: os dois evals novos (custo de modelo); o fluxo de convite numa sessão real; a página "Sem quadro" em janela real. Os quadros reais do dono não foram tocados (testes só com HOME isolado).

## Fechamento

- Suíte completa: 240 testes na linha de base → **338**, OK, com `HOME` isolado e `python3 -I`.
- `scripts/guard_publico.py --tree`: árvore limpa (e a guarda de pre-commit rodou em todos os commits; barrou uma vez um e-mail fictício num teste, trocado pelo formato aceito).
- Orçamento: descrições 10.433 → 4.476 caracteres (−57%); corpos 99.334 → 95.985 (−3,4%), com todas as funções novas.
- Nada foi enviado (sem push, sem PR, sem tag), nada foi instalado (`install-tools.sh` não rodou) e nenhum vault real foi tocado. O que depende de janela real, de sessão nova do Claude Code ou de custo de modelo está marcado como não verificado em cada fase e listado em `docs/PENDENCIAS-CEMV.md`.

## Correções depois da revisão (três defeitos)

1. **`detectar.py` só olhava a raiz** (errava em projetos com apps em subpastas). Agora procura subprojetos até 2 níveis abaixo, pela presença de um manifesto. Ignora dependências, saída de build, `.git`, `.dart_tool`, `venv` e vaults `*SecondBrain`, e visita no máximo 600 pastas. Reconhece `Makefile` com alvo `test:` (`make test`), `go.mod`, `pyproject.toml` e Maven/Gradle em subpasta funda (marcados como `pesado`). Devolve `subprojetos` com um comando por pasta (`cd <pasta> && <comando>`) e marca monorepo quando há 2 ou mais. Quando a raiz não tem teste, sugere o primeiro comando leve de um subprojeto. O que já funcionava na raiz continua igual. Testes: `DetectarSubprojetosTest` (7), com fixtures fictícias: Flutter e Node em pastas irmãs, dois apps Flutter irmãos, Makefile, Go e Python em subpastas, Maven a 2 níveis, pastas ignoradas e uma árvore de 1.200 pastas em menos de 3 s. Na primeira execução: 2 falhas e 5 erros.
2. **✅ com o comando de verificação alterado:** a situação derivada passa a ser `reconferir`, com o motivo `comando mudou` (na saída de `spec status`, no cartão do quadro e na página Specs). A spec não é reescrita. Teste `ComandoMudouTest`, que falhou antes da correção.
3. **O hook de início listava o `quadro.md` como nota relevante:** agora ele fica fora da lista. O teste novo em `test_quadro_convite.py` falhou antes da correção.

Suíte: 338 → 347, OK. Guarda: árvore limpa. Não rodei o detector nos projetos reais: os testes usam só estruturas fictícias que reproduzem os casos relatados.

## Correções do detector, segunda rodada

1. **Maven e Gradle mais fundos:** `pom.xml` e `build.gradle` são procurados até o 3º nível; os outros manifestos continuam até o 2º. O teto de 600 pastas visitadas vale igual. Um `pom.xml` com `<modules>` vira um subprojeto só (`mvn -q test`, pesado), sem listar os módulos; na raiz, o `mvn -q test` da raiz cobre os módulos.
2. **Flutter/Dart em subpasta:** a pasta com `pubspec.yaml` vira um subprojeto e a busca não desce nela, então `android/` e `ios/`, que têm `build.gradle`, não viram subprojetos falsos. Sugere `cd <pasta> && flutter test`, ou `dart test` em pacote Dart puro. A lista `subprojetos` traz um comando por pasta (Flutter, npm e Maven no mesmo projeto, testado junto).
3. **Tipo misto:** com dois ou mais subprojetos de tipos diferentes e a raiz sem tipo, `tipo_sugerido` vira `monorepo` e o campo novo `tipos` lista os tipos achados. `references/setup-entrevista.md` diz como entrevistar um monorepo (por subprojeto; o pesado não vira verificação padrão).

**Testes:** `DetectarSegundaRodadaTest` (5) e `DetectarRaizMultimoduloTest` (1), escritos antes. Quatro falharam na primeira execução; o do Dart puro já passava. O da raiz multimódulo falhou antes do ajuste final. Fixtures só fictícias. Suíte: 347 → 353, OK. Não rodei nos projetos reais.

## Renomeio do produto para `cemv` (0.10.0, branch `cemv-rename`)

**Decisões do dono:** cemv em tudo, mas o vault continua SecondBrain; os dois nomes valem até a 1.0; o repositório vira `eltobsjr/cemv`. O dono renomeia no GitHub; aqui só os textos e links foram preparados.

**O que mudou**
- **Plugin:** `name: cemv` em `plugin.json`, `package.json` e `marketplace.json`, versão 0.10.0, links para `github.com/eltobsjr/cemv`.
- **Skills:** `skills/secondbrain-*` viraram `skills/cemv-*` (frontmatter e referências), e os textos usam `/cemv-*`.
  - Aliases `skills/secondbrain-*`: frontmatter mais uma linha de corpo que leva à `cemv-*`, com `disable-model-invocation: true`.
  - Conferido na documentação do Claude Code (via context7): com essa chave, a skill não entra no contexto ("Description not in context") e só vale digitada.
  - O `orcamento.py` deixou de contar os aliases e passou a somar só as descrições que entram no contexto (as skills com `disable-model-invocation` ficam de fora). Medição: descrições 4.080 caracteres, corpos 95.588 (tetos 4.600 e 96.000).
- **Dados:** `~/.local/share/cemv`, via `_vault.dado()`. Cada arquivo é lido da pasta antiga enquanto não existe na nova.
  - Variáveis `CEMV_*` com `SECONDBRAIN_*` como reserva, via `_vault.env()`.
  - `xmem.py auto migrar-dados` mostra o plano; com `--sim`, copia arquivo por arquivo. Nunca sobrescreve a nova nem apaga a antiga.
- **Instalador:** grava em `~/.local/share/cemv/bin` e na cópia de compatibilidade `~/.local/share/secondbrain/bin`.
  - Atalho e ícones novos: `io.github.eltobsjr.CEMV`.
  - `--limpar-antigo` remove só o atalho e os ícones antigos.
- **Interface:** `gui/cemv_gui.py`, com o invólucro `gui/secondbrain_gui.py`.
- **Logo:** `assets/logo/cemv-*`, gerados de novo pelo `build_logo.py`; só mudou o título dos SVGs.
- **Backup:** unidades `cemv-backup.*`. `install-backup.sh --limpar-antigo` tira só as `secondbrain-backup.*`; há teste de que as novas ficam.
- **Hooks e guarda:** os hooks procuram o caminho novo e depois o antigo. O hook da guarda acha o `guard_publico.py` pela raiz do repositório, então renomear a pasta não o quebra; para reinstalar: `--instalar-hook --force`.
- **Textos:** README (com a seção "Vindo da 0.9 ou antes"), CLAUDE.md, CHANGELOG 0.10.0, docs, references e evals (o grader `nenhuma-skill-secondbrain` virou `nenhuma-skill-cemv`).

**Exceções** (onde o nome antigo continua, cada uma listada em `tests/test_renome.py`):
- **Vault:** `{Projeto}SecondBrain/`, `*SecondBrain`, `GlobalSecondBrain`, `"SecondBrain"` como sufixo no código, `_secondbrain.md` e `[[_secondbrain]]`, "vault SecondBrain".
- **Compatibilidade até a 1.0:** skills `secondbrain-*`, `gui/secondbrain_gui.py`, `~/.local/share/secondbrain` (reserva de leitura e cópia de ferramentas), `SECONDBRAIN_*` (reserva), o par `("cemv", "secondbrain")`, `secondbrain@secondbrain` e `eltobsjr/secondbrain` (citados na migração), `io.github.eltobsjr.SecondBrain` (atalho antigo removível), unidades `secondbrain-backup.*`.
- **Formato do backup no HD:** a marca `.secondbrain-backup` e a pasta `secondbrain-backup/<máquina>` não mudaram, para os HDs já marcados continuarem valendo. Também ficam `backups-secondbrain` (pasta que a busca pula) e o estado antigo `~/.local/state/secondbrain` (reserva).
- **Histórico e outros:** `CHANGELOG.md`, `docs/EXECUCAO-CEMV.md`, `docs/PENDENCIAS-CEMV.md`, `evals/GATILHOS.md` (frases que usuários dizem), `tests/test_guard.py` (a guarda segue aceitando o nome antigo como nome próprio) e "antes SecondBrain".

**Testes:** `tests/test_renome.py` (10), escrito antes. Na primeira execução: 7 falhas e 2 erros. O de limpeza das unidades antigas foi acrescentado depois de eu achar um defeito que a troca em massa tinha criado: ele falhou antes da correção. Cobre:
- a varredura do repositório contra o nome antigo;
- plugin e links;
- as 19 skills `cemv-*` e os 19 aliases finos;
- o caminho de dados com reserva;
- as variáveis com reserva;
- `migrar-dados` (plano, cópia, sem sobrescrever, sem apagar);
- o instalador nos dois caminhos e o `--limpar-antigo`;
- as unidades do backup;
- o invólucro da interface, os hooks, a guarda e os logos.

Suíte: 353 → 363, OK. Guarda: árvore limpa.

**Defeitos que a troca em massa criou e que foram desfeitos antes do commit:**
- O sufixo `"SecondBrain"` das pastas de vault no código tinha virado `"CEMV"`.
- Literais de caminho `"/devtrack"` nos testes tinham virado `"/cemv-devtrack"`.
- O formato do backup no HD tinha virado `cemv-backup`.
- O `--limpar-antigo` do backup apontava para as unidades novas: apagaria as novas.

A suíte e o teste novo pegaram todos.

**Não verificado:**
- Uma sessão real com o plugin instalado como `cemv@cemv`: os comandos `/cemv-*`, um alias `/secondbrain-*` digitado, e a migração a partir da instalação antiga do dono.
- O systemd de verdade.
- O redirecionamento do GitHub depois do renomeio.

Neste ponto nada tinha sido instalado, enviado nem tocado nos vaults reais (a instalação e o push vieram depois, na seção abaixo). Os commits intermediários da branch deixam o teste de renomeio falhando; só o último fecha com a suíte verde.

## Instalação, auditoria e correções (0.10.1)

**Instalação (06/12/2026):** merge da `cemv-rename` na `main` (fast-forward), push, ferramentas 0.10.0 em `~/.local/share/cemv/bin` (com a cópia de compatibilidade), `xmem.py auto migrar-dados --sim` (114 arquivos copiados, a pasta antiga intacta), plugin `cemv@cemv` instalado e `secondbrain@secondbrain` desativado.

**Auditoria independente (agente Opus, só leitura, os 19 vaults):** nenhum vault alterado pelo renomeio; dados idênticos por hash e banco íntegro; saída igual à 0.9.0 nos comandos do motor e nos hooks de início dos 19 projetos; sem achado crítico nem alto. Quatro médios e alguns baixos, corrigidos ou entregues ao dono abaixo.

**Corrigido nesta versão:**
- O aviso de versão nova do plugin olhava só o primeiro registro de `installed_plugins.json`; com o `secondbrain@` antes do `cemv@` nunca disparava. Agora junta todos os registros. Teste escrito antes e visto falhar.
- O instalador deixa `~/.local/share/cemv` com permissão 700 (a antiga já era).
- `install-backup.sh status` mostra também a unidade antiga enquanto ela existir.
- `PENDENCIAS-CEMV.md` (itens 1 e 8) e este diário atualizados.

**Fica como está, de propósito:** `OpenBot` e `Agents` na lista de pastas que a busca de vaults pula (`xmem.py`): tirar mudaria o que a busca encontra.


## Licença e pastas ignoradas (depois da 0.10.1)

- Adicionado o arquivo `LICENSE` (MIT); antes só o `plugin.json` e o README diziam MIT, e o GitHub mostrava "sem licença". Teste novo em `test_docs.py`.
- `xmem.PRUNE` perdeu dois nomes da pasta pessoal do dono. O que é específico de cada máquina vem de `prune.txt` nos dados locais (`xmem.prune_extra()`); o dono tem o arquivo com os dois nomes, então a busca se comporta como antes. Teste escrito antes e visto falhar.

## Teste como usuário numa sessão nova (`claude -p`, 06/12/2026)

Quatro sessões separadas do Claude Code, com o plugin `cemv` instalado do GitHub. As duas primeiras no repositório do plugin (leitura); as outras duas num projeto fictício com dados isolados (`CEMV_DADOS`), sem tocar nos vaults reais.

- `/cemv-context`: funcionou (estado, pendências e próxima ação corretos).
- `/secondbrain-resume` digitado: o alias redirecionou para `/cemv-resume` e respondeu certo.
- `tdd-hook` (`tdd-hook: true` no manifesto fictício): ao editar `src/loja/carrinho.py`, o hook avisou "afeta CA01 da spec 3 ... Nenhum teste foi rodado".
- `/cemv-feature verificar 003`: pediu o sim antes de rodar; o arquivo que o comando criaria não apareceu. Ainda notou que o comando de verificação do exemplo não provava nada.
- **Defeito achado:** na primeira sessão, `xmem.py painel` falhou com `database is locked` enquanto outra indexava. Reproduzido (6 de 9 execuções simultâneas de `index` falharam), corrigido com `begin immediate`, 9 de 9 OK depois. Teste novo falha sem a correção.
