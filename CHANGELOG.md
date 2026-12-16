# Changelog

Formato [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/); versões seguem o `plugin.json`. A fonte é o `git log` e os devtracks do vault do plugin.

## [1.1.0] — 2026-12-16

- **Regras para todos os projetos**: `cemv regras`, tela Regras e skill `/cemv-regras`. Uma fonte só, copiada para o Claude Code e o Codex; candidatas vêm dos projetos que abrem o conteúdo.
- **Removidos**: o app anterior em `app/` (fork do Opensidian; continua na tag `v1.0.0`) e os aliases `/secondbrain-*`.
- **Binários publicados** no release, com e sem busca por significado; capturas do README refeitas.
- **Preparar projeto**: nas boas-vindas e em Projetos, lista as pastas sem CEMV (ou recebe um caminho) e abre Claude Code, Codex ou OpenCode com um roteiro de perguntas; a janela não grava nada no projeto.
- **Boas-vindas** na primeira abertura da janela: projetos, privacidade, regras para todos, assistentes e busca; refazível em Ajustes.
- **Mapa de projetos** no Grafo: um nó por projeto, linhas pela quantidade de ligações entre notas, com os pares ao clicar.
- [Fase 10](docs/FASE-10.md) · procedimento de adaptação de vaults existentes, com backup, simulação em cópia, lotes e reversão; roadmap da 1.0 concluído.

## [1.0.0] — 2026-12-16

- **Retomar** abre um terminal com o agente escolhido (Claude Code, Codex ou OpenCode) e o prompt gravado pelo `/cemv-devtrack` na seção `Prompt de retomada` do `ESTADO.md`.
- Janela: fechar ou reindexar não descarta texto não salvo; nota fora do UTF-8 não perde caracteres ao salvar; fim de linha do Windows preservado; `CLAUDE.md` e memória abrem só para leitura; Enter confirma formulários.
- [Fase 9](docs/FASE-9.md) · validação integrada, instalação da janela nova e reversão de atualização.

- [Fase 8](docs/FASE-8.md) · janela nova em `desktop/`, sem código do Opensidian: 11 telas sobre o motor, grafo como fundo, paleta de comandos e prévia antes de gravar. O app anterior continua em `app/`.

- [Fase 7](docs/FASE-7.md) · validação de escala e reconstrução do SQLite, referências restritas sem caminhos e exclusão de arquivos simbólicos na coleta.

- [Fase 6](docs/FASE-6.md) · contrato local cemv.v1 para Codex, Claude e outros clientes, com contexto autorizado e histórico de decisões e provas.

- [Fase 5](docs/FASE-5.md) · prevenção, exceções justificadas, prova por revisão, histórico de TDD e aprendizado local. O quadro sinaliza critérios sem prova. A restauração recusa cópias adulteradas.

- Fase 4 · busca por significado local e opcional (feature `vetores`, `scripts/install-modelo.sh`) e `cemv contexto`, com citação por seção e revisão, orçamento de tokens e omissões explicadas. Veja o [guia](docs/FASE-4.md).
- Fase 3 · `cemv duplicatas`, `contradicoes`, `obsoletos`, `consolidar` e `versao`; métricas em `cemv eval` e linha de base sintética de 100 casos. Veja o [guia](docs/FASE-3.md).
- Exclusão e revogação saem de todos os derivados do índice; ligações, estatísticas de busca e comparações não cruzam para vault restrito.
- Correção de privacidade: o corpo de nota restrita a títulos deixa de ser usado para encontrá-la a partir de outro projeto.
- Fase 2 · Biblioteca privada de soluções, busca autorizada entre projetos via recall, histórico de aplicações e revisão para padronizar correções. Veja o [guia](docs/FASE-2.md).

### Vaults adaptativos da fase 1
- Novo comando `cemv perfil` com sugestão explicada, prévia, aplicação explícita, ativação de pastas sob demanda e cópia do manifesto.
- As 19 skills distinguem o perfil de documentação do risco da tarefa. O estado personalizado alimenta painel, hooks, índice e verificação.

### Estabilização da fase 0
- O CI do motor busca o histórico completo para verificar os arquivos de terceiros, respeita o toolchain de core/ e usa o Cargo.lock.
- A suíte verifica as skills, aliases, instalação limpa, atualização, hooks e restauração em ambiente isolado. A linha de base pode ser repetida com scripts/medir-motor.py.
- O backup propaga alterações de permissões em discos POSIX. Um destino de teste exclui os discos reais da execução.

### Alterado (quebra compatibilidade)
- **O motor passou de Python para Rust** (`core/`, crate `cemv-core`), em um **binário só** (`cemv`): os comandos que as skills e os hooks chamam, o índice e o app. As skills, as referências, os hooks e o instalador chamam `"${SB:-$HOME/.local/share/cemv/bin}/cemv" <comando>` (antes `python3 -I .../xmem.py` e os outros scripts). É preciso compilar o binário (`cargo build --release` em `app/src-tauri/` ou em `core/`) e rodar `scripts/install-tools.sh`; não há mais motor em Python nem reserva.
- `scripts/install-tools.sh` instala só o binário (e `backup.sh`, `install-backup.sh`, ícones e atalho). O motor em Python que existir em `~/.local/share/cemv/bin` e `~/.local/share/secondbrain/bin` é movido para `~/.local/share/cemv/backups/python-<data>/`, nunca apagado. `~/.local/share/secondbrain/bin/cemv` vira um link para o mesmo binário.
- Os hooks de git da guarda de publicação (`cemv guard --instalar-hook`) chamam o binário (o do repositório, o instalado ou o do `PATH`); quem instalou antes deve reinstalar com `--force`.
- O orçamento de contexto das skills caiu (as chamadas ficaram mais curtas).

### Adicionado
- **App** (`app/`, fork do Opensidian, GPL-3.0-or-later): Início, Quadro completo (calendário, agenda, kanban, lista, projetos; mover, planejar, prazo, criar, descartar em lote), Specs (aprovar o texto exato do comando e verificar com saída ao vivo), Insights, Notas e o grafo dos projetos com filtros por tipo, projeto e "entre projetos". O binário do app se chama `cemv`; sem argumentos abre a janela e, com um comando, roda o comando sem abrir janela.
- `cemv mapa`: pasta derivada com título e ligações das notas, para o grafo do app (tags de tipo, projeto e "entre projetos").
- Guarda de publicação: tolera e-mail e caminho de exemplo só em linha idêntica à do original em arquivo de terceiros (`app/`).
- `cemv eval`: mede a qualidade da busca (hit@3, hit@5, MRR) contra casos seus em `~/.local/share/cemv/eval_local.json` (porte do `eval_xmem.py`, sem o `--auto` e a linha de base).
- `core/tests/cli_fumaca.rs`: 11 testes do binário (índice, busca e privacidade entre projetos, quadro, specs, hooks, check, guarda, eval).
- `core/tests/orcamento_skills.rs`: o teto de contexto por skill e o total, que `tests/test_orcamento.py` cobrava.

- App: o seletor inicial lista até 40 vaults recentes (eram 8), para caber um vault por projeto. `install-tools.sh` atualiza os caches de ícones e de atalhos (`gtk-update-icon-cache`, `update-desktop-database`), para o ícone aparecer no menu de aplicativos sem sair da sessão.

### Corrigido
- O menu de aplicativos do GNOME guardava o atalho da interface antiga (`python3 .../gui/cemv_gui.py`) e o clique no ícone falhava sem erro depois da remoção do Python. Contorno: um redirecionador temporário em `~/.local/share/cemv/bin/gui/cemv_gui.py` abre o app novo; some-se com sair e entrar na sessão (o instalador não o cria). Está explicado no README.

### Removido
- Todo o motor em Python (`scripts/*.py`), a interface em GTK4 (`gui/`), os 375 testes Python do motor e da interface e as 14 comparações Rust x Python. Tudo continua na tag git `python-final`. Ficam só os testes Python de documentação e de backup (`tests/`, biblioteca padrão).
- As capturas de tela antigas em `assets/screenshots/` (`grafo`, `quadro`, `leitor`, `insights`) mostram a interface GTK e saíram do README; os arquivos continuam na pasta. Novas capturas do app: `app-*.png`.

## [0.10.2] - 2026-12-07

### Adicionado
- `LICENSE` (MIT), que o `plugin.json` e o README já declaravam.

### Corrigido
- `xmem.py index` dava `database is locked` quando dois rodavam ao mesmo tempo (por exemplo o hook de início de sessão e um comando): em 9 execuções simultâneas no banco real, 6 falharam. A transação agora começa com `begin immediate`, espera o outro e termina (9 de 9 OK). Teste escrito antes e visto falhar.

### Alterado
- README reorganizado: cabeçalho com selos e navegação, sumário, o ciclo em diagrama, skills por grupo, partes longas recolhíveis, interface em tabela e seção para quem contribui. O conteúdo é o mesmo.
- A lista de pastas que a busca de vaults não abre deixou de trazer nomes da pasta pessoal do autor: o que for específico de cada máquina fica em `prune.txt`, nos dados locais (uma pasta por linha, `#` comenta).

## [0.10.1] - 2026-12-06

### Corrigido
- O aviso de "reinicie o Claude Code" depois de atualizar o plugin não disparava quando o registro do plugin antigo vinha antes do novo em `installed_plugins.json`; agora olha todos os registros.
- O instalador deixa `~/.local/share/cemv` com permissão 700.
- `install-backup.sh status` mostra também a unidade antiga enquanto ela existir.

## [0.10.0] - 2026-12-06

O produto passa a se chamar **CEMV** também no nome técnico. **O vault não muda:** pastas `{Projeto}SecondBrain/`, manifesto `_secondbrain.md` e os vaults existentes continuam como estão. Até a 1.0, os nomes antigos continuam valendo.

### Alterado
- Plugin `cemv` (era `secondbrain`): instalação `/plugin marketplace add eltobsjr/cemv` e `/plugin install cemv@cemv`; repositório `github.com/eltobsjr/cemv` (o GitHub redireciona o antigo). Skills `/cemv-*` (eram `/secondbrain-*`).
- Ferramentas em `~/.local/share/cemv/bin`; dados em `~/.local/share/cemv`; variáveis `CEMV_*`; interface `gui/cemv_gui.py`, atalho e ícones `io.github.eltobsjr.CEMV`, logo `assets/logo/cemv-*`; unidades do backup `cemv-backup.*`.

### Compatibilidade (até a 1.0)
- Skills-alias `secondbrain-*`: corpo de uma linha que leva à `cemv-*`, com `disable-model-invocation: true` (não ocupam contexto; só valem digitadas).
- O instalador grava também em `~/.local/share/secondbrain/bin` (skills antigas e o backup antigo continuam funcionando). Os dados são lidos da pasta antiga, arquivo por arquivo, enquanto não existem na nova; `xmem.py auto migrar-dados` mostra o plano e, com `--sim`, copia (nunca apaga a antiga nem sobrescreve a nova).
- `SECONDBRAIN_*` vale como reserva das `CEMV_*`. `gui/secondbrain_gui.py` é um invólucro da `cemv_gui.py`.
- O formato do backup no HD (marca `.secondbrain-backup` e pasta `secondbrain-backup/<máquina>`) não mudou: HDs já marcados continuam valendo.
- Atalho e ícones antigos saem com `install-tools.sh --limpar-antigo`; unidades antigas do backup com `install-backup.sh --limpar-antigo`. O hook da guarda de publicação passa a achar a guarda pela raiz do repositório (pasta renomeada não o quebra); hooks instalados antes: `python3 scripts/guard_publico.py --instalar-hook --force`.

## [0.9.0] - 2026-12-06

O SecondBrain vira **CEMV** (Contexto, Especificação, Memória, Verificação) no que é visível; o nome técnico `secondbrain` (plugin, comandos `/secondbrain-*`, pastas e caminhos) não mudou. Só acréscimos: nenhuma skill, tela, comando ou formato de vault deixou de funcionar.

### Adicionado
- **V:** `xmem.py spec status|verificar|aprovar|afetados|sistema|relatorio` (`scripts/specs.py`): roda o comando da coluna Verificação só depois de o dono aprovar o texto exato (aprovação fora do vault, presa ao hash do texto e ao vault; vault versionado e comando que altera estado pedem o sim a cada vez; passo manual nunca roda), guarda a prova fora do vault, troca só o Status na spec e marca `reconferir` quando um arquivo ligado ao critério muda.
- Quadro lê a tabela de critérios (cartões derivados `criterio-spec`; `reconferir` em Revisão), sem escrever caixas.
- TDD proporcional (`references/tdd-proporcional.md`) e o `tdd-hook` opcional (chave própria, desligado por padrão) que aponta critérios e testes afetados por um arquivo editado, sem rodar nada.
- `xmem.py precedentes` (título e link sempre; trecho só de vault aberto), `xmem.py painel` (o mecânico de /context, /resume, /standup e /audit em poucas linhas), `xmem.py auto` (rascunhos do git, avisos, revisão semanal, migração com cópia antes; só propõe).
- Hook de início com specs, o que as mudanças sem commit afetam e precedentes, no mesmo teto de 1.500 caracteres.
- Spec viva do sistema (`SISTEMA.md`, papel `sistema`), derivada dos critérios concluídos; grava só com o sim.
- Setup: `scripts/detectar.py` (testes, CI, linters, docs, monorepo, tipo e comando de verificação), modos rápido e completo, entrevista por tipo e `modelos/` (app mobile, web com banco, CLI e oito documentos com fonte de verdade e data de conferência) preenchidos por `scripts/modelos.py`, que nunca sobrescreve.
- Interface: páginas **Início** (onde estou e o que faço agora) e **Specs** (critérios, prova, fila reconferir, Verificar com diálogo que mostra o texto exato e saída ao vivo).
- **Quadro por convite:** chave `quadro: manual | derivado | off` (sem a chave, derivado; o `false` antigo continua como antes). Em `manual`, caixas e critérios não viram cartões; `board propose` sugere até 5 candidatas (Próximo passo e Bloqueios do ESTADO e caixas dos últimos 14 dias que não estão no quadro nem foram descartadas) e nunca grava; o hook e o `/context` terminam com uma única pergunta. O setup novo grava `manual`.
- `scripts/orcamento.py` e teste de orçamento de contexto por skill; exemplo de CI e de agendamento em `docs/exemplos/`.

### Alterado
- Descrições das skills com o gatilho em uma ou duas frases (−57% de texto carregado em toda sessão); as frases antigas estão em `evals/GATILHOS.md`.
- `/feature verificar` usa o motor; o subagente revisor fica para spec grande ou crítica. Modelo completo da spec e detalhes do quadro em `references/`.
- README e CLAUDE.md agrupam as 19 skills pelo ciclo CEMV.

## [0.8.4] - 2026-11-19

### Alterado
- **De 21 para 19 skills.** `/release` absorveu `/changelog` (modo "só changelog", que nunca cria tag) e `/board` absorveu `/priority` (seção "Prioridades escritas"). Os gatilhos antigos continuam nas descriptions das skills que absorveram; o histórico das removidas fica no git. `/release` deixou de ser só manual: a regra agora é nunca criar tag sem pedido e confirmação.
- O rótulo "superado" virou **"sem sinal"** (valor `sem-sinal` em `oculto`): é silêncio do projeto, não prova de que o item acabou. Uma conferência no código de dois projetos achou cerca de 20% de itens vivos nessa faixa.

## [0.8.3] - 2026-11-19

### Adicionado
- Penalidade de idade configurável na busca (`SECONDBRAIN_IDADE_METADE_DIAS`, desligada por padrão, piso 0,6; decisão, padrão, aprendizado e memória não envelhecem).

### Alterado
- Os modelos longos de `/analyze`, `/setup` e `/audit` foram para `references/*-modelos.md` e as skills só apontam para eles (de 1.114 para 675 linhas de skill).

### Corrigido
- "Superado" não esconde mais item que fala de chave, segredo, token, senha, rotação, pendência, nem item de roadmap ("futuro", "fase N", RFC). Uma conferência contra o git e o código de dois projetos mostrou itens vivos escondidos por essa regra.

## [0.8.2] - 2026-11-19

### Adicionado
- **P2 e P3-1.** `xmem.py session-close <projeto>` junta a parte mecânica do `/devtrack` (lacuna, devtrack de hoje, git, quadro, conciliação, revisão, agenda) e o SKILL.md do `/devtrack` caiu de 223 para 88 linhas. `xmem.py continuidade` mede quantas caixas abertas nunca reaparecem (o "79%" agora tem comando). `references/fontes-de-verdade.md` diz onde cada fato vive; `/priority` gera visão sem caixas `- [ ]`, e `/resume`, `/standup` e `/context` respondem "o que está aberto?" pelo quadro. Gatilhos proativos de `/devtrack`, `/decision`, `/learn` e `/board` passam a só propor. `repos:` do manifesto exige caminho relativo dentro do projeto, aceita aspas e avisa quando não acha o repositório; `reconcile` usa o branch padrão e o caminho completo do arquivo; as ações do CI ficam fixadas por SHA.

## [0.8.1] - 2026-11-19

### Adicionado
- **O quadro propaga o que você decide.** Mover um cartão para Feito marca `[x]` na nota de origem, Descartado marca `[-]`, e sair de Feito reabre a caixa; o `ESTADO.md` e a prioridade que citam o item ganham `revisar:` (o hook de sessão avisa a IA), e o índice é atualizado na hora. Backup da nota fora do vault; `--sem-propagar` e `--dry-run` disponíveis. Antes, só o `quadro.md` mudava e a IA lia a nota ainda aberta.
- **Guarda de publicação** (`scripts/guard_publico.py`): barra commit e push que citem nome de projeto, de pessoa ou de empresa do dono, caminho da pasta pessoal, e-mail ou chave. A lista de nomes é montada no computador a cada execução (projetos do índice local mais `~/.local/share/secondbrain/denylist.txt`) e nunca entra no repositório. `--instalar-hook` instala os hooks locais; `--tree`, `--range` e `--historico` conferem. No CI roda só a parte genérica.
- **Hook de sessão mais honesto (P0-6).** `ESTADO.md` com `origem: rascunho` não é mais injetado como fato: o hook avisa que é rascunho e aponta o último devtrack. Avisa "N commits depois do ESTADO.md" (a partir de 3, nos repositórios ativos do manifesto). O caminho do `ESTADO.md` só vale dentro do vault (`..`, caminho absoluto e link simbólico para fora são ignorados, também no fallback em shell). `check_vault.py` falha quando o rascunho passa de 7 dias.
- **Integridade do quadro (P1-1).** Gravações do `quadro.md` passam por `flock` (interface e terminal não perdem mais a decisão um do outro), recusam gravar se o arquivo mudou durante a leitura, preservam o que o parser não conhece (seções `##` próprias, texto solto, chaves extras do frontmatter), mantêm o modo do arquivo, fazem `fsync` e guardam backup com microssegundos, modo 600 e rotação (50 por projeto).
- **Índice e hook mais robustos (P1-2).** Link simbólico quebrado ou para fora do vault é ignorado e arquivo ilegível é pulado, sem derrubar a indexação. O hook de sessão abre o banco só para leitura e espera no máximo 0,3 s por um `index` em andamento. A troca de esquema guarda o banco antigo como `.bak`. Dois vaults com a mesma pasta-mãe viram dois projetos (`nome@pasta-avó`). Banco e pasta ficam em 600/700. O id do cartão passou de 24 para 40 bits; ids antigos continuam valendo como prefixo.
- **Instalação (P1-3).** `install-tools.sh --check` confere o que falta ou está defasado (sai com 1) e o instalador grava `VERSION`. As skills chamam as ferramentas com o caminho completo em cada comando (o shell não guarda `$SB`), `/backup` acha o script onde o instalador o grava e `backup.sh` aceita ponto de montagem com espaço. README ganha "Instalar, atualizar e verificar".
- **Interface do quadro sem mouse (P1-4).** Cartões, linhas da lista e trilhos de coluna recebem foco e Enter (a tecla `m` abre o detalhe já no campo de status); `:focus-visible`; a mensagem da interface é validada num ponto só (`board.validar_msg`) e o erro fica na tela até Esc ou clique; selos do tema claro passam de 4,5:1; render guarda foco, rolagem e o rascunho do cartão novo; Esc dentro de um campo só sai dele.
- **Registro de uso (P3-1).** `xmem.py uso` resume o log local `~/.local/share/secondbrain/uso.jsonl` (comando, projeto e ids das notas devolvidas por busca, recall, digest e hook; nunca a consulta nem texto). `SECONDBRAIN_SEM_USO=1` desliga.

### Alterado
- O repositório passa a conter só a ferramenta. O documento de revisão dos `CLAUDE.md` dos projetos do dono saiu do repositório (vai para o vault local), os casos de avaliação ficam todos em `~/.local/share/secondbrain/eval_local.json` (formato em `tests/eval_local.example.json`), e os exemplos reais das skills e da arquitetura viraram exemplos fictícios. Números de uso do dono foram generalizados.
- `check_vault.py` deixa de ter o caminho de uma pasta pessoal embutido no código.
- `.gitignore` cobre os dados pessoais (`*SecondBrain/`, `eval_local.json`, `denylist*.txt`). O histórico do git foi reescrito para remover também o que já tinha sido publicado: nomes, e-mail pessoal do autor (agora o e-mail noreply do GitHub), trailers de atribuição e um print com caminho pessoal. As SHAs dos commits mudaram; quem clonou antes deve clonar de novo.

### Corrigido
- **Privacidade falha fechada (P0-1 a P0-4).** `"nenhum"` entre aspas, `NENHUM` e valores desconhecidos de `sensibilidade`/`crossmem` agora valem como o mais restrito, e o `check_vault` acusa o valor inválido. Mudar o manifesto vale sem reindexar (`sync_policies`). Sem projeto detectado vale a política da nota; `--sem-politica` libera, só na mão. O `absorb-check` respeita a política. Um teste de canário rodou 14 comandos e achou um vazamento real: `board show` imprimia o texto de tarefas de vault restrito; agora o título sai mascarado.
- **Regras de pendência (P0-7).** O estado vivo passa a incluir a memória do Claude (`memory/*.md`) e o `CLAUDE.md`: o que eles ainda citam não vira "superado". Item com "pendente", "ainda não", "bloqueado", "exposto" ou "segredo" nunca vira "superado" sozinho. A regra de narrativa ficou ancorada no começo da frase, com limite de palavra e de tamanho (6 palavras): "Não foi testado em Windows o instalador" e "Nada a ver: corrigir o login" voltam a ser tarefa; pergunta que começa por infinitivo ("Migrar o banco?") continua tarefa; o ponto final não muda o token. Testes novos em `test_pend.py` e `test_hook_estado.py`.
- Documentação: os números de qualidade da busca saíram do README e da arquitetura (dependiam de casos pessoais); seções da arquitetura renumeradas (8, 8.1 a 8.4); `CLAUDE.md` cita as decisões 001 a 013.

## [0.8.0] - 2026-11-18

### Adicionado
- CI no GitHub Actions (`.github/workflows/tests.yml`): suíte do motor em Python 3.11 e 3.13; job da interface com GTK do sistema (passou no runner e agora bloqueia).
- `tests/eval_xmem.py --auto [N]`: consultas de item conhecido geradas do índice real (sem gravar conteúdo no git, sem imprimir texto de vault sensível), `--save` para linha de base com diferença nas execuções seguintes, e `--local` para casos escritos à mão fora do repositório.
- Aviso no hook de sessão quando a sessão carregou uma versão do plugin mais antiga que a instalada (`xmem.plugin_version_notice`).
- README: guia "Qual usar quando" para `/context`, `/resume`, `/standup`, `/board` e `/priority`.
- **Pendências vivas (decisão 011).** `scripts/pend.py` e o `board` passam a ocultar por padrão, sem apagar, o que não é pendência viva: `pergunta` e `narrativo` (só em devtrack), `repetido` e `superado` (o projeto seguiu 14+ dias e nem o `ESTADO.md` nem a `prioridade/atual.md` citam o item). Item que uma sessão posterior marcou `[x]` com outra redação vira Feito (`status_origem: evidencia`). `board show --ocultos`, `board summary` com a contagem de ocultos, `build(ocultos=True)`, e `ocultos_por_projeto` no `insights --json`. Uma decisão no `quadro.md` sempre vence.
- **`xmem.py reconcile <projeto>`** (`scripts/reconcile.py`): confronta as pendências com o git em três níveis de evidência; só o A fecha (`--aplicar A --sim`, etiquetas `#ja-feito #reconciliado`). Lista hashes citados nas notas que não existem em nenhum repositório e avisa de `.git` que o git não reconhece. Commits com mais de 150 arquivos não valem como evidência de arquivo.
- **`repos:` no manifesto** (e `_vault.read_repos`/`detectar_repos`): repositórios `ativo` ou `referencia`; repositório antigo só entra sob pedido. `infer_manifest.py` sugere o bloco.
- `/devtrack` ganha o Passo 0 (concilia a sessão anterior ao abrir) e a regra de onde vai a pendência; `/audit`, `/context`, `/priority` e `/board` passam a usar o quadro filtrado.
- Testes: `tests/test_pend.py` (21 na 0.8.0, com repositórios git temporários).
- **Calendário por semana, prazo e janelas (decisão 012).** `scripts/semana.py` (semana ISO, flags `sem-prazo`, `no-prazo`, `chegando`, `hoje`, `atrasado`, janelas, revisão semanal, capacidade) e campos `semana::`, `prazo::` e `feito-em::` no `quadro.md`. Dentro do prazo nunca é atrasado, e sem prazo nunca atrasa. Comandos `board semana` (abre na última semana com registro), `board agenda`, `board plan`, `board prazo` e `board revisao`. Concluir carimba `feito-em`; a conciliação grava a data do commit. Manifesto: `quadro-alerta:` (dias, padrão 3) e `quadro-capacidade:` (por semana, padrão 7, 0 desliga; só avisa).
- Interface: a página Quadro abre no **Calendário** (faixa de semanas, cabeçalho do sprint, arrastar para uma semana planeja), com **Agenda**, Quadro, Lista e Projetos, filtros por situação e projeto, e visão global. Detalhe do cartão com prazo (data), semana e situação. Insights ganha o cartão **Prazos**. O hook de sessão e `insights --json` informam atrasados, vencendo hoje e chegando.
- Testes: `tests/test_semana.py` (25, com data fixa), incluindo a sintaxe do JS das páginas.

### Alterado
- `tests/eval_xmem.py`: os 7 casos que tocavam vaults de sensibilidade alta saíram do repositório (que é público) e vivem em `~/.local/share/secondbrain/eval_local.json`, carregado sozinho. O histórico anterior do git ainda contém o texto antigo.
- "Parado" passa a valer só para item que veio de **devtrack** (retrato de sessão) e que não tem prazo. Para item de CHECKLIST, feature ou prioridade a idade é a do documento, não de esquecimento, e com prazo quem avisa é a flag. Vale no quadro, nos insights, no hook e no `digest`.
- `xmem.open_items` (hook de sessão, `digest`, `insights`) passa a ler do quadro: o que foi fechado ou descartado no `quadro.md` e o que o motor oculta não conta mais como pendência aberta.

### Corrigido
- O número de linha que o cartão mostra ("Origem: nota, linha N") contava a partir do corpo da nota, sem o frontmatter, e não batia com o arquivo. Agora é a linha do arquivo (esquema do índice v5, reconstrução automática).
- O instalador (`install-tools.sh`) não copiava `semana.py`, e a cópia instalada, que a interface e o hook usam, quebrava no import. Agora um teste exige que todo script do repositório esteja na lista.
- Privacidade: `/patterns` mostrava "Termos em comum" derivados do conteúdo de notas de vaults com `crossmem: titulos`. Agora os termos saem só de notas com política `completo`, e só quando há ao menos duas. Lógica extraída para `xmem.patterns_data`, com teste.
- README: contagem de testes defasada.

## [0.7.0] - 2026-11-18

### Adicionado
- Página **Insights** na interface (atividade por projeto, itens parados, projetos sem devtrack, contradições, saúde do quadro) e `xmem.py insights --json`.
- Grafo: **linha do tempo**, filtro de **etiquetas**, **busca no corpo das notas** (precisa: o trecho contém todos os termos) e **clusters temáticos** por projeto (`xmem.graph_clusters`).
- Quadro: **criar cartão** pela interface, **reordenar** arrastando (a ordem fica no `quadro.md`), modo **Lista**, filtro de **etiqueta**, atalhos (`n`, `/`, `l`, `Esc`) e estados vazios.
- `/learn`, `/decision` e `/devtrack` passam a orientar arestas tipadas (`estende`, `contradiz`, `implementa`, `referencia`) e a atualização do quadro ao fechar a sessão.
- Capturas de tela no README, feitas sobre um vault fictício.

### Corrigido
- Reindexar uma nota alterada podia quebrar o índice (`IntegrityError`) quando era a última indexada: os trechos eram apagados da tabela `chunks` mas não do FTS. Esquema do índice passou a v4 (reconstrução automática; o índice é derivado).

## [0.6.0] - 2026-11-18

### Adicionado
- Skill **`/board`** (21ª) e `scripts/board.py`: quadro kanban com cartões derivados das caixas `- [ ]` e decisões em `quadro.md` por projeto (formato do Obsidian Kanban), backup fora do vault, confirmação para vault sensível ou versionado, descarte em lote com `--sim`.
- Página **Quadro** na interface (arrastar e soltar, detalhe do cartão, visão geral por projeto, triagem em lote) no lugar de "Pendências".
- **Foco em projeto** no grafo: clicar no casco ou no nome do projeto aproxima e isola as notas dele; `Esc` volta.
- Tarefas em andamento como losangos no grafo; `graph --json` com `schema_version` e `--tarefas`; hook de sessão e `insights` com o quadro.
- Interface redesenhada: tokens únicos (`gui/theme.py`, claro e escuro), barra lateral de navegação, busca com escopo, cartões de resultado, leitor com coluna Contexto, grafo com filtros e detalhe encaixados, arestas tipadas com cor e traço.

### Corrigido
- Animação de câmera do grafo (`fit`, ir até a nota) só avançava quando o mouse mexia.
- "Ajustar à tela" deixava o mapa pequeno por causa de nós isolados na periferia (passou a enquadrar pelos percentis 3–97%).

## [0.5.0] - 2026-11-16

### Adicionado
- Motor de **memória cruzada** (`scripts/xmem.py`): índice derivado SQLite + FTS5, busca híbrida (RRF), linhagem, arestas tipadas, `recall`, `digest`, `absorb-check`, `patterns`, `insights`, `dups`.
- Skills `/recall` e `/patterns`; `absorb-check` em `/learn` e `/decision`.
- Interface nativa GTK4 + libadwaita + WebKitGTK (busca, leitor seguro, grafo, pendências).
- Grafo com layout pré-calculado em Python (ilhas por projeto, cache por hash), arestas automáticas sem duplicata.
- Vault global `~/GlobalSecondBrain/`, backup em HD externo (`/backup`, só copia), hook de início de sessão (opt-in), `check_vault.py`.
- Manifesto `_secondbrain.md` (esquema 2), migração assistida e aditiva de vaults existentes, `ESTADO.md`, decisões em MADR.
- Logo: cérebro cuja rede neural é o S do nome.

## [0.1.0 – 0.2.0] - 2026-05-21 a 2026-05-22

### Adicionado
- Suite inicial de skills: `setup`, `devtrack`, `resume`, `learn`, `decision`, `context`, `priority`, `feature`, `audit`, as skills de documentação (`changelog`, `onboarding`, `readme`, `release`, `rfc`, `postmortem`, `standup`) e `/analyze`; `--import-history` no setup.
