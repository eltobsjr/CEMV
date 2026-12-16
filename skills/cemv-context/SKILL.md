---
name: cemv-context
description: |
  Briefing de 30 segundos para começar a trabalhar agora: estado, pendências e uma próxima ação. Use no início
  da sessão e em "por onde eu estava?" ou "me coloca no contexto"; o histórico completo é o /cemv-resume.

---

# CEMV — Context

> **Perfil:** siga `../../references/perfis.md`. No Essencial, priorize objetivo, próximo passo e prova no estado. Leia outros registros apenas se relevantes.

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Briefing rápido de início de sessão. Foco em: onde estou, o que está aberto, o que fazer agora.

---

## Passo 1 — Coletar dados em paralelo

Com o motor, **um comando** traz o retrato: `"${SB:-$HOME/.local/share/cemv/bin}/cemv" painel` (ESTADO, último devtrack, git, colunas do quadro, prazos, o que pode começar e as specs, em até 25 linhas). `hook-context` acrescenta as notas relevantes e os precedentes; `digest "<próximo passo>" --k 5` aprofunda um tema. Sem o motor: `git status --short`, `git branch --show-current`, `git log --oneline -5`, o `ESTADO.md` e o devtrack mais recente.

Leia:
1. O **`ESTADO.md`** (papel `estado`), se existir — é o retrato curto e já responde "onde estou". Só abra o devtrack mais recente se o `ESTADO.md` não existir ou estiver mais velho que ele (compare `atualizado:` com a data do devtrack). Ao abrir, foque em `## Status` e `## Próximos passos`
2. O **MEMORY.md** — só o índice, para saber o que existe
3. Qualquer arquivo de memória `project_*.md` relevante para o contexto atual
4. O **CHECKLIST.md** do vault, se existir e tiver itens não marcados

**Não leia devtracks antigos.** O mais recente é suficiente para o briefing.

**Quadro manual** (`quadro: manual`): mostre as candidatas de `board propose <p>` e termine o briefing com **uma** pergunta (todas, escolher ou nenhuma); `board add` só depois do sim. Regras: `../../references/quadro-convite.md`.

---

## Passo 2 — Gerar o briefing

Produza um output **compacto**. Máximo de 30 linhas. Sem seções desnecessárias.

```markdown
## Contexto — {NomeProjeto} ({data-de-hoje})

**Branch:** {branch atual}
**Último trabalho:** {título do devtrack mais recente} ({data})

### Em aberto
{Com o motor, o painel já traz as colunas, os prazos, o que "Pode começar" (para a próxima ação) e as specs: um critério
 `reconferir` vem antes do resto (ação: `cemv spec verificar --spec NNN`); concluídos sem prova merecem uma linha.
 Lista completa só se precisar: `board show --project <p>` (ou `board ready`, `board agenda`).}
{Lista dos checkboxes [ ] do devtrack mais recente + CHECKLIST.md.
 Máximo 7 itens. Se tiver mais, agrupe ou priorize.
 Se não houver nenhum: "Nenhuma pendência registrada — pronto para nova tarefa."}

### Repositório
{Só se houver algo relevante:
 - Arquivos modificados não commitados: listar brevemente
 - Branch diferente da main/master: mencionar
 - Se tudo limpo e na branch principal: omitir esta seção inteira}

### Fazer agora
{Uma única ação recomendada, específica e acionável.
 Baseada nas pendências + contexto da memória.
 Não uma lista — force a escolha da prioridade mais alta.}
```

---

## Regras

- **Compacto acima de tudo.** Se cabe em menos linhas, melhor.
- **"Fazer agora" é obrigatório e é sempre um único item.** Se o usuário tiver 5 pendências, escolha a mais urgente ou lógica de sequência.
- **Omita o que não importa.** Repositório limpo na branch certa? Não mencione. Stack técnica? O usuário já sabe.
- **Não substitui o /resume.** Se o usuário precisar de histórico completo ou visão de mais de uma sessão, direcione para `/cemv-resume`.
