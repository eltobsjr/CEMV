---
name: cemv-resume
description: |
  Revisão histórica do projeto: o que foi feito nas últimas sessões, o que está aberto e as próximas ações. Use
  em "resumo do projeto", "o que foi feito até agora" ou "o que falta"; para só retomar o trabalho agora, a
  skill é o /cemv-context.

---

# CEMV — Resume

> **Perfil:** siga `../../references/perfis.md`. Retome pelo estado no Essencial. A falta de diário ou índice opcional não bloqueia a retomada.

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Gera um resumo estruturado do estado atual do projeto.

---

## Passo 1 — Coletar dados

Com o motor, comece por `"${SB:-$HOME/.local/share/cemv/bin}/cemv" painel` (ESTADO, último devtrack, git, quadro, prazos e specs em até 25 linhas). Sem o motor: `ls {vault}/{devtrack}/ | sort | tail -5`, `git log --oneline -10` e `git status --short`.

Leia:
0. O **`ESTADO.md`** (papel `estado`), se existir, como ponto de partida — depois confirme com os devtracks
1. Os **3 devtracks mais recentes** completos — para o que foi feito. **A resposta a "o que está aberto?" vem do quadro**, não dos checkboxes: com o motor, `"${SB:-$HOME/.local/share/cemv/bin}/cemv" board show --project <projeto>` (já sem ruído, repetidos e sem-sinal; `../../references/fontes-de-verdade.md`). Os critérios das specs entram como cartões `criterio-spec`; `reconferir` e `sem prova` aparecem no fim de cada linha. Sem o motor, use os `[ ]` dos `## Status`.
2. O **MEMORY.md** e os arquivos de memória relevantes (`project_overview.md`, qualquer `project_*.md`)
3. O **CHECKLIST.md** do vault, se existir

---

## Passo 2 — Gerar o resumo

Produza o resumo no seguinte formato. Adapte o idioma ao projeto (pt-BR ou en-US conforme `feedback_language.md`).

```markdown
## {NomeProjeto} — Estado atual ({data-de-hoje})

### O que foi feito recentemente
{3-5 bullets com as ações mais significativas dos últimos devtracks.
 Foque em features concluídas, bugs corrigidos, decisões tomadas.
 Não liste cada arquivo modificado — sintetize.}

### Pendências em aberto
{O que está aberto, do quadro (`board show`); sem o motor, os checkboxes [ ] dos devtracks recentes e do CHECKLIST.md.
 Agrupe por tema se houver muitas.
 Se não houver pendências, escreva: "Nenhuma pendência registrada."}

### Próxima ação recomendada
{Com base nas pendências e no contexto da memória, qual é a próxima coisa lógica a fazer?
 Uma frase direta, não uma lista.}

### Contexto técnico relevante
{Apenas se houver algo no MEMORY.md que seja crítico para qualquer trabalho futuro —
 ex: uma regra importante, uma pendência de terceiros, um estado parcial de implementação.
 Omitir esta seção se não houver nada urgente.}
```

---

## Regras

- **Seja direto.** O objetivo é orientar o trabalho, não documentar o histórico completo.
- **Pendências abertas são o coração do resume.** Se não tiver nenhuma, diga isso claramente.
- **Não repita o que já está na memória.** Se o usuário já sabe a stack, não liste a stack.
- **Uma próxima ação, não uma lista.** Force a priorização — se tiver 5 pendências, qual vem primeiro?
