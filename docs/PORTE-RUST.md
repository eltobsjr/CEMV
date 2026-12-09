# Porte do CEMV para Rust: continuidade

Situação em 2026-12-09, branch `rust` (com push em `origin/rust`). A `main` não mudou por este trabalho.

## Decisões
- Um monólito em Rust, no mesmo repositório: motor em `core/` (MIT), app em `app/` (fork do Opensidian, GPL-3.0-or-later; origem em `app/UPSTREAM.md`).
- O app novo precisa ter **todas** as funções da interface antiga (`gui/`), otimizadas. `gui/` e o Python só saem depois de o dono conferir a paridade.
- Troca no computador do dono e remoção do Python: só com autorização, mostrando antes o que muda e fazendo backup.
- Texto de projeto restrito só sai na pasta dele (ou com `--sem-politica`).

## Feito
- Motor: praticamente todos os comandos do Python como `cemv <comando>` (índice, busca, quadro, specs, painel, conciliação, hooks, check, digest, insights, setup, guarda, orçamento). `cemv` sem argumentos lista tudo.
- App (`app/ui/cemv*.js`, uma aba por arquivo; backend em `core/src/*_ui.rs` e `app/src-tauri/src/cemvui.rs`): Início, **Quadro completo** (calendário, agenda, kanban, lista, projetos; mover, planejar, prazo, criar, descartar em lote, arrastar), **Specs** (aprovar o comando exato e verificar com saída ao vivo), Insights, Notas (busca em todos os projetos e leitura) e o botão do grafo entre projetos. Os filtros do grafo (tipo, projeto, entre projetos) usam tags que o mapa grava (`tipo-*`, `projeto-*`, `entre-projetos`); órfãs e vizinhança são do próprio grafo do app.
- **Um binário só:** `opensidian cemv <comando>` (ou o executável chamado `cemv`) roda o motor sem abrir janela (`cemv_core::cli_main`). Hooks e `session-close` usam o prefixo certo.
- **Lançador `scripts/cemv`** (instalado em `~/.local/share/cemv/bin/cemv`): usa `cemv-bin` se instalado, senão o Python; mesma saída nos dois. Skills, referências, hooks e instalador chamam só ele. O `install-tools.sh` instala o binário se achar (`CEMV_BIN`, o app em `app/src-tauri/target/release` ou `core/target/release/cemv`; `CEMV_BIN=` vazio desliga).
- Guarda: tolera e-mail e caminho de exemplo só em linha idêntica ao original do upstream.
- Como testar a interface sem o app: uma página com `window.__TAURI__.core.invoke` falso, servida por `python3 -m http.server`, alimentada por `cargo run --example dump_quadro_ui <home> <projeto>` (JSON real do motor sobre um vault fictício).

## Falta, em ordem
1. **Conferência das telas pelo dono** (Início, Quadro, Specs, Insights, Notas, grafo). Limitações conhecidas: "Abrir nota" abre o vault do projeto em outra janela (não vai direto à nota); o app ainda se chama `opensidian` por baixo.
2. README (comandos novos, binário único, app), testes do próprio app, revisão das diferenças de comportamento.
3. Troca no computador do dono (`install-tools.sh` com o binário; atalho aponta para o app) e, depois, remover Python e GTK (`gui/`, `scripts/*.py` que o binário substituiu). Só com autorização, mostrando antes o que muda e com backup.

## Pendências a resolver
- Telas e botão do grafo ainda não conferidos pelo dono.

## Diferenças de propósito em relação ao Python
- Privacidade mais fechada: `--project` e `--project-atual` não liberam conteúdo restrito.
- `spec aprovar` exige `--spec` e `--sim`; `board add` recusa coluna inválida.
- Guarda falha fechada quando o git dá erro; `--instalar-hook` grava hooks que chamam `cemv`.
- Frontmatter lido como YAML 1.2.
- Modelos embutidos no binário (mudar `modelos/` exige recompilar); base e teto do `orcamento` duplicados no Rust.
- Leitor de argumentos mínimo: sem ajuda por comando, opção desconhecida é ignorada.
- O mapa do grafo agora traz tags por nota (tipo, projeto, entre-projetos e, fora de vault sensível, as etiquetas da nota).

## Como compilar e testar
Não há toolchain padrão do rustup: rode o `cargo` de dentro de `core/` ou `app/src-tauri/`.

```sh
(cd core && cargo test)
for t in core/tests/paridade_*.py; do python3 -I "$t" || echo "FALHOU $t"; done
python3 -I -m unittest discover -s tests          # 370 testes
(cd app/src-tauri && cargo build --release)       # binário ainda se chama `opensidian`
```

Para testar o app sem tocar nos dados reais, abra-o com um `HOME` temporário e um vault fictício. O `.gitignore` do upstream ignora `*.png`: arquivo novo ou alterado desse tipo precisa de `git add -f`.
