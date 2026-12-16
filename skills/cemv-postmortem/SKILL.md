---
name: cemv-postmortem
description: |
  Post-mortem de incidente (linha do tempo, causa raiz, impacto, ações que viram cartões). Use depois de bug em
  produção, queda ou deploy problemático, ou quando pedirem para documentar o incidente.
argument-hint: "[incidente]"
---

# CEMV — Postmortem

> **Perfil:** siga `../../references/perfis.md`. Registre impacto, causa, mitigação e prova. Incidente grave exige registro completo mesmo no Essencial.
> Ofereça registrar soluções e tentativas descartadas. Siga `../../references/solucoes.md`.

> **Vault:** antes de ler ou gravar, resolva o vault e os caminhos conforme `../../references/vault-resolve.md` (manifesto `_secondbrain.md`; se faltar, migração assistida sem mover nada). Neste arquivo, `{vault}` é a pasta do vault e `{devtrack}`, `{decisoes}`, `{features}`, `{prioridade}` etc. são os caminhos que o manifesto dá a cada papel (sem manifesto, valem os padrões).

Documenta um incidente com a estrutura padrão de post-mortem: o que aconteceu,
por que aconteceu, impacto e o que faremos para não acontecer de novo.

O objetivo não é apontar culpados — é entender o sistema e melhorá-lo.

---

## Passo 1 — Capturar o incidente

**A) O usuário passou contexto junto com o comando:**
Use como ponto de partida.

**B) O usuário só digitou `/cemv-postmortem`:**

Pergunte, uma de cada vez:
1. "O que aconteceu? Descreva o incidente em uma frase."
2. "Quando começou e quando foi resolvido?"
3. "Qual foi o impacto? (usuários afetados, funcionalidades indisponíveis, dados perdidos...)"

---

## Passo 2 — Gerar número sequencial

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" proximo postmortems
```

O comando devolve o **maior número + 1** (a contagem de arquivos quebra com lacunas) e `001` se a pasta não existir; crie-a se faltar.

---

## Passo 3 — Gerar o documento

Nome do arquivo: `{NNN} - {data-de-hoje} - {Título do incidente}.md`

```markdown
---
data: {data-de-hoje}
status: rascunho
resumo: {uma frase: o que quebrou, por quê e o que muda daqui para frente}
severidade: {P1 / P2 / P3}
---

# Post-mortem {NNN} — {Título do incidente}

> **Status:** Rascunho — preencher após análise completa.

---

## Resumo

{1-2 frases descrevendo o incidente, impacto e resolução. Deve ser legível por quem
 não acompanhou o incidente.}

---

## Linha do tempo

| Horário | Evento |
|---|---|
| {HH:MM} | {O que aconteceu} |
| {HH:MM} | {Quando foi detectado e por quem} |
| {HH:MM} | {Quando a investigação começou} |
| {HH:MM} | {Ações tomadas durante a mitigação} |
| {HH:MM} | {Quando foi resolvido} |

---

## Impacto

- **Duração:** {tempo entre início e resolução}
- **Usuários afetados:** {estimativa ou "desconhecido"}
- **Funcionalidades afetadas:** {lista}
- **Dados afetados:** {sim/não — detalhar se sim}

---

## Causa raiz

{Explicação técnica de por que o incidente aconteceu. Seja específico.
 "Erro humano" não é causa raiz — é sintoma. Vá fundo: por que foi possível
 esse erro humano acontecer?}

### Causas contribuintes

{Outros fatores que tornaram o incidente mais grave ou mais difícil de detectar.}

---

## O que foi bem

{O que funcionou durante a resposta ao incidente — monitoramento que alertou a tempo,
 rollback rápido, comunicação eficiente. Honesto, não forçado.}

---

## O que pode melhorar

{O que tornou o incidente mais longo ou mais grave do que precisava ser.}

---

## Plano de ação

| Ação | Responsável | Prazo | Status |
|---|---|---|---|
| {Ação preventiva específica} | {pessoa ou time} | {data} | 🔲 Pendente |
| {Ação de detecção — alertas, logs} | {pessoa ou time} | {data} | 🔲 Pendente |
| {Ação de processo} | {pessoa ou time} | {data} | 🔲 Pendente |

---

## Lições aprendidas

{O que este incidente ensinou sobre o sistema, o processo ou a equipe.
 Escrever em positivo: "aprendemos que X" não "erramos em Y".}
```

---

## Regras

- **Sem culpados.** Post-mortem é análise de sistema, não julgamento de pessoas.
- **Causa raiz real.** "Esqueci de testar" → "não havia cobertura de teste para esse caso" → "nosso processo de review não inclui X".
- **Plano de ação com dono e prazo.** Ação sem responsável não é ação. Depois de salvar, cada ação vira um cartão do quadro (Passo 5).
- **Use o idioma do projeto** conforme `feedback_language.md`.

---

## Passo 4 — Confirmar e salvar

Mostre o documento gerado.
Aguarde aprovação do usuário — post-mortems devem ser revisados antes de salvar. Depois de gravar, confira a nota com `"${SB:-$HOME/.local/share/cemv/bin}/cemv" check --nota "<arquivo>"` e corrija os `ERRO` (número repetido, data inválida, possível segredo).

```
✓ Post-mortem salvo: {vault}/{postmortems}/{NNN} - {data} - {Título}.md
```

---

## Passo 5 — Ações viram cartões

O plano de ação só sai do papel se alguém o enxerga. Com o post-mortem salvo e aprovado, e se o projeto usa o quadro, crie **um cartão por ação**, ligado à nota e com dono e prazo (o que a tabela diz; sem prazo, pergunte):

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" board add <projeto> "{ação}" --coluna a-fazer --prioridade P1 --etiqueta postmortem-{NNN} --origem "[[{postmortems}/{NNN} - {data} - {Título}]]" --prazo {AAAA-MM-DD} --responsavel "{dono}"
```

Cada comando imprime o `id` do cartão. Mostre ao usuário a lista (`board show --project <projeto>`) e peça o ok antes de gravar mais de três de uma vez. A tabela do post-mortem continua sendo o registro; o cartão é o que lembra.

