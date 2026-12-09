# Porte do CEMV para Rust: continuidade

Situação em 2026-12-09, branch `rust` (sem push). A `main` não mudou por este trabalho.

## Decisões
- Um monólito em Rust, no mesmo repositório: motor em `core/` (MIT), app em `app/` (fork do Opensidian, GPL-3.0-or-later; origem em `app/UPSTREAM.md`).
- O app novo precisa ter **todas** as funções da interface antiga (`gui/`), otimizadas. `gui/` e o Python só saem depois de o dono conferir a paridade.
- Troca no computador do dono e remoção do Python: só com autorização, mostrando antes o que muda e fazendo backup.
- Texto de projeto restrito só sai na pasta dele (ou com `--sem-politica`).

## Feito
- Motor: praticamente todos os comandos do Python como `cemv <comando>` (índice, busca, quadro, specs, painel, conciliação, hooks, check, digest, insights, setup, guarda, orçamento). `cemv` sem argumentos lista tudo.
- App: nome e ícone, botão **CEMV** com Início, Quadro e Specs só de leitura, botão do grafo entre projetos (`cemv mapa`: só títulos e ligações).
- Correções: cartão escrito só no `quadro.md` de vault restrito vazava o título; a guarda deixava passar linhas adicionadas começando com `++ `.

## Falta, em ordem
1. **Quadro completo no app** (próximo). A página antiga está em `gui/board_page.py` (HTML + JS). Ponte: mensagens `{op: ...}` com `move`, `plan`, `prazo`, `add`, `discard-old`, `open`, `graph`, `project`; quem monta os dados é `board_payload` e quem trata é `_board_msg`, em `gui/cemv_gui.py`. O CSP do app (`script-src 'self'`) proíbe script inline: separar em `.html`, `.js` e `.css` em `app/ui/` e trocar a ponte por comandos Tauri em `app/src-tauri/src/cemvui.rs`.
2. Specs (aprovar e verificar com saída ao vivo), Início visual, Insights, Notas (busca em todos os projetos com leitor) e filtros do grafo (tipo, projeto, tag, só entre projetos, vizinhança, isoladas).
3. Um binário só: o app aceitar os comandos do `cemv`.
4. `hooks/`, skills, instalador e backup passarem a usar o binário.
5. README, testes do próprio app, revisão das diferenças de comportamento.
6. Troca no computador do dono; depois, remover Python e GTK.

## Pendências a resolver
- **Push bloqueado pela guarda** (`--range main..HEAD`): e-mails e caminhos de exemplo em `app/src-tauri/src/main.rs`, linhas originais do upstream (conferido nas apontadas) num arquivo que deixou de ser idêntico. Proposta aguardando o dono: tolerar linhas idênticas às do original, só nessas duas categorias.
- Telas e botão do grafo ainda não conferidos pelo dono.

## Diferenças de propósito em relação ao Python
- Privacidade mais fechada: `--project` e `--project-atual` não liberam conteúdo restrito.
- `spec aprovar` exige `--spec` e `--sim`; `board add` recusa coluna inválida.
- Guarda falha fechada quando o git dá erro; `--instalar-hook` grava hooks que chamam `cemv`.
- Frontmatter lido como YAML 1.2.
- Modelos embutidos no binário (mudar `modelos/` exige recompilar); base e teto do `orcamento` duplicados no Rust.
- Leitor de argumentos mínimo: sem ajuda por comando, opção desconhecida é ignorada.

## Como compilar e testar
Não há toolchain padrão do rustup: rode o `cargo` de dentro de `core/` ou `app/src-tauri/`.

```sh
(cd core && cargo test)
for t in core/tests/paridade_*.py; do python3 -I "$t" || echo "FALHOU $t"; done
python3 -I -m unittest discover -s tests          # 370 testes
(cd app/src-tauri && cargo build --release)       # binário ainda se chama `opensidian`
```

Para testar o app sem tocar nos dados reais, abra-o com um `HOME` temporário e um vault fictício. O `.gitignore` do upstream ignora `*.png`: arquivo novo ou alterado desse tipo precisa de `git add -f`.
