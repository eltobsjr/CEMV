---
tipo: referencia
resumo: frases que acionavam cada skill, fonte para casos de avaliação
---

# Gatilhos das skills

Frases que acionavam cada skill quando a lista morava na `description` (até a 0.8.4). A description agora tem o gatilho em uma ou duas frases (ela entra no contexto de toda sessão); a lista completa fica aqui, como fonte para casos de avaliação (`evals/<caso>/prompt.md`). Ao mudar uma description, confira se as frases abaixo ainda a acionam.

## /analyze

- "analisa o projeto"
- "faz uma análise completa"
- "revisão técnica do projeto"
- "auditoria do produto"
- "avalia a arquitetura"
- "quais são os problemas do projeto"
- "o que pode melhorar no projeto"
- "análise estratégica"
- "pontos fortes e fracos do projeto"
- "nota para o projeto"
- "o que está bom e o que está ruim"
- quando o usuário quiser uma visão global e crítica do estado atual do projeto

## /audit

- "audita o secondbrain"
- "verifica a memória do projeto"
- "o que está desatualizado"
- "faz uma limpeza da memória"
- "revisa o vault"
- após um período longo sem uso do secondbrain
- quando as respostas do Claude parecerem desconexas com o estado real do projeto

## /backup

- "faz backup do secondbrain"
- "copia os vaults para o HD"
- "marca esse HD para backup"
- "quando foi o último backup"
- "instala o backup automático"

## /board

- "mostra o quadro" / "kanban"
- "o que estou fazendo" / "o que está bloqueado"
- "move isso para fazendo" / "marca como bloqueado"
- "cria uma tarefa" / "anota uma pendência"
- "faz a triagem" / "descarta o que está velho"
- "quais pendências estão paradas"
- "/priority", "atualiza as prioridades", "o que está pendente", "me dá uma lista do que falta", "quais são as próximas tarefas"
- (proativo) Também PROPOR, sem mover nada sozinho, ao começar a trabalhar numa tarefa (mover para Fazendo) e ao concluí-la ou bloqueá-la.

## /context

- "me coloca no contexto"
- "qual é o contexto atual"
- "por onde eu estava"
- "o que estava fazendo"
- "carrega o contexto do projeto"
- ao iniciar uma nova sessão de trabalho

## /decision

- "registra essa decisão"
- "documenta essa escolha"
- "anota por que decidimos X"
- "cria um ADR"
- "salva o racional dessa decisão"
- (proativo) Também PROPOR (e só gravar depois do sim) quando, durante uma conversa técnica, uma decisão importante for tomada e o usuário disser "vamos com X então", "decidido: Y", "optamos por Z" — mesmo sem pedir explicitamente para registrar.

## /devtrack

- "gerar o devtrack"
- "criar o log da sessão"
- "registrar o que foi feito"
- "documentar a sessão"
- ao final de uma sessão de implementação
- (proativo) Também PROPOR (perguntando antes de gravar) quando o usuário disser "terminamos", "por hoje é isso", "pode encerrar" ou qualquer sinal de encerramento de sessão sem ter gerado o devtrack.

## /feature

- "cria uma feature"
- "documenta essa funcionalidade"
- "cria spec da feature X"
- "anota os critérios de aceitação"
- "cria uma HU"
- "documenta os requisitos de X"
- "/feature verificar 003" ou "confere se a feature X está pronta" (verificação independente)
- quando for começar a implementar uma funcionalidade nova e quiser registrar o escopo antes

## /learn

- "salva isso na memória"
- "anota isso"
- "guarda esse aprendizado"
- "registra esse gotcha"
- "lembra disso para o futuro"
- "adiciona isso à memória do projeto"
- (proativo) Também PROPOR (só grava depois do sim) quando um erro acontece (verificação que quebrou depois de provada, suposição corrigida pelo usuário) ou algo surpreende: "não sabia que X", "cuidado com Y".

## /onboarding

- "cria o guia de onboarding"
- "documenta como entrar no projeto"
- "guia para novo dev"
- "como integrar alguém novo"
- ao adicionar alguém novo à equipe

## /patterns

- "quais padrões se repetem nos meus projetos"
- "consolida os padrões"
- "padroniza essa solução entre os projetos"
- "o que eu faço sempre igual"

## /postmortem

- "documenta o incidente"
- "cria o post-mortem"
- "análise do que deu errado"
- "relatório de incidente"
- após um bug em produção, outage, deploy problemático ou falha crítica

## /readme

- "gera o README"
- "atualiza o README"
- "cria a documentação principal"
- "documenta o projeto"
- ao finalizar uma versão ou feature importante

## /recall

- "já resolvi isso em outro projeto"
- "como eu fiz X antes"
- "isso já aconteceu antes?"
- "tem algo parecido em outro projeto"
- "busca nos outros projetos"
- (proativo) Também acionar quando você, ao enfrentar um erro difícil ou uma decisão de arquitetura (auth, RLS, build, deploy, tema, integração), ainda não procurou precedente nos outros projetos.

## /release

- "/release" e "/changelog"
- "gera o changelog" / "atualiza o changelog" / "documenta as mudanças da versão"
- "prepara o release"
- "vamos fazer o release"
- "fechar a versão"
- "gera as release notes"
- "taguear a versão"
- ao preparar um deploy de produção ou publicação de versão

## /resume

- "resumo do projeto"
- "o que está em aberto"
- "qual o estado atual"
- "o que foi feito até agora"
- "me atualiza sobre o projeto"
- antes de começar uma nova sessão de trabalho
- (proativo) Também útil quando o usuário pergunta "o que falta?" ou quer o histórico completo. Para só retomar o trabalho agora ("por onde eu estava?"), a skill é o /context.

## /rfc

- "cria um RFC"
- "proposta de mudança técnica"
- "documenta essa proposta"
- "quero discutir essa mudança antes de implementar"
- antes de mudanças arquiteturais, migração de tecnologia, novos padrões de código
- quando a mudança afeta mais de um dev ou precisa de aprovação

## /setup

- "configurar o secondbrain"
- "setup do projeto"
- "inicializar a memória do projeto"
- "criar o vault do projeto"
- iniciar um projeto novo no Claude Code
- (proativo) "deixar o Claude preparado para este projeto" também deve acionar esta skill.

## /standup

- "gera o standup"
- "resumo pra daily"
- "o que reportar na daily"
- "monta o standup de hoje"
- antes de uma reunião de daily/standup
