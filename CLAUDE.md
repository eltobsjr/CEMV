# CLAUDE.md — CEMV

## Contexto do projeto

Se existir um arquivo `PROJECT_CONTEXT.md` na raiz deste projeto, leia-o **imediatamente e completamente** antes de qualquer outra ação ou resposta.

Esse arquivo contém o mapa de contexto gerado pela skill `/cemv-analyze` — stack, arquitetura, convenções, estado atual e prioridades. Ele existe para que você opere com autonomia sem precisar re-explorar o projeto do zero a cada sessão.

```bash
cat PROJECT_CONTEXT.md 2>/dev/null
```

Se o arquivo não existir, o usuário ainda não rodou `/cemv-analyze`. Nesse caso, você pode sugerir:
> "Não encontrei um `PROJECT_CONTEXT.md`. Quer que eu rode `/cemv-analyze` para mapear o projeto e criar esse contexto?"

## Começar

Se existir `SecondBrainSecondBrain/` (vault pessoal do plugin, fora do git), leia o `ESTADO.md` dele antes de trabalhar; o devtrack e as decisões (`decisions/001` a `016`) explicam o porquê das escolhas.

## Idioma

Responda sempre em **português (Brasil)**, exceto para termos técnicos sem tradução natural (ex: `useState`, `middleware`, `endpoint`).

## Skills disponíveis

Este projeto é o **CEMV** (antes SecondBrain; desde a 0.10 o plugin se chama `cemv` e os comandos `/cemv-*`, com aliases `/secondbrain-*` até a 1.0; o vault de cada projeto continua `{Projeto}SecondBrain/`): um conjunto de 19 skills com o ciclo Contexto, Especificação, Memória e Verificação. As skills ficam em `skills/` e são ativadas com `/nome-da-skill`. A lista completa está no `README.md`.

- **C — Contexto:** `/cemv-setup`, `/cemv-context`, `/cemv-resume`, `/cemv-standup`, `/cemv-analyze`, `/cemv-onboarding`
- **E — Especificação:** `/cemv-feature`, `/cemv-rfc`, `/cemv-decision`, `/cemv-board`, `/cemv-readme`
- **M — Memória:** `/cemv-devtrack`, `/cemv-learn`, `/cemv-recall`, `/cemv-patterns`, `/cemv-postmortem`, `/cemv-release`, `/cemv-backup`
- **V — Verificação:** `/cemv-audit`, o modo `/cemv-feature verificar` e o motor `xmem.py spec` (roda só o comando aprovado pelo dono e guarda a prova)

## Trabalhando neste repositório

- As ferramentas ficam em `scripts/` (motor `xmem.py`, que encaixa `board.py`, `specs.py`, `painel.py`, `automacao.py` e `reconcile.py`; instalador `install-tools.sh`), os modelos do setup em `modelos/` e a interface em `gui/`.
- Orçamento de contexto: `python3 -I scripts/orcamento.py`; o teste cobra teto por skill. Comando novo no motor vai num módulo com `add_parser(sp)`, não no `xmem.py`.
- Antes de propor commit, rode `python3 -I -m unittest discover -s tests`.
- Detalhes de arquitetura em `docs/ARQUITETURA-MEMORIA-CRUZADA.md`.
- O logo é gerado por `assets/logo/build_logo.py`; não edite os SVGs à mão.
- **Este repositório é público e só tem a ferramenta.** Nada dos projetos do dono pode entrar nele: nome de projeto, de pessoa ou de empresa, caso de teste real, número de uso, caminho da pasta pessoal. Use exemplos fictícios (`app-loja`, `projeto-exemplo`). O que é pessoal fica só no computador dele (`~/.local/share/cemv/`, os vaults e `SecondBrainSecondBrain/`). A guarda `scripts/guard_publico.py` barra commit e push; se ela reclamar, troque o texto por um exemplo fictício em vez de contorná-la.

## Commits

Não adicione `Co-Authored-By: Claude` nas mensagens de commit.
