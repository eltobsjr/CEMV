<p align="center"><img src="assets/logo/cemv-icon.svg" width="120" alt="Logo do CEMV (antes SecondBrain): um cérebro cuja rede neural é um S, traçado por três nós ligados"></p>

<h1 align="center">CEMV</h1>

<p align="center">
  <b>Contexto · Especificação · Memória · Verificação</b><br>
  Um ciclo de trabalho para projetos de software no Claude Code, com memória que atravessa os projetos.
</p>

<p align="center">
  <img alt="Licença MIT" src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue">
  <img alt="20 skills" src="https://img.shields.io/badge/skills-20-8aadf4">
  <img alt="Plugin do Claude Code" src="https://img.shields.io/badge/Claude%20Code-plugin-c6a0f6">
  <img alt="Motor em Rust" src="https://img.shields.io/badge/motor-Rust-f5a97f">
  <img alt="App Linux" src="https://img.shields.io/badge/app-Linux%20(Tauri)-a6da95">
</p>

<p align="center">
  <a href="#início-rápido">Início rápido</a> ·
  <a href="#o-ciclo-cemv">O ciclo</a> ·
  <a href="#skills-20-agrupadas-pelo-ciclo-cemv">Skills</a> ·
  <a href="#o-vault-de-cada-projeto">Vault</a> ·
  <a href="#memória-cruzada-e-interface">Memória cruzada</a> ·
  <a href="#seus-dados-ficam-só-no-seu-computador">Privacidade</a>
</p>

---

O CEMV (antes **SecondBrain**) é uma suite de **20 skills** para o Claude Code. A cada sessão o agente sabe onde o projeto parou, quais decisões foram tomadas e o que está em aberto, sem você reexplicar nada. Quando um problema já foi resolvido em outro projeto seu, ele acha a solução.

O princípio central: **o agente dizer que testou não vale; vale a verificação rodando.** Cada critério de uma spec traz o comando que o prova, e o motor só roda o que você aprovou.

> **Sobre o nome.** O produto se chama CEMV desde a 0.10 (plugin `cemv`, comandos `/cemv-*`, ferramentas em `~/.local/share/cemv`). **O vault continua com o nome de sempre:** pastas `{Projeto}SecondBrain/` e manifesto `_secondbrain.md`, o "segundo cérebro" de cada projeto. Até a 1.0 os nomes antigos continuam valendo (veja [Vindo da 0.9 ou antes](#vindo-da-09-ou-antes)).

## Sumário

- [Início rápido](#início-rápido)
- [O ciclo CEMV](#o-ciclo-cemv)
- [Skills (20), agrupadas pelo ciclo CEMV](#skills-20-agrupadas-pelo-ciclo-cemv)
- [O vault de cada projeto](#o-vault-de-cada-projeto)
- [Memória cruzada e interface](#memória-cruzada-e-interface)
- [Backup e hooks](#backup-e-hooks)
- [Seus dados ficam só no seu computador](#seus-dados-ficam-só-no-seu-computador)
- [Para quem contribui](#para-quem-contribui)
- [Créditos e licença](#créditos-e-licença)

---

## Início rápido

> **CEMV 1.0.** A janela nova fica em `desktop/`. Veja o [guia de instalação, uso por perfil e reversão](docs/FASE-9.md). Use plugin e binário da mesma versão. Para adaptar vaults que já existem, veja [a adaptação por perfil](docs/FASE-10.md).

**1. Instale o plugin**, dentro do Claude Code:

```
/plugin marketplace add eltobsjr/cemv
/plugin install cemv@cemv
```

**2. Compile e instale o `cemv`** (um binário só: os comandos que as skills e os hooks chamam, o índice e o app), uma vez. Precisa do [Rust](https://rustup.rs). Não há mais motor em Python:

```bash
cd <pasta-do-plugin>/desktop && cargo build --release   # app + comandos (no Linux precisa de WebKitGTK e GTK3 de desenvolvimento)
# ou, só os comandos, sem janela e sem essas bibliotecas:
# cd <pasta-do-plugin>/core && cargo build --release
bash <pasta-do-plugin>/scripts/install-tools.sh
bash <pasta-do-plugin>/scripts/install-tools.sh --check    # confere: tem de terminar com "ferramentas em dia"
```

O instalador grava `~/.local/share/cemv/bin/cemv` (as skills o chamam como `"${SB:-$HOME/.local/share/cemv/bin}/cemv"`) e, quando o binário é o app, o atalho "CEMV" no menu e os ícones. `cemv` sem argumentos abre o app; `cemv <comando>` roda o comando sem abrir janela; no binário só de comandos, `cemv` sem argumentos lista os comandos.

**3. Num projeto qualquer**, no Claude Code:

```
/cemv-setup
```

O Claude explora o repositório, faz perguntas e gera a estrutura. Em projetos existentes, preserve o manifesto e a estrutura até aprovar uma migração separada.

**Assistentes e histórico.** Consulte fontes com `cemv assistente codex contexto "tema"` ou reconstrua uma decisão com `cemv assistente claude linha "001 - Pagamento" --em 2026-01-31`. Veja o [contrato Markdown e JSON](docs/FASE-6.md).

**Memória coletiva.** Consulte precedentes com `cemv solucao buscar "sintoma"`. Cada ficha começa privada. O [guia da fase 2](docs/FASE-2.md) mostra como validar, autorizar um resumo e revisar a reutilização em outro projeto.

**Perfis do vault.** O Essencial começa com dois arquivos. O Estruturado cria pastas quando necessário. O Completo organiza contratos, incidentes e provas. Consulte a [prévia e a migração](docs/FASE-1.md) com `cemv perfil ProjetoSecondBrain --json`. Vaults sem perfil continuam no fluxo legado.

> Se `/cemv-context` não aparecer numa sessão nova, o plugin não carregou: reinicie o Claude Code.

<details>
<summary><b>O ícone do menu de aplicativos não abre o app</b></summary>

Depois de trocar o atalho (por exemplo, ao sair da interface antiga em Python), o menu do GNOME pode continuar com o **atalho velho em memória** e chamar um comando que não existe mais; como o atalho não mostra erro, o clique parece não fazer nada. Para ver o que ele tenta rodar: `journalctl --user --since "-10min" | grep -i cemv`. O instalador já atualiza os caches de ícones e de atalhos; se o menu ainda estiver velho, **saia e entre na sessão**. Enquanto isso, `cemv` no terminal abre o app. Sem Rust nem binário instalado, o atalho não existe: rode o passo 2 do início rápido.
</details>

### Rotina sugerida

| Momento | Comando |
|---|---|
| Início da sessão | `/cemv-context` |
| Travou num erro | `/cemv-recall "descrição do problema"` |
| A spec está pronta? | `/cemv-feature verificar NNN` (roda o comando aprovado e guarda a prova) |
| Novo aprendizado | `/cemv-learn "o que descobriu"` |
| Nova decisão | `/cemv-decision` |
| Fim da sessão | `/cemv-devtrack` |
| De vez em quando | `/cemv-audit` e `/cemv-patterns` |

### Atualizar

```bash
/plugin update cemv@cemv                                   # no Claude Code
(cd <pasta-do-plugin>/desktop && cargo build --release)   # recompila
bash <pasta-do-plugin>/scripts/install-tools.sh            # de novo, no terminal
```

Reinicie o Claude Code: skills e hooks novos só valem numa sessão nova. O hook avisa quando a sessão carregou uma versão mais antiga que a instalada.

### Para quem chega agora

<details>
<summary><b>Já tenho um vault: ele se perde?</b></summary>

Não. Nada é movido, renomeado ou apagado. Num vault sem manifesto, `cemv auto migrar <vault>` mostra o plano e, com `--sim`, copia o vault inteiro para `~/.local/share/cemv/backups/migracao/` antes de gravar só o `_secondbrain.md` inferido. As chaves novas do manifesto (como `tdd-hook`) são opcionais e vêm desligadas.
</details>

<details id="vindo-da-09-ou-antes">
<summary><b>Vindo da 0.9 ou antes (nome antigo)</b></summary>

Instale o plugin novo (`/plugin marketplace add eltobsjr/cemv` e `/plugin install cemv@cemv`; o GitHub redireciona `eltobsjr/secondbrain`) e compile o binário e rode o instalador: ele grava em `~/.local/share/cemv/bin` e deixa em `~/.local/share/secondbrain/bin` um link para o mesmo binário. O motor em Python (até a 0.10) que estiver nessas pastas é **movido** para `~/.local/share/cemv/backups/python-<data>/`, nunca apagado.

- **Dados:** continuam sendo lidos da pasta antiga até você copiá-los. `cemv auto migrar-dados` mostra o plano e, com `--sim`, copia (nunca apaga a antiga).
- **Comandos:** os `/secondbrain-*` são aliases finos (não ocupam contexto) que levam aos `/cemv-*`. As variáveis `SECONDBRAIN_*` valem como reserva das `CEMV_*`.
- **Limpeza:** atalho e ícones antigos saem com `install-tools.sh --limpar-antigo`; as unidades antigas do backup, com `install-backup.sh --limpar-antigo`.
- **Guarda de publicação:** se o hook foi instalado antes (ele chamava o Python), reinstale com `"$HOME/.local/share/cemv/bin/cemv" guard --instalar-hook --force`, dentro do repositório.
</details>

<details>
<summary><b>Idioma</b></summary>

Português do Brasil primeiro: skills, mensagens e documentação. Os textos para o usuário ficam nas skills e no código do motor (`core/src/`). O idioma do *seu* projeto é perguntado no setup e vale para o que for gerado nele.
</details>

---

## O ciclo CEMV

```mermaid
flowchart LR
    C["<b>C</b> · Contexto<br/>onde parei?"] --> E["<b>E</b> · Especificação<br/>o que é pronto?"]
    E --> I(["implementação<br/>TDD proporcional"])
    I --> V["<b>V</b> · Verificação<br/>está mesmo certo?"]
    V --> M["<b>M</b> · Memória<br/>o que fica?"]
    M --> C
```

| | Pergunta | O que acontece |
|---|---|---|
| **C** — Contexto | Onde parei? | O agente começa sabendo o essencial: `ESTADO.md`, painel, notas relevantes e precedentes de outros projetos, sob demanda e com orçamento fixo. |
| **E** — Especificação | O que é "pronto"? | Cada critério de aceitação tem a sua verificação: um comando, um teste ou, sem jeito, um passo manual. Entre E e V fica a implementação, com TDD proporcional ao tamanho (`references/tdd-proporcional.md`). |
| **M** — Memória | O que fica para depois? | Devtrack, decisões e aprendizados. Cada erro vira um aprendizado *proposto*, que só é gravado com o sim do dono. |
| **V** — Verificação | Está mesmo certo? | `cemv spec verificar` roda o comando aprovado, guarda a prova e marca `reconferir` quando o código ligado ao critério muda. |

### As quatro camadas

| Camada | Para que serve |
|---|---|
| **`CLAUDE.md`** | Instruções, stack e regras do projeto para o Claude Code. |
| **Vault Obsidian** | Documentação local legível por humanos (`{Projeto}SecondBrain/`). |
| **Memória do Claude Code** | Contexto persistente entre sessões (`~/.claude/projects/.../memory/`). |
| **Memória cruzada** | Um índice sobre todos os vaults, que busca, relaciona e consolida conhecimento entre projetos. |

Por padrão o vault fica no `.gitignore` (documentação pessoal de cada dev). Se o projeto preferir versioná-lo junto com o código, o setup pergunta e grava `versionado: true` no manifesto.

---

## Regras para todos os projetos

Você escreve a regra uma vez e ela vale em qualquer projeto, atual ou futuro. `cemv regras` (ou a tela **Regras** e a skill `/cemv-regras`) guarda a lista num Markdown seu e a copia para um bloco marcado do `~/.claude/CLAUDE.md` e do `~/.codex/AGENTS.md`, sem tocar no resto. Gravar exige `--sim`, com o texto exato. `cemv regras candidatas` mostra o que você já escreveu nos projetos, só dos que abrem o conteúdo aos outros.

## Skills (20), agrupadas pelo ciclo CEMV

Nenhuma skill saiu nem mudou de nome; o agrupamento é só para achar mais rápido. O V também está no motor (`cemv spec`) e no modo `/cemv-feature verificar`.

### C — Contexto

*O que o agente sabe ao começar.*

| Comando | O que faz |
|---|---|
| `/cemv-setup` | Setup inicial: explora o repo, faz perguntas e gera as camadas. Detecta vault SecondBrain existente e adapta em vez de recriar. `--estrutura` ajusta módulos e pastas; `--import-history` importa o histórico de commits (até 50). |
| `/cemv-context` | Briefing compacto de início de sessão: estado, pendências e próxima ação. Usa o `ESTADO.md` e o `digest` da memória cruzada. |
| `/cemv-resume` | Revisão completa: o que foi feito, pendências abertas e próxima ação. |
| `/cemv-standup` | Daily standup em 3 blocos (ontem / hoje / bloqueios). |
| `/cemv-analyze` | Análise completa em 16 dimensões, com nota geral, top 10 problemas e pontos fortes. Salva `PROJECT_CONTEXT.md`. |
| `/cemv-onboarding` | Guia completo para novos devs. |

### E — Especificação

*O que é "pronto".*

| Comando | O que faz |
|---|---|
| `/cemv-feature` | Spec de funcionalidade com critérios de aceitação (🔲 🔄 ✅ ❌), cada um com a sua verificação. Spec proporcional ao tamanho, precedente de outros projetos antes de escrever e modo `verificar` (roda o comando aprovado e guarda a prova; subagente revisor só para spec grande). |
| `/cemv-rfc` | Proposta formal de mudança técnica com alternativas e pontos em aberto. |
| `/cemv-decision` | Registra uma decisão em formato MADR (contexto, fatores, alternativas, consequências, confirmação), com `status` e `substitui`. |
| `/cemv-board` | Quadro kanban das pendências (Triagem, A fazer, Fazendo, Bloqueado, Revisão, Feito, Descartado). Os cartões vêm das caixas `- [ ]` dos vaults; as decisões ficam em `quadro.md` por projeto (formato do Obsidian Kanban), com backup e sem tocar nas notas de origem. Ver, mover, criar e fazer triagem em lote; `--json` para integrações. |
| `/cemv-readme` | Gera ou atualiza o README do projeto. |
| `/cemv-regras` | Vê, sugere e grava as regras que valem em todos os projetos, sempre com o seu sim ao texto exato. |

### M — Memória

*O que fica para depois.*

| Comando | O que faz |
|---|---|
| `/cemv-devtrack` | Gera o log da sessão, reescreve o `ESTADO.md`, regenera o `INDEX.md` e reindexa a memória cruzada. |
| `/cemv-learn` | Registra no vault ou na memória autorizada do cliente. Antes de gravar, roda a checagem de absorção (duplicata, substituição, segredo). |
| `/cemv-recall` | **Memória cruzada:** procura nos outros projetos uma solução, decisão ou aprendizado para o problema atual. |
| `/cemv-patterns` | Encontra o que se repete em 2+ projetos e registra o padrão no vault global. |
| `/cemv-postmortem` | Post-mortem: linha do tempo, causa raiz, impacto e plano de ação. |
| `/cemv-release` | Release notes, CHANGELOG e tag git, ou só o CHANGELOG (antigo `/changelog`). Nunca cria tag sem pedido e confirmação, nem faz push. |
| `/cemv-backup` | Backup dos vaults e da memória para HD externo, em cópia simples e sem apagar nada. |

### V — Verificação

*Está mesmo certo.*

| Comando | O que faz |
|---|---|
| `/cemv-audit` | 16 verificações: links, caminhos, tarefas abandonadas, devtracks, memórias conflitantes, vault x manifesto, limites do `MEMORY.md`, frescor, segredos, equipe nova em vault privado, índice/estado/backup, integridade de caminhos e memória cruzada (parados, contradições, duplicatas). |

**Verificação no motor:** `cemv spec status|verificar|aprovar` roda o comando da coluna Verificação de cada critério **só depois de o dono aprovar o texto exato** (aprovação fora do vault), guarda a prova (resultado, data, commit, trecho) e marca `reconferir` quando um arquivo ligado ao critério muda. Passo manual nunca roda.

### Qual usar quando

*As que parecem se repetir.*

| Eu quero... | Use | Por quê |
|---|---|---|
| Começar a trabalhar agora (30 segundos) | `/cemv-context` | Briefing curto: estado, pendências e próxima ação. Não revisa histórico. |
| Entender tudo o que aconteceu até aqui | `/cemv-resume` | Revisão histórica completa; mais lenta e mais longa. |
| Dizer ao time o que fiz | `/cemv-standup` | Sai do devtrack mais recente (ontem / hoje / bloqueios). Não olha o quadro. |
| Ver, mover ou criar pendências | `/cemv-board` | Quadro interativo (Triagem → Feito); as decisões ficam em `quadro.md`. |
| Uma lista de prioridades escrita no vault | `/cemv-board` (prioridades) | Grava `prioridade/atual.md` sem caixas, a partir do quadro; a ordem vai com `--prioridade`. (Antigo `/priority`.) |

Regra prática: **`/cemv-board` é onde a pendência vive; as prioridades escritas são um retrato dela.** Se só quer saber o que fazer agora, `/cemv-context`.

### Quadro: calendário, prazo e pendência viva

<details>
<summary><b>Calendário por semana, prazo e janelas</b></summary>

A página Quadro abre no **Calendário**, na última semana que tem registro: o que foi feito numa semana fica nela (a data de conclusão manda, não a de quando o cartão surgiu), os abertos ficam na semana em que surgiram e podem ser arrastados para outra semana para planejá-los.

A **Agenda** agrupa por janela de prazo (atrasadas, hoje, esta semana, próxima, mais adiante, sem prazo), com flags: "vence hoje", "chegando" (3 dias) e "atrasado há N dias". **Dentro do prazo nunca é atrasado, e sem prazo nunca atrasa.** Há visão por projeto e visão global, com filtro por semana, situação e projeto.

Na linha de comando: `board semana`, `board agenda`, `board plan`, `board prazo` e `board revisao`. O limite por semana (`quadro-capacidade:`, padrão 7) só avisa. Detalhes na seção 8.3 da arquitetura.
</details>

<details>
<summary><b>Pendência viva, oculta e conciliada</b></summary>

Devtrack é retrato de fim de sessão, e uma caixa `- [ ]` nele fica aberta para sempre se ninguém a reescrever. Em projetos reais, a grande maioria dos itens abertos nunca mais aparece numa sessão seguinte. Por isso o quadro **oculta por padrão** (sem apagar) o que não é pendência viva: pergunta de checklist, frase de estado, item repetido e item sem-sinal (o projeto seguiu 14+ dias e nem o `ESTADO.md` nem a `prioridade/atual.md` o citam). `board summary` mostra quantos há por projeto, `board show --ocultos` lista cada um com o motivo, e uma decisão sua no `quadro.md` sempre vence.

`cemv reconcile <projeto>` confronta as pendências com o git e propõe o que fechar, em três níveis (só o A fecha, com `--aplicar A --sim`). Os repositórios vêm da chave `repos:` do manifesto; os marcados `referencia` só entram sob pedido. O `/cemv-devtrack` concilia a sessão anterior ao abrir e só usa caixa para o que ainda vai ser feito. Detalhes em `docs/ARQUITETURA-MEMORIA-CRUZADA.md`, seção 8d.
</details>

---

## O vault de cada projeto

Cada projeto tem a estrutura de vault que precisar. As skills **não assumem nomes de pasta**: leem o manifesto `_secondbrain.md` na raiz do vault (frontmatter YAML, editável no Obsidian), que mapeia **papéis** (devtrack, decisões, features, prioridade, estado, índice…) para as pastas reais, registra pastas próprias do projeto (`extras`), a convenção de nomes e os campos de frontmatter próprios.

### O que é gerado

```
meu-projeto/
├── CLAUDE.md                          ← instruções para o Claude Code
├── PROJECT_CONTEXT.md                 ← contexto gerado pelo /cemv-analyze
├── .gitignore                         ← {Projeto}SecondBrain/ ignorado (se versionado: false)
└── {Projeto}SecondBrain/              ← vault (estrutura definida pelo manifesto)
    ├── _secondbrain.md                ← manifesto: papéis, pastas próprias, nomes, módulos, privacidade
    ├── ESTADO.md                      ← retrato curto, reescrito a cada /cemv-devtrack
    ├── INDEX.md                       ← mapa do vault (gerado)
    ├── {Projeto} — Visão Geral.md
    ├── CHECKLIST.md
    ├── devtrack/                      ← logs de sessão (AAAA-MM-DD - Título.md)
    ├── commits/                       ← resumo de cada commit (--import-history)
    ├── prioridade/                    ← atual.md gerado pelo /cemv-board
    ├── analise/                       ← relatórios do /cemv-analyze
    ├── decisions/                     ← decisões (MADR) geradas pelo /cemv-decision
    ├── features/                      ← specs geradas pelo /cemv-feature
    ├── rfcs/                          ← propostas geradas pelo /cemv-rfc
    ├── postmortems/                   ← relatórios do /cemv-postmortem
    └── releases/                      ← release notes do /cemv-release
```

Os nomes são os padrões; o manifesto pode apontar cada papel para outra pasta e acrescentar pastas próprias (`requisitos/`, `docs/`, `entregas/`…).

E na memória local do Claude Code:

```
~/.claude/projects/{caminho-com-hifens}/memory/   (todo caractere não alfanumérico do caminho vira `-`)
├── MEMORY.md                          ← índice (só as 200 primeiras linhas / 25 KB são carregadas no início)
├── project_overview.md                ← stack e objetivo
├── feedback_language.md               ← idioma de comunicação
├── feedback_rules.md                  ← regras do projeto (se definidas)
└── project_tools.md                   ← issue tracker e equipe (se aplicável)
```

### Estrutura modular

- **Módulos ligáveis:** ative só o que o projeto usa; mude depois com `/cemv-setup --estrutura` ou editando o manifesto.
- **Vaults existentes não são refeitos.** `cemv infer-manifest` infere o manifesto a partir do que já existe (dry-run), e `cemv add-frontmatter` acrescenta `tipo` e `data` às notas sem frontmatter. Nada é movido, renomeado ou apagado.
- **Quadro por convite:** `quadro: manual` (padrão do setup novo) só mostra o que o dono aceitou pôr no quadro; ao entrar, o `/cemv-context` mostra onde parou, para onde vai e as candidatas (`board propose`) e pergunta uma vez. `derivado` (ou sem a chave) é o comportamento antigo; `off` desliga. Regras em `references/quadro-convite.md`.
- **Pasta nova não é "desorganização":** o `/cemv-audit` valida o vault contra o manifesto dele.
- **`ESTADO.md`:** retrato de uma página, reescrito a cada `/cemv-devtrack`, que `/cemv-context` lê no lugar do devtrack inteiro.
- **`INDEX.md`:** mapa do vault (tipo, data e título de cada nota), gerado por `cemv build-index` sem modelo.
- **Relações entre notas** (frontmatter, opcionais): `substitui`, `contradiz`, `estende`, `implementa`, `referencia`, `relacionado` e `origem` (de qual nota/projeto veio). Uma nota substituída nunca é apagada: só muda de `status` e some da busca por padrão.

### Privacidade por vault

`sensibilidade: alta` marca vault de startup/institucional. `crossmem: completo | titulos | nenhum` define o que **outros projetos** enxergam na busca cruzada (padrão `titulos` para sensibilidade alta). A política falha fechada: valor inválido no manifesto vale como o mais restrito, e fora de um projeto vale a política da nota (`--sem-politica` libera, só na mão). O vault só vai ao git quando o projeto tem equipe, e o `/cemv-audit` avisa se uma equipe entrar depois.

Detalhes: [`references/vault-resolve.md`](references/vault-resolve.md) e [`references/manifest-template.md`](references/manifest-template.md).

---

## Memória cruzada e interface

### O motor: `cemv` (`core/`)

Escrito em Rust, com busca local por palavras e [vetores opcionais](docs/FASE-4.md). Mantém um índice derivado (SQLite + FTS5) sobre todos os vaults, a memória do Claude Code e os `CLAUDE.md`. Busca híbrida (RRF), arestas tipadas, linhagem de substituição e os comandos `recall`, `digest`, `absorb-check`, `patterns`, `dups` e `insights`; mais o quadro (`board`), as specs (`spec`), o painel, a conciliação com o git, os hooks, o `check` de integridade do vault e a guarda de publicação. O índice pode ser apagado e reconstruído a qualquer momento: **os `.md` continuam sendo a fonte da verdade.**

### Janela da versão 1.0

A pasta `desktop/` contém a janela nova, com 11 áreas sobre o motor Rust. [Guia da interface e dos atalhos](docs/FASE-9.md). Sem argumentos, o binário abre a janela. Com argumentos, executa a CLI.

### App anterior em app/

Um app nativo (Tauri, para Linux) que é o **mesmo binário** do motor. É um fork do [Opensidian](https://github.com/jpzk/opensidian) (editor de notas compatível com Obsidian, GPL-3.0-or-later; veja [`app/UPSTREAM.md`](app/UPSTREAM.md)) com as telas do CEMV por cima. Abra pelo atalho "CEMV" no menu ou com `cemv`; cada vault abre em outra janela. As telas do CEMV ficam no botão **CEMV** e têm seletor de projeto (inclui "Todos os projetos"):

<p align="center"><img src="assets/screenshots/app-quadro.png" alt="Quadro do app: semanas, abertas, em andamento e feitas" width="49%"> <img src="assets/screenshots/app-specs.png" alt="Specs: critérios, comando a aprovar e situação" width="49%"></p>
<p align="center"><img src="assets/screenshots/app-inicio.png" alt="Início: o que fazer agora e onde o projeto está" width="49%"> <img src="assets/screenshots/app-insights.png" alt="Insights: atividade, prazos, itens parados e saúde do quadro" width="49%"></p>
<p align="center"><sub>Telas do CEMV renderizadas com o JSON real do motor sobre um vault fictício (dois projetos inventados), nunca sobre dados reais.</sub></p>

| Tela | O que tem |
|---|---|
| **Início** | Onde o projeto parou, a próxima ação, o que está parado e o que precisa de atenção. |
| **Quadro** | Calendário por semana, agenda por prazo, kanban, lista e visão por projetos. Mover (também arrastando), planejar semana, prazo, criar cartão, descartar em lote; filtros e atalhos (`n` novo, `l c a` troca a visão). Gravar em vault sensível ou versionado pede confirmação. |
| **Specs** | Critérios de cada spec e o estado da prova. Aprovar mostra o **texto exato** do comando; verificar roda só o aprovado, com a saída ao vivo. |
| **Insights** | Atividade por projeto, itens parados, projetos sem devtrack, contradições e a saúde do quadro. |
| **Notas** | Busca com escopo (este projeto, todos, outros) e leitor com os links entre notas. |
| **Grafo dos projetos** | Gera o mapa entre projetos (só títulos e ligações) e abre no grafo do app, uma cor por projeto, com filtros por tipo, projeto e "entre projetos". |

Só o Quadro grava, e só `quadro.md` (com backup fora do vault). Limitações: "Abrir nota" abre o vault do projeto em outra janela, sem ir direto à nota; o identificador do app e os arquivos de configuração (`~/.opensidian.json`) ainda são os do upstream.

### Vault global

`~/GlobalSecondBrain/`: um cartão por projeto (só ponteiros), `padroes/`, `licoes/` e `docs/`.

### Qualidade da busca (medida por você)

`cemv eval` mede `hit@3`, `hit@5` e MRR contra casos seus em `~/.local/share/cemv/eval_local.json` (o repositório não traz casos, por ser público; formato no cabeçalho de `core/src/avaliar.rs`). Não existe ainda o `--auto` (consultas geradas do índice) nem a linha de base do antigo `eval_xmem.py`, que está na tag `python-final`.

A busca é lexical: entende siglas e termos técnicos bem, acha flexões em português (autenticar, autenticação), e o título, o projeto e o tipo da nota contam como contexto. Sinônimos ficam por conta de quem busca (`recall --tambem "outra forma de dizer"`, repetível, com as listas fundidas por RRF). Os casos podem ser dos tipos `acha`, `atual` (a nota nova vence a superada) e `nenhuma` (nada no acervo responde), e o resultado sai com intervalo de confiança.

Arquitetura completa, limiares e limites: [`docs/ARQUITETURA-MEMORIA-CRUZADA.md`](docs/ARQUITETURA-MEMORIA-CRUZADA.md).

---

## Backup e hooks

- **Backup em HD externo:** Em volumes POSIX, a cópia acompanha os modos de acesso dos arquivos. FAT, exFAT e NTFS dependem das opções de montagem. O backup não preserva proprietário, grupo ou ACLs. `scripts/backup.sh` copia vaults, `CLAUDE.md` e memória para um HD que você marcou (`init`), em cópia simples. **Nunca apaga:** versões antigas vão para `_versoes/`. Cada backup grava um `MANIFEST.sha256`: `backup.sh verify` confere uma amostra (ou `--all`) e `backup.sh restore-test` restaura um arquivo ao acaso e o compara; arquivos acima do limite de tamanho, que o rsync pula, viram aviso. `scripts/install-backup.sh` instala um gatilho do systemd (sem sudo) que roda o backup ao conectar o HD.
- **Hook de início de sessão** (`hooks/`, opcional, desligado por padrão): com `hooks: true` no manifesto, injeta o estado do projeto e até 4 notas relevantes, cada uma com data, idade e status (no máximo 1.500 caracteres, sem chamar modelo), e avisa que nota é registro: se discordar do código, vale o código. Também roda depois de uma compactação (`compact`), para o contexto não se perder, e traz as specs (pendentes, a reconferir), o que as mudanças sem commit afetam e precedentes de outros projetos (só título e link). Um hook de fim de sessão (`session-end.sh`) deixa um marcador local, e a sessão seguinte avisa se o dia acabou sem `/cemv-devtrack`. O texto sai como `additionalContext`, com as tags do sistema neutralizadas.
- **Hook de TDD** (`tdd-hook: true` no manifesto, chave própria, desligado por padrão): ao editar um arquivo, avisa quais critérios de spec e quais testes ele afeta. Só avisa; nunca roda teste.

---

## Seus dados ficam só no seu computador

O repositório é público e contém só a ferramenta. O que é seu fica fora dele, no seu computador: os vaults de cada projeto, o índice (`~/.local/share/cemv/xmem.db`), os backups, os casos de avaliação (`eval_local.json`) e uma lista de termos proibidos (`denylist.txt`).

A **guarda de publicação** usa essa lista, mais os nomes dos projetos que o índice conhece, para barrar commit e push que citem qualquer um deles, e também caminho da pasta pessoal, e-mail e chaves. Instale uma vez, neste repositório: `cemv guard --instalar-hook`. No CI roda só a parte genérica, porque os nomes não existem lá.

---

## Para quem contribui

### Testes

```bash
(cd core && cargo test)                           # motor: privacidade, quadro, specs, mapa, orçamento das skills
(cd app/src-tauri && cargo test)                  # app (testes do upstream mais os do CEMV)
python3 -I -m unittest discover -s tests          # documentação (números, versões, skills) e backup; só a biblioteca padrão do Python
cemv orcamento                                    # quanto cada skill custa de contexto (caracteres e tokens estimados)
cemv check <pasta-do-vault>                       # integridade de um vault (e do ciclo de vida das notas)
cemv check --nota <arquivo.md>                    # confere uma nota recém-gravada
cemv proximo decisoes                             # próximo número sequencial (decisoes, features, rfcs, postmortems)
claude plugin eval . --tag free --runs 1 --no-publish --allow-tools Write   # evals/: a skill certa dispara e nada grava antes do sim (gasta chamadas do modelo)
```

O motor tem poucos testes (19: comandos principais, privacidade entre projetos, quadro, specs, mapa, guarda, eval e orçamento das skills); o app roda os do upstream mais os do CEMV (mais de mil). Até a 0.10 o motor era verificado contra o Python (375 testes e 14 comparações de saída); esse conjunto saiu junto com o Python e está na tag git `python-final`. Ampliar a cobertura do motor é trabalho que ficou por fazer.

Casos que tocam vault sensível ficam fora do repositório, em `~/.local/share/cemv/eval_local.json` (carregado sozinho).

### Estrutura do repositório

```
cemv/
├── .claude-plugin/                    ← plugin.json e marketplace.json
├── CLAUDE.md                          ← instruções do próprio repositório
├── LICENSE                            ← MIT
├── skills/                            ← as 20 skills (uma pasta por skill) e os aliases secondbrain-*
├── hooks/                             ← SessionStart e SessionEnd opcionais (hooks.json, session-start.sh, session-end.sh)
├── core/                              ← motor em Rust (`cemv-core`, MIT): todos os comandos; o binário só de linha de comando
├── app/                               ← app (fork do Opensidian, GPL-3.0-or-later); o binário `cemv` com janela e comandos
├── scripts/
│   ├── install-tools.sh               ← instala o binário em ~/.local/share/cemv/bin, ícones e atalho
│   └── backup.sh / install-backup.sh  ← backup em HD externo (só copia) e gatilho ao conectar o HD
├── assets/                            ← logo (SVG e PNG, gerado por build_logo.py) e capturas de tela do app
├── references/                        ← protocolo comum, modelo do manifesto, formato do ESTADO, devtrack, TDD proporcional
├── modelos/                           ← modelos do setup: app mobile, web com banco, CLI e oito documentos
├── docs/                              ← arquitetura da memória cruzada e guia do porte para Rust
├── tests/                             ← testes de documentação e de backup (Python, só biblioteca padrão)
├── evals/                             ← casos do `claude plugin eval` e GATILHOS.md (as frases de cada skill)
├── package.json
└── README.md
```

Antes de propor commit, rode a suíte de testes acima. O repositório é público: nada dos seus projetos pode entrar nele; use exemplos fictícios (`app-loja`, `projeto-exemplo`).

---

## Créditos e licença

O desenho da memória cruzada (busca híbrida, linhagem de substituição, checagem de absorção, digest) foi **inspirado no [Memora](https://github.com/agentic-box/memora)** (MIT), analisado direto no código-fonte. Aqui foi adaptado a vaults em Markdown, sem banco como fonte da verdade e com o Claude da sessão como classificador. Os padrões de detecção de segredos seguem os do Memora.

Licença [MIT](LICENSE), exceto a pasta `app/`: é um fork do [Opensidian](https://github.com/jpzk/opensidian) sob [GPL-3.0-or-later](app/LICENSE) (origem em [app/UPSTREAM.md](app/UPSTREAM.md)).
