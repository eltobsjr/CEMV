---
name: cemv-setup
description: |
  Configura o CEMV de um projeto: detecta stack, testes e CI, pergunta o mínimo e gera CLAUDE.md, vault e
  memória, sem sobrescrever nada. Use para configurar, inicializar ou organizar a documentação e a memória de um
  projeto, mesmo sem a palavra "cemv".
argument-hint: "[--import-history | --estrutura]"
---

# CEMV Setup

> **Perfil:** siga `../../references/perfis.md`. Distinga profundidade da entrevista e perfil do vault. Execute o fluxo adaptativo abaixo antes de gerar arquivos.

Configure a documentação persistente e a memória do Claude Code para este projeto.

**Ordem obrigatória: detectar → explorar → perguntar → gerar. Não gere nada antes de concluir as perguntas.**

---

## Passo 0 — Detectar se já existe vault SecondBrain

```bash
ls -d *SecondBrain/ 2>/dev/null
ls *SecondBrain/_secondbrain.md 2>/dev/null
```

**Troca de perfil com `--estrutura` ou pedido explícito** — use o fluxo adaptativo do Passo 2. Em vault sem manifesto, faça primeiro a migração assistida. Não recrie o vault para alterar o perfil.

**Se encontrar uma pasta `{NomeProjeto}SecondBrain/`**, o projeto já foi configurado.
Não refaça o setup do zero.

- **Vault sem `_secondbrain.md`** (anterior ao esquema 2): rode a **migração assistida** de `../../references/vault-resolve.md` (seção 3) — inferir a estrutura que já existe, mostrar o plano, esperar confirmação, escrever só o manifesto. Respeite as pastas e nomes próprios do projeto.
- **`--estrutura` em `$ARGUMENTS`**: mostre o manifesto atual e deixe o usuário ligar/desligar módulos, renomear papéis, registrar pastas em `extras` e ajustar `nomes`, `versionado` e `hooks`. Para ajustes avulsos grave só o `_secondbrain.md`. Para trocar o perfil, siga a prévia do Passo 2.
- **Caso contrário**, pergunte:

> "Este projeto já tem um vault SecondBrain configurado ({NomeProjeto}SecondBrain/).
> O que você quer fazer?
> 1. Atualizar — revisar stack, regras e memória sem apagar o que existe
> 2. Mudar o perfil — preservar as notas e revisar os caminhos
> 3. Cancelar"

- Se escolher **Atualizar**: pule para o Passo 1 (explorar), depois Passo 2 (perguntar com os valores atuais pré-preenchidos), e no Passo 3 edite apenas os arquivos desatualizados — não sobrescreva devtracks, decisions, features ou HUs existentes.
- Se escolher **Mudar o perfil**, siga o fluxo adaptativo e mantenha as definições de acesso.
- Se escolher **Cancelar**: encerre sem fazer nada.

**Se não encontrar**, siga o fluxo normal abaixo.

---

## Passo 1 — Explorar o repositório

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" detectar . --json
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

### Fluxo adaptativo

Depois de identificar o projeto, informe a equipe conhecida e pergunte pelas integrações externas e pelo risco se isso afetar a decisão. Consulte o plano usando valores reais.

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" perfil "{vault}" --equipe N --integracoes N --risco baixo --json
```

Mostre motivos e aceite a escolha manual. Para um vault existente sem perfil, mantenha o legado salvo pedido de adoção. Para mudanças, mostre a prévia com `--definir essencial|estruturado|completo` usando um único valor. Confira alterações e aplique o mesmo comando com `--sim` só após aprovação. Na criação use `--crossmem` conforme a escolha abaixo. Nunca passe essa opção para um vault existente.

### Perguntas de estrutura (sempre)

- **O vault vai para o git?** Pré-preencha **não** (vault pessoal, no `.gitignore`). Responda **sim** se a documentação é parte do projeto e a equipe a compartilha (ex.: monorepo com vault dentro). Grava `versionado` no manifesto.
- **O projeto tem dados sensíveis?** (startup, cliente, instituição). Pré-preencha **normal**; **alta** grava `sensibilidade: alta`: o vault nunca é sugerido para versionamento. Lembre que, mesmo com `versionado: false`, uma equipe pode entrar depois — o `/cemv-audit` avisa.
- **Este vault participa da memória cruzada?** `completo` (outros projetos veem o conteúdo), `titulos` (só título, projeto e data; **padrão** quando a sensibilidade é alta) ou `nenhum` (fora do índice). Grava `crossmem` no manifesto.
- **Quais módulos usar?** `devtrack`, `decisoes`, `features`, `rfcs`, `prioridade`, `estado` (marque os que o projeto realmente usa; dá para ligar outros depois). Use os papéis do perfil escolhido. No Essencial, dispense esta pergunta se não houver personalizações.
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

## Passo 3 — Aplicar o perfil

Para um perfil escolhido, aplique a prévia aprovada, confira o manifesto, ajuste somente campos acordados de privacidade, módulos e caminhos e complete o estado. Proteja o vault pessoal no .gitignore antes de gravar notas. Em estrutura própria, mapeie primeiro os papéis no manifesto e só então aplique o perfil. No Essencial e no Estruturado pule os modelos e pastas automáticos abaixo. No Completo, preencha somente os documentos necessários. Camadas de memória externas são opcionais. Confira com `cemv check` e resuma apenas o que foi criado. Pare aqui, exceto por importação ou modelos pedidos.

Para a estrutura legada, leia `../../references/setup-legado.md` antes de gerar as três camadas. Preserve documentos e escolhas existentes.

## Passo 4b — Importar histórico de commits (flag `--import-history`)

**Somente se `$ARGUMENTS` contiver `--import-history`** (pode vir junto do setup ou sozinho num projeto já configurado). Siga `../../references/import-history.md`: limite de 50 commits, um devtrack por dia e um resumo por commit, gravados nos papéis `devtrack` e `commits` do manifesto.

---

## Passo 4 — Conferir e resumir

Specs e documentos vêm dos modelos, preenchidos por script (`cemv modelos preencher`, ver `../../references/setup-entrevista.md`). Confira o que gerou:

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" modelos conferir {vault} CLAUDE.md
"${SB:-$HOME/.local/share/cemv/bin}/cemv" check {vault}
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
2. A cada sessão de trabalho, use /cemv-devtrack para gerar o log em:
   {NomeProjeto}SecondBrain/devtrack/YYYY-MM-DD - Título.md
3. Use /cemv-resume para ver o estado atual do projeto a qualquer momento.
4. Para projetos em equipe: adicione CLAUDE.md ao controle de versão.
   A memória (~/.claude/...) é local — cada dev cria a sua.
```
