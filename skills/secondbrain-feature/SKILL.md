---
name: secondbrain-feature
description: |
  Cria uma spec de funcionalidade estruturada com critérios de aceitação e rastreamento
  de status por critério. Salva no vault Obsidian do projeto.
  
  Use esta skill sempre que o usuário pedir para:
  - "cria uma feature"
  - "documenta essa funcionalidade"
  - "cria spec da feature X"
  - "anota os critérios de aceitação"
  - "cria uma HU"
  - "documenta os requisitos de X"
  - "/feature verificar 003" ou "confere se a feature X está pronta" (verificação independente)
  - quando for começar a implementar uma funcionalidade nova e quiser registrar o escopo antes
argument-hint: "[nome da feature] | verificar [NNN]"
---

# SecondBrain — Feature

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Cria um documento de spec de funcionalidade com critérios de aceitação rastreáveis.

---

## Passo 1 — Capturar o nome da feature

**A) O usuário passou junto com o comando:**
> `/feature DocumentMoreResults — botão de resultados semânticos no card de busca`

Use como título de partida.

**B) O usuário só digitou `/feature`:**

Pergunte:
> "Qual é o nome ou descrição curta da feature?"

---

## Passo 1b — Escolher o tamanho da spec

A spec é proporcional à tarefa. Uma spec maior que o trabalho só dá o que revisar.

| Tamanho | Quando | O que escrever |
|---|---|---|
| **Mini** | bug pequeno, ajuste de texto ou de estilo, mudança em 1 arquivo | Objetivo em uma linha e **1 critério** com verificação. Sem Escopo, Dependências nem Notas técnicas |
| **Padrão** | funcionalidade nova ou mudança que toca vários arquivos | O modelo completo do Passo 5 |
| **Grande** | muda arquitetura, afeta mais de uma pessoa ou há alternativas reais | Proponha um `/rfc` antes da spec; a spec vem depois da decisão |

Em dúvida entre dois tamanhos, escolha o menor e diga isso ao usuário. O teste vem antes do código na mesma medida (mini: 1 verificação; padrão: mostrar o teste falhando antes; grande: RFC, contrato e fatias): `../../references/tdd-proporcional.md`.

---

## Passo 2 — Coletar detalhes (uma pergunta por vez, só se necessário)

Se a conversa já tiver o contexto suficiente, não pergunte. Extraia diretamente.

Caso contrário, pergunte na ordem abaixo, uma de cada vez:

1. "O que esta feature deve fazer? Descreva o comportamento esperado do ponto de vista do usuário."
2. "Quais são os critérios de aceitação? Liste os cenários que precisam funcionar para considerar a feature pronta."
3. "Como cada critério se verifica? Um comando, um teste ou, na falta disso, um passo manual curto."
4. "Há alguma restrição técnica, dependência externa ou escopo explicitamente fora?"

**Não chute o que falta.** Se uma resposta continuar vaga depois de uma pergunta, escreva `[NEEDS CLARIFICATION: a pergunta]` no ponto exato da spec e siga. A spec com marcador aberto fica `status: planejada` e **não está pronta para implementar**; o Passo 7 lista os marcadores.

---

## Passo 2b — Precedente (antes de escrever)

`python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}"/xmem.py precedentes "<objetivo da feature>"` mostra o que outros projetos já resolveram: título e link sempre; trecho só de vault aberto (de vault restrito, só título e link: não abra sem o usuário pedir). Se usar um, registre `referencia: <ref>` no frontmatter da spec e diga ao usuário qual foi.

---

## Passo 3 — Resolver a pasta de destino

Use o caminho do papel `features` no manifesto (`_secondbrain.md`). Ele pode ser `features/`, `HUs/`, `docs/hu/` ou outro — o projeto manda.
Sem manifesto: `features/` se existir, senão `HUs/` (se o projeto usa Histórias de Usuário), senão crie `features/`.
Se o manifesto tiver `campos-extra.features` (ex.: `fase`, `uc`, `us`, `rf`), inclua esses campos no frontmatter e pergunte os valores.

---

## Passo 4 — Gerar o número sequencial

Use o **maior número existente + 1**, não a contagem de arquivos (a contagem quebra quando há lacunas ou o 000):

```bash
python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}"/xmem.py proximo features
```

O comando devolve o maior número + 1 com 3 dígitos (001, 002, 003...), e `001` se a pasta não existir (respeite `nomes.features` se o manifesto definir outro padrão).

---

## Passo 5 — Gerar o documento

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
 Uma escolha que deva sobreviver à feature vira `/decision`. Omitir se ainda não houver nada definido.}
```

**Mini-spec** (Passo 1b): só o frontmatter, o título, `## Objetivo` (uma linha) e a tabela com **um** CA.

---

## Passo 6 — Status dos CAs

Os emojis de status são:
- 🔲 Pendente — não implementado
- 🔄 Em progresso — implementação em andamento
- ✅ Concluído — implementado e verificado
- ❌ Descartado — fora do escopo ou cancelado

O usuário atualiza os status conforme implementa. A skill cria tudo como 🔲 Pendente.

**✅ exige prova.** Quem marca ✅ num CA com comando é o `spec verificar` (Passo 9), depois de a verificação passar; num passo manual, só o "sim" do usuário. "Implementei" não é prova.

---

## Passo 6b — Conferir o que foi gravado

```bash
python3 -I "${SB:-$HOME/.local/share/secondbrain/bin}"/check_vault.py --nota "{vault}/{features}/{NNN} - {Nome}.md"
```

`ERRO` se corrige antes de seguir. `AVISO` entra no Passo 7: sem a coluna Verificação, ou com `[NEEDS CLARIFICATION]` em aberto, a spec não está pronta.

---

## Passo 7 — Confirmar

```
✓ Feature criada: {vault}/{features}/{NNN} - {Nome}.md

CAs registrados: {N}   Sem verificação: {M}   [NEEDS CLARIFICATION] em aberto: {K}
```

Se M ou K forem maiores que zero, liste-os: a spec não está pronta para implementar até fechar.

Mostre o documento gerado para o usuário revisar.
Se quiser ajustar CAs, escopo ou descrição, corrija antes de salvar definitivamente.

---

## Passo 8 — Detectar feature concluída (ao atualizar status dos CAs)

Quando o usuário atualizar o status dos CAs de uma feature existente e **todos ficarem ✅**,
avise automaticamente:

> "🎉 Todos os CAs da feature '{Nome}' estão concluídos.
> Quer registrar isso no changelog? Posso gerar a entrada agora com `/release` (modo changelog)."

Não execute o `/release` automaticamente — apenas sugira. O usuário decide. Proponha também atualizar a spec viva do sistema: `xmem.py spec sistema` mostra o rascunho do `SISTEMA.md` (só o comportamento concluído); grave com `--gravar --sim` só depois do sim.

---

## Passo 9 — Modo `verificar` (`/feature verificar NNN`)

Confere a feature **contra o código**. "Implementei" não é prova: a prova é a verificação rodando. O motor faz o mecânico e devolve saída curta:

```bash
X="${SB:-$HOME/.local/share/secondbrain/bin}/xmem.py"
python3 -I "$X" spec status --spec NNN        # critérios: pendente, em-progresso, provado, reconferir, sem-prova, manual
python3 -I "$X" spec verificar --spec NNN     # roda só os comandos aprovados; grava a prova fora do vault e o Status (✅ passa, 🔄 falha)
```

1. **Aprovação é do dono, nunca sua.** O que voltar `aguarda-aprovacao` vem com o texto exato: mostre-o ao usuário e só depois de um "sim" rode `spec aprovar --spec NNN --sim` (fica aprovado até o texto mudar) ou `spec verificar --spec NNN --sim` (só desta vez). Vault versionado e comando que altera estado pedem o "sim" a cada vez. Regra completa: `../../references/vault-resolve.md`, seção 4.
2. **Passo manual não roda:** pergunte ao usuário se conferiu; só com o "sim" dele o CA vira ✅.
3. Falhou: mostre o trecho e o caminho do log (não leia o log inteiro sem precisar). `reconferir` = arquivo ligado ao CA mudou depois da prova: rode de novo. Veio `aprendizado_proposto` (quebrou depois de provado)? Proponha o `/learn`; nunca grave sem o sim.
4. **Spec grande ou crítica** (Passo 1b, ou o usuário pedir): além disso, chame um subagente com contexto limpo seguindo `../../references/feature-verificar.md` (só o caminho da spec, o intervalo do diff e a saída do passo anterior; nunca a sua opinião). Ele aponta CA sem evidência e **código sem requisito**.
5. Se o código faz algo que a spec não diz e é o certo, **corrija a spec primeiro**; se não é o certo, é achado. Spec e código não divergem em silêncio.
