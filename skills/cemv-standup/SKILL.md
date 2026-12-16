---
name: cemv-standup
description: |
  Monta o standup (ontem, hoje, bloqueios) a partir do último devtrack e do quadro. Use para a daily ou quando
  pedirem o que reportar.

---

# CEMV — Standup

> **Perfil:** siga `../../references/perfis.md`. No Essencial, use o estado e o git disponíveis. Não exija devtracks nem invente progresso.

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Gera o texto de daily standup a partir do devtrack mais recente.

---

## Passo 1 — Coletar dados

Com o motor, `"${SB:-$HOME/.local/share/cemv/bin}/cemv" painel` dá o último devtrack, o git, o que está em Fazendo, bloqueado, vencendo e os critérios a reconferir. Sem ele: `ls {vault}/{devtrack}/ | sort | tail -1` e `git log --oneline --since="24 hours ago"`.

Leia:
1. O **devtrack mais recente** inteiro
2. O `prioridade/atual.md` se existir — para inferir o que vem a seguir

---

## Passo 2 — Gerar o standup

Formato padrão de daily standup em 3 blocos:

```
🗓 Daily — {data-de-hoje}

✅ Ontem
{O que foi concluído, baseado nos [x] do devtrack e nos commits das últimas 24h.
 Bullets curtos, 1 linha cada. Foco no resultado, não nos detalhes técnicos.}

🔜 Hoje
{O que será feito hoje: com o motor, o que está em Fazendo e A fazer no quadro (`"${SB:-$HOME/.local/share/cemv/bin}/cemv" board show --project <projeto> --status fazendo,a-fazer,revisao`; critério `reconferir` entra em hoje) e o que vence hoje; sem o motor, os [ ] do devtrack e o prioridade/atual.md.
 Máximo 3 itens — os mais próximos na sequência lógica.}

🚧 Bloqueios
{Qualquer dependência externa, pendência de terceiros ou impedimento mencionado
 nos devtracks recentes. Se não houver: "Nenhum bloqueio."}
```

---

## Regras

- **Curto.** Um standup deve ser lido em 30 segundos. Sem detalhes técnicos.
- **"Hoje" são no máximo 3 itens.** Force a priorização.
- **Linguagem humana.** "Implementei o botão de mais resultados" não "Adicionou `DocumentMoreResultsComponent` ao `imports` do `ItemSearchResultListElementComponent`".
- **Adapte o idioma** conforme `feedback_language.md`.

---

## Passo 3 — Entregar

Mostre o standup gerado direto na conversa, sem salvar arquivo.
O usuário copia e cola onde precisar.
