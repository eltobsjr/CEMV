---
name: secondbrain-setup
description: |
  Configura o SecondBrain completo de um projeto de software: explora o repositório,
  faz perguntas de setup e gera as 3 camadas de documentação + memória persistente.
  
  Use esta skill sempre que o usuário pedir para:
  - "configurar o secondbrain"
  - "setup do projeto"
  - "inicializar a memória do projeto"
  - "criar o vault do projeto"
  - iniciar um projeto novo no Claude Code
  
  Não espere que o usuário diga exatamente "secondbrain" — qualquer pedido de
  "organizar a documentação do projeto", "criar estrutura de memória" ou
  "deixar o Claude preparado para este projeto" também deve acionar esta skill.
argument-hint: "[--import-history | --estrutura]"
---

# SecondBrain Setup

Configure a documentação persistente e a memória do Claude Code para este projeto.

**Ordem obrigatória: detectar → explorar → perguntar → gerar. Não gere nada antes de concluir as perguntas.**

---

## Passo 0 — Detectar se já existe SecondBrain

```bash
ls -d *SecondBrain/ 2>/dev/null
ls *SecondBrain/_secondbrain.md 2>/dev/null
```

**Se encontrar uma pasta `{NomeProjeto}SecondBrain/`**, o projeto já foi configurado.
Não refaça o setup do zero.

- **Vault sem `_secondbrain.md`** (anterior ao esquema 2): rode a **migração assistida** de `../../references/vault-resolve.md` (seção 3) — inferir a estrutura que já existe, mostrar o plano, esperar confirmação, escrever só o manifesto. Respeite as pastas e nomes próprios do projeto.
- **`--estrutura` em `$ARGUMENTS`**: mostre o manifesto atual e deixe o usuário ligar/desligar módulos, renomear papéis, registrar pastas em `extras` e ajustar `nomes`, `versionado` e `hooks`. Grave só o `_secondbrain.md`.
- **Caso contrário**, pergunte:

> "Este projeto já tem um SecondBrain configurado ({NomeProjeto}SecondBrain/).
> O que você quer fazer?
> 1. Atualizar — revisar stack, regras e memória sem apagar o que existe
> 2. Recriar — apagar e gerar tudo do zero (⚠️ perde devtracks e documentação existente)
> 3. Cancelar"

- Se escolher **Atualizar**: pule para o Passo 1 (explorar), depois Passo 2 (perguntar com os valores atuais pré-preenchidos), e no Passo 3 edite apenas os arquivos desatualizados — não sobrescreva devtracks, decisions, features ou HUs existentes.
- Se escolher **Recriar**: avise claramente o que será perdido e aguarde confirmação antes de continuar.
- Se escolher **Cancelar**: encerre sem fazer nada.

**Se não encontrar**, siga o fluxo normal abaixo.

---

## Passo 1 — Explorar o repositório

```bash
python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/detectar.py" . --json
```

Devolve linguagens, testes, CI, linters, documentação existente, monorepo (e pacotes), o **tipo sugerido** (`mobile`, `web-banco`, `cli`) e a **verificação sugerida** (o comando de teste). Leia só o `README.md` para nome e propósito. Execute `pwd` para o caminho absoluto (memória).

**Modo:** `rápido` (padrão; só as perguntas fixas e de estrutura, o resto vem da detecção) ou `completo` (entrevista por tipo de projeto, `../../references/setup-entrevista.md`). Pergunte qual, em uma linha.

---

## Passo 2 — Perguntar

Use `AskUserQuestion` se disponível. Senão, apresente como lista numerada.
Pré-preencha as respostas com o que detectou no Passo 1 — o usuário só confirma ou corrige.

### Perguntas fixas (sempre, nesta ordem)

1. **Idioma** — pt-BR / en-US / outro  
   Pré-preencher: pt-BR se o README estiver em português, en-US caso contrário.

2. **Nome do projeto**  
   Pré-preencher: campo `name` do `package.json` ou nome da pasta raiz.

3. **Descrição em uma frase** — O que faz? Para quem?  
   Pré-preencher: primeira frase útil do README, se disponível.

4. **Stack técnica** — confirmar a detectada ou corrigir  
   Ex: "Next.js 14 + Supabase + Tailwind" ou "Django + PostgreSQL + React"

5. **Trabalha sozinho ou em equipe?**  
   Opções: sozinho / equipe pequena (2–5) / equipe grande (6+)

### Perguntas adaptativas (só se aplicável)

Design system (UI), banco e ORM (backend), plataformas (mobile), issue tracker (equipe), specs formais (HUs, RFCs, PRDs). No modo completo, a entrevista do tipo de projeto em `../../references/setup-entrevista.md` substitui esta lista.

### Perguntas de estrutura (sempre)

- **O vault vai para o git?** Pré-preencha **não** (vault pessoal, no `.gitignore`). Responda **sim** se a documentação é parte do projeto e a equipe a compartilha (ex.: monorepo com vault dentro). Grava `versionado` no manifesto.
- **O projeto tem dados sensíveis?** (startup, cliente, instituição). Pré-preencha **normal**; **alta** grava `sensibilidade: alta`: o vault nunca é sugerido para versionamento. Lembre que, mesmo com `versionado: false`, uma equipe pode entrar depois — o `/audit` avisa.
- **Este vault participa da memória cruzada?** `completo` (outros projetos veem o conteúdo), `titulos` (só título, projeto e data; **padrão** quando a sensibilidade é alta) ou `nenhum` (fora do índice). Grava `crossmem` no manifesto.
- **Quais módulos usar?** `devtrack`, `decisoes`, `features`, `rfcs`, `prioridade`, `estado` (marque os que o projeto realmente usa; dá para ligar outros depois). Pré-marque `devtrack`, `decisoes`, `prioridade` e `estado`.
- **Já tem uma estrutura de pastas própria** (ex.: `docs/`, `requisitos/`)? Se sim, ela entra em `extras`, e os papéis podem apontar para os nomes que você já usa.

### Pergunta livre (sempre por último)

> "Tem alguma regra, convenção ou comportamento que o Claude deve SEMPRE seguir neste projeto?  
> Exemplos:
> - 'nunca commitar sem minha permissão explícita'
> - 'sempre escrever commits em inglês no imperativo'
> - 'nunca modificar arquivos fora da pasta src/themes/'
> - 'sempre perguntar antes de refatorar código existente'
> 
> Escreva quantas quiser, ou deixe em branco se não tiver."

---

## Passo 3 — Gerar as 3 camadas

Use o idioma escolhido em **todos** os textos gerados.  
O nome do vault é sempre `{NomeProjeto}SecondBrain` (sem espaço, CamelCase).

### Camada 1 — CLAUDE.md

Crie `CLAUDE.md` na raiz do repositório. **Mantenha-o curto (abaixo de ~150 linhas):** só o que o Claude precisa em toda sessão. Detalhe longo vai para o vault, e regras específicas por pasta podem ir em `.claude/rules/*.md` com `paths:` no frontmatter (carregam só quando o Claude toca naqueles arquivos). Se o projeto já tem um CLAUDE.md, **não o sobrescreva**: mostre o que acrescentaria e peça confirmação.

> **Modelo 1** (`../../references/setup-modelos.md`, seção "Modelo 1"): abra-o e preencha. Não o reproduza de memória.

---

### Camada 2 — Vault Obsidian

Crie a pasta `{NomeProjeto}SecondBrain/` na raiz do repositório.

**`{NomeProjeto} — Visão Geral.md`**
> **Modelo 2** (`../../references/setup-modelos.md`, seção "Modelo 2"): abra-o e preencha. Não o reproduza de memória.

**`_secondbrain.md`** — manifesto do vault. Gere a partir de `../../references/manifest-template.md`, com `schema: 2`, `versionado`, `modulos` e `papeis` conforme as respostas, e `extras` se o usuário já tem estrutura própria. É o que permite que cada projeto tenha a estrutura que precisar.

**`INDEX.md`** — rode `python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/build_index.py" {vault}` depois de criar as notas (mapa gerado; nunca editar à mão).

**`ESTADO.md`** (se o módulo `estado` estiver ligado) — conforme `../../references/estado-format.md`, com "Agora: setup inicial em {data-de-hoje}".

**`CHECKLIST.md`**
```markdown
# Checklist — {NomeProjeto}

(vazio — preencher conforme necessário)
```

**Pastas dos módulos ligados** (criar com `.gitkeep`; use o caminho que o manifesto der a cada papel). Base: `devtrack/` e `prioridade/`.

**Pastas adaptativas** (criar só se aplicável):
- Frontend (React/Vue/Angular/Next/Svelte...): `components/`
- Backend ou API: `api/`
- Flutter/mobile: `telas/`
- User stories / HUs / PRDs formais: `features/` (ou `HUs/` se o usuário usou essa nomenclatura)
- Issue tracker (exceto "nenhum"): `tasks/`

**`.gitignore`** — **somente se `versionado: false`**, adicionar ao existente (ou criar):
```
# SecondBrain — documentação pessoal local
{NomeProjeto}SecondBrain/
```

Com `versionado: false` o vault é documentação pessoal de cada dev e fica fora do repositório. Com `versionado: true`, **não** altere o `.gitignore` e avise que o vault passa a ser público para quem acessa o repositório: nada de segredos nas notas (o `/audit` confere).

---

### Camada 3 — Memória do Claude Code

**Calcular o caminho** (regra de `../../references/vault-resolve.md`, seção 5 — todo caractere não alfanumérico vira `-`):

```bash
MEM="$HOME/.claude/projects/$(pwd | sed 's|[^A-Za-z0-9]|-|g')/memory"
```

Exemplo: `/home/user/dev/meu_projeto` → `~/.claude/projects/-home-user-dev-meu-projeto/memory/`

Crie os arquivos abaixo nesse caminho.

---

**`MEMORY.md`**
```markdown
# Memory Index

- [Visão geral do projeto](project_overview.md) — Stack, objetivo e estrutura do {NomeProjeto}
- [Idioma de comunicação](feedback_language.md) — Responder sempre em {idioma escolhido}
{Se o usuário deu regras}: - [Regras e convenções](feedback_rules.md) — Regras definidas no setup inicial
{Se equipe + issue tracker}: - [Ferramentas da equipe](project_tools.md) — Issue tracker e fluxo de colaboração
```

---

**`project_overview.md`**
> **Modelo 3** (`../../references/setup-modelos.md`, seção "Modelo 3"): abra-o e preencha. Não o reproduza de memória.

---

**`feedback_language.md`**
> **Modelo 4** (`../../references/setup-modelos.md`, seção "Modelo 4"): abra-o e preencha. Não o reproduza de memória.

---

**`feedback_rules.md`** *(somente se o usuário respondeu regras)*
> **Modelo 5** (`../../references/setup-modelos.md`, seção "Modelo 5"): abra-o e preencha. Não o reproduza de memória.

---

**`project_tools.md`** *(somente se equipe + issue tracker ≠ "nenhum")*
> **Modelo 6** (`../../references/setup-modelos.md`, seção "Modelo 6"): abra-o e preencha. Não o reproduza de memória.

---

## Passo 4b — Importar histórico de commits (flag `--import-history`)

**Somente se `$ARGUMENTS` contiver `--import-history`** (pode vir junto do setup ou sozinho num projeto já configurado). Siga `../../references/import-history.md`: limite de 50 commits, um devtrack por dia e um resumo por commit, gravados nos papéis `devtrack` e `commits` do manifesto.

---

## Passo 4 — Conferir e resumir

Specs e documentos vêm dos modelos, preenchidos por script (`modelos.py preencher`, ver `../../references/setup-entrevista.md`). Confira o que gerou:

```bash
python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/modelos.py" conferir {vault} CLAUDE.md
python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/check_vault.py" {vault}
```

Liste ao usuário o que ficou `[NEEDS CLARIFICATION]`. **Rodar o setup de novo nunca sobrescreve:** o script recusa destino existente; mostre a diferença e pergunte. Imprima:

```
✓ CLAUDE.md criado na raiz
✓ {NomeProjeto}SecondBrain/ criado com {N} arquivos
✓ {N} arquivos de memória criados em {caminho-da-memória}
✓ _secondbrain.md (manifesto) criado
✓ .gitignore atualizado {ou: vault versionado — .gitignore intocado}

Próximos passos:
1. Abra o Obsidian e aponte o vault para: {caminho-absoluto}/{NomeProjeto}SecondBrain/
2. A cada sessão de trabalho, use /devtrack para gerar o log em:
   {NomeProjeto}SecondBrain/devtrack/YYYY-MM-DD - Título.md
3. Use /resume para ver o estado atual do projeto a qualquer momento.
4. Para projetos em equipe: adicione CLAUDE.md ao controle de versão.
   A memória (~/.claude/...) é local — cada dev cria a sua.
```
