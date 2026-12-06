# Modelo da spec padrão (/cemv-feature)

Carregado só para spec **padrão** ou **grande**; a mini-spec está no próprio `SKILL.md`.

Nome do arquivo: `{NNN} - {NomeDaFeature}.md`

```markdown
---
data: {data-de-hoje}
status: planejada
resumo: {uma frase: o que a feature entrega e para quem}
---

# {NNN} — {Nome da Feature}

## Objetivo

{O que esta feature entrega para o usuário. Uma ou duas frases diretas.
 Foco no valor, não na implementação.}

## Critérios de aceitação

| # | Critério | Verificação | Status |
|---|---|---|---|
| CA01 | {Comportamento esperado, verificável} | `{comando ou teste que volta passa/falha}` | 🔲 Pendente |
| CA02 | {Comportamento esperado, verificável} | `{comando ou teste}` | 🔲 Pendente |
| CA03 | {Comportamento esperado, verificável} | {passo manual curto, só se não houver comando} | 🔲 Pendente |

{Adicione quantos CAs forem necessários.
 Cada CA deve ser verificável: "o botão aparece quando..." não "funciona bem".
 A coluna Verificação prefere comando ou teste automatizado (`pytest tests/x.py::test_y`, `curl ... | grep`).
 Passo manual só quando não há como automatizar. Critério sem verificação não fecha.
 "deve" e não "deveria": o agente preenche lacuna com suposição.}

## Escopo

### Inclui
- {O que está dentro do escopo desta feature}

### Não inclui
{Se houver algo que poderia ser confundido como parte da feature mas não está no escopo.
 Omitir esta seção se não houver ambiguidade.}

## Dependências

{Outras features, sistemas externos, ou trabalho de terceiros necessários antes de implementar.
 Omitir se não houver.}

## Notas técnicas

{Detalhe de implementação: componentes afetados, restrições técnicas. É o que mais envelhece, então fica
 aqui e **fora dos critérios**: os CAs dizem o que tem de ser verdade, não em qual arquivo ou função.
 Uma escolha que deva sobreviver à feature vira `/cemv-decision`. Omitir se ainda não houver nada definido.}
```
