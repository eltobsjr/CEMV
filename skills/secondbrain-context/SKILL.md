---
name: secondbrain-context
description: |
  Gera um briefing compacto de início de sessão: estado atual do repositório,
  pendências abertas e próxima ação recomendada. Otimizado para começar a trabalhar
  imediatamente, não para revisar histórico.
  
  Use esta skill sempre que o usuário pedir para:
  - "me coloca no contexto"
  - "qual é o contexto atual"
  - "por onde eu estava"
  - "o que estava fazendo"
  - "carrega o contexto do projeto"
  - ao iniciar uma nova sessão de trabalho
  
  Diferença do /resume: o /resume é uma revisão histórica completa.
  O /context é um briefing de 30 segundos para começar a trabalhar agora.
---

# SecondBrain — Context

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Briefing rápido de início de sessão. Foco em: onde estou, o que está aberto, o que fazer agora.

---

## Passo 1 — Coletar dados em paralelo

```bash
# Estado do repositório
git status --short 2>/dev/null
git branch --show-current 2>/dev/null
git log --oneline -5 2>/dev/null

# Estado curto e devtrack mais recente
cat {vault}/{estado} 2>/dev/null
ls {vault}/{devtrack}/ 2>/dev/null | sort | tail -1
```

Se `$SB/xmem.py` existir (`../../references/vault-resolve.md`, seção 0), `python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/xmem.py" hook-context` entrega um retrato curto pronto (estado, notas relevantes, itens parados) e `digest "<próximo passo>" --k 5` aprofunda um tema com linhagem e relacionadas. Use no lugar de ler vários arquivos. Para o que está em andamento, `python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}/xmem.py" board show --project <p> --status fazendo,bloqueado` mostra só Fazendo e Bloqueado (o hook já traz uma linha com isso).

Leia:
1. O **`ESTADO.md`** (papel `estado`), se existir — é o retrato curto e já responde "onde estou". Só abra o devtrack mais recente se o `ESTADO.md` não existir ou estiver mais velho que ele (compare `atualizado:` com a data do devtrack). Ao abrir, foque em `## Status` e `## Próximos passos`
2. O **MEMORY.md** — só o índice, para saber o que existe
3. Qualquer arquivo de memória `project_*.md` relevante para o contexto atual
4. O **CHECKLIST.md** do vault, se existir e tiver itens não marcados

**Não leia devtracks antigos.** O mais recente é suficiente para o briefing.

---

## Passo 2 — Gerar o briefing

Produza um output **compacto**. Máximo de 30 linhas. Sem seções desnecessárias.

```markdown
## Contexto — {NomeProjeto} ({data-de-hoje})

**Branch:** {branch atual}
**Último trabalho:** {título do devtrack mais recente} ({data})

### Em aberto
{Com o motor, as pendências vivas vêm de `board show --project <p>` (já sem ruído, repetidos e sem-sinal); cite quantos ficaram ocultos
 (`board summary`), sem listá-los. `board ready --project <p> --limit 5` lista o que já pode começar (em A fazer e sem bloqueio aberto), do mais urgente ao menos: use-o para a "próxima ação". Os critérios das specs também viram cartões (`criterio-spec`): um em Revisão com `reconferir` (o arquivo dele mudou depois da prova) vem antes do resto, e a ação é `xmem.py spec verificar --spec NNN`; os com `sem prova` merecem uma linha: "{N} concluído(s) sem prova". Traga também os prazos: `board agenda --project <p>` mostra o que está atrasado, vence hoje ou está chegando;
 `board semana --project <p>` abre na última semana com registro.}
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
- **Não substitui o /resume.** Se o usuário precisar de histórico completo ou visão de mais de uma sessão, direcione para `/resume`.
