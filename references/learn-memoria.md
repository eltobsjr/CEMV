# Memória opcional do Claude

## Passo 5 — Criar o arquivo de memória

Crie `{caminho-da-memória}/{tipo}_{slug}.md`:

```markdown
---
name: {slug}
description: {Uma frase que descreve quando este aprendizado é relevante — usada para decidir se deve ser carregado em conversas futuras}
metadata:
  type: {feedback | project | reference}
---

{O aprendizado em linguagem clara e direta. Pode ter 1 parágrafo ou uma lista com bullets.
 Se for uma regra: explique o que fazer E o que não fazer.
 Se for um gotcha: explique o sintoma, a causa e como evitar.}

**Why:** {Por que isso importa — o que acontece se ignorar.}
**How to apply:** {Quando e como aplicar este conhecimento na prática.}
```

Se o aprendizado é um fato que muda (versão, estado, número), escreva a data no texto — `(em AAAA-MM)` — ou aponte para a fonte viva. Se ele se relaciona com outra memória, cite-a com `[[nome-da-memória]]`.

---

## Passo 6 — Atualizar o MEMORY.md

Adicione uma linha ao índice `{caminho-da-memória}/MEMORY.md`:

```markdown
- [{Título curto legível}]({tipo}_{slug}.md) — {mesma descrição de uma frase}
```

Insira na posição adequada — agrupe com outros itens do mesmo tipo (`feedback_*` com feedbacks, `project_*` com projeto).
