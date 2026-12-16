# Setup de vault sem perfil

### Fluxo legado — gerar as 3 camadas

Use o idioma escolhido em **todos** os textos gerados.
O nome do vault é sempre `{NomeProjeto}SecondBrain` (sem espaço, CamelCase).

### Camada 1 — CLAUDE.md

Crie `CLAUDE.md` na raiz do repositório. **Mantenha-o curto (abaixo de ~150 linhas):** só o que o Claude precisa em toda sessão. Detalhe longo vai para o vault, e regras específicas por pasta podem ir em `.claude/rules/*.md` com `paths:` no frontmatter (carregam só quando o Claude toca naqueles arquivos). Se o projeto já tem um CLAUDE.md, **não o sobrescreva**: mostre o que acrescentaria e peça confirmação.

> **Modelo 1** (`setup-modelos.md`, seção "Modelo 1"): abra-o e preencha. Não o reproduza de memória.

---

### Camada 2 — Vault Obsidian

Crie a pasta `{NomeProjeto}SecondBrain/` na raiz do repositório.

**`{NomeProjeto} — Visão Geral.md`**
> **Modelo 2** (`setup-modelos.md`, seção "Modelo 2"): abra-o e preencha. Não o reproduza de memória.

**`_secondbrain.md`** — manifesto do vault. Gere a partir de `manifest-template.md`, com `schema: 2`, `quadro: manual` (vault novo: nada entra no quadro sem o sim), `versionado`, `modulos` e `papeis` conforme as respostas, e `extras` se o usuário já tem estrutura própria. É o que permite que cada projeto tenha a estrutura que precisar.

**`INDEX.md`** — rode `"${SB:-$HOME/.local/share/cemv/bin}/cemv" build-index {vault}` depois de criar as notas (mapa gerado; nunca editar à mão).

**`ESTADO.md`** (se o módulo `estado` estiver ligado) — conforme `estado-format.md`, com "Agora: setup inicial em {data-de-hoje}".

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
# CEMV — documentação pessoal local
{NomeProjeto}SecondBrain/
```

Com `versionado: false` o vault é documentação pessoal de cada dev e fica fora do repositório. Com `versionado: true`, **não** altere o `.gitignore` e avise que o vault passa a ser público para quem acessa o repositório: nada de segredos nas notas (o `/cemv-audit` confere).

---

### Camada 3 — Memória do Claude Code

**Calcular o caminho** (regra de `vault-resolve.md`, seção 5 — todo caractere não alfanumérico vira `-`):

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
> **Modelo 3** (`setup-modelos.md`, seção "Modelo 3"): abra-o e preencha. Não o reproduza de memória.

---

**`feedback_language.md`**
> **Modelo 4** (`setup-modelos.md`, seção "Modelo 4"): abra-o e preencha. Não o reproduza de memória.

---

**`feedback_rules.md`** *(somente se o usuário respondeu regras)*
> **Modelo 5** (`setup-modelos.md`, seção "Modelo 5"): abra-o e preencha. Não o reproduza de memória.

---

**`project_tools.md`** *(somente se equipe + issue tracker ≠ "nenhum")*
> **Modelo 6** (`setup-modelos.md`, seção "Modelo 6"): abra-o e preencha. Não o reproduza de memória.
