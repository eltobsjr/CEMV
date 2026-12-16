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

Este projeto é o **CEMV** (antes SecondBrain; desde a 0.10 o plugin se chama `cemv` e os comandos `/cemv-*`, com aliases `/secondbrain-*` até a 1.0; o vault de cada projeto continua `{Projeto}SecondBrain/`): um conjunto de 20 skills com o ciclo Contexto, Especificação, Memória e Verificação. As skills ficam em `skills/` e são ativadas com `/nome-da-skill`. A lista completa está no `README.md`.

- **C — Contexto:** `/cemv-setup`, `/cemv-context`, `/cemv-resume`, `/cemv-standup`, `/cemv-analyze`, `/cemv-onboarding`
- **E — Especificação:** `/cemv-feature`, `/cemv-rfc`, `/cemv-decision`, `/cemv-board`, `/cemv-readme`, `/cemv-regras`
- **M — Memória:** `/cemv-devtrack`, `/cemv-learn`, `/cemv-recall`, `/cemv-patterns`, `/cemv-postmortem`, `/cemv-release`, `/cemv-backup`
- **V — Verificação:** `/cemv-audit`, o modo `/cemv-feature verificar` e o comando `cemv spec` (roda só o comando aprovado pelo dono e guarda a prova)

## Trabalhando neste repositório

- **Um binário só, em Rust.** O motor (todos os comandos `cemv ...`) fica em `core/` (crate `cemv-core`, MIT); o app (fork do Opensidian, GPL-3.0-or-later, origem em `app/UPSTREAM.md`) fica em `app/` e usa o motor como biblioteca. As skills e os hooks chamam `"${SB:-$HOME/.local/share/cemv/bin}/cemv"`, instalado por `scripts/install-tools.sh`. Não existe mais motor em Python: ele está na tag git `python-final`.
- Compilar e testar (o `cargo` roda de dentro da pasta): `(cd core && cargo test)`, `(cd app/src-tauri && cargo build --release && cargo test)`. Os modelos do setup ficam em `modelos/` e são embutidos no binário: mudar um exige recompilar.
- Janela nova: `desktop/` (Tauri, JS sem build, sem código do Opensidian). Regra de tela mora em `core/src/tela.rs`; teste com `desktop/dev/demo.sh`, que isola HOME, XDG e banco. Ver `docs/FASE-8.md`.
- Comando novo no motor: módulo próprio em `core/src/`, entrada no `match` de `core/src/cli_main.rs` e linha no texto de uso (`AJUDA`). Telas do app: `app/ui/cemv-*.js` e `app/src-tauri/src/cemvui.rs`; mudanças em arquivo do upstream ficam registradas em `app/UPSTREAM.md`.
- Orçamento de contexto: `cemv orcamento`; o teste `core/tests/orcamento_skills.rs` cobra o teto por skill e o total.
- Antes de propor commit, rode `(cd core && cargo test)`, `(cd app/src-tauri && cargo test)` e `python3 -I -m unittest discover -s tests` (este só confere documentação e backup).
- Detalhes de arquitetura em `docs/ARQUITETURA-MEMORIA-CRUZADA.md`.
- O logo é gerado por `assets/logo/build_logo.py`; não edite os SVGs à mão.
- **Este repositório é público e só tem a ferramenta.** Nada dos projetos do dono pode entrar nele: nome de projeto, de pessoa ou de empresa, caso de teste real, número de uso, caminho da pasta pessoal. Use exemplos fictícios (`app-loja`, `projeto-exemplo`). O que é pessoal fica só no computador dele (`~/.local/share/cemv/`, os vaults e `SecondBrainSecondBrain/`). A guarda (`cemv guard`, hooks instalados com `cemv guard --instalar-hook`) barra commit e push; se ela reclamar, troque o texto por um exemplo fictício em vez de contorná-la.

## Commits

Não adicione `Co-Authored-By: Claude` nas mensagens de commit.
