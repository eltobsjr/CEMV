# Porte do CEMV para Rust: o que foi feito e o que ficou

Situação em 2026-12-09, branch `rust` (com push em `origin/rust`). A `main` não mudou por este trabalho. **O porte está concluído:** o motor Python, a interface GTK e os testes Python do motor foram removidos; o último estado com eles está na tag git `python-final` (`git checkout python-final` para ver ou recuperar).

## Decisões
- Um monólito em Rust, no mesmo repositório: motor em `core/` (MIT), app em `app/` (fork do Opensidian, GPL-3.0-or-later; origem em `app/UPSTREAM.md`).
- Um binário só, chamado `cemv`: sem argumentos abre o app; com um comando, roda o comando sem janela. As skills e os hooks chamam `"${SB:-$HOME/.local/share/cemv/bin}/cemv"`.
- Remoção do Python por decisão do dono (2026-12-09): sem pasta `legacy/`, só o histórico git. Foi avisado antes que isso deixava o motor com poucos testes, porque a verificação dele era a comparação com o Python.
- Texto de projeto restrito só sai na pasta dele (ou com `--sem-politica`).

## Feito
- Motor: todos os comandos do Python como `cemv <comando>` (índice, busca, quadro, specs, painel, conciliação, hooks, check, digest, insights, setup, guarda, orçamento, mapa). O binário só de comandos é `core/` (`cargo build --release`); o app compila o mesmo motor (`app/src-tauri`).
- App (`app/ui/cemv*.js`, uma aba por arquivo; backend em `core/src/*_ui.rs` e `app/src-tauri/src/cemvui.rs`): Início, Quadro completo, Specs (aprovar o comando exato e verificar com saída ao vivo), Insights, Notas e o botão do grafo entre projetos. Os filtros do grafo (tipo, projeto, entre projetos) usam tags que o mapa grava (`tipo-*`, `projeto-*`, `entre-projetos`).
- Binário e nome do app: `cemv` (`[[bin]]`, `productName`, `APP_NAME`). O pacote continua `opensidian`; o identificador `dev.koto.opensidian` e `~/.opensidian.json` ficam como no upstream.
- Instalação: `scripts/install-tools.sh` instala só o binário (com `backup.sh`, `install-backup.sh`, ícones e atalho do app) e **move** o motor em Python que encontrar para `~/.local/share/cemv/backups/python-<data>/`. Feito no computador do dono em 2026-12-09, com backup antes em `~/.local/share/cemv/backups/python-final-20261209/`.
- Hooks do plugin e do git: chamam o binário instalado (ou o compilado no repositório). A guarda de publicação é `cemv guard`.
- Documentação atualizada: README, CLAUDE.md, CHANGELOG, `docs/ARQUITETURA-MEMORIA-CRUZADA.md`, exemplos, referências e `app/UPSTREAM.md`.
- Testes: `core/tests/` (comandos principais, quadro, specs, mapa, privacidade, orçamento das skills) e os do app (upstream mais os do CEMV); `tests/` (Python, só biblioteca padrão) confere documentação e backup; CI em `.github/workflows/tests.yml`.
- Como testar a interface sem o app: uma página com `window.__TAURI__.core.invoke` falso, servida por um servidor estático, alimentada por `cargo run --example dump_quadro_ui <home> <projeto>` (JSON real do motor sobre um vault fictício).

## O que ficou por fazer
1. **Conferência das telas pelo dono** (Início, Quadro, Specs, Insights, Notas, grafo): só foram verificadas num navegador com dados reais do motor, não no app compilado. Limitação conhecida: "Abrir nota" abre o vault do projeto em outra janela, sem ir direto à nota.
2. **Cobertura de testes do motor:** 19 testes (`core/tests/`). Ampliar (busca por tipo de caso, índice incremental, conciliação com git, hooks) continua sendo o maior risco do porte.
3. **`cemv eval`** foi portado sem o `--auto` e sem a linha de base do antigo `eval_xmem.py` (tag `python-final`).
4. **Capturas de tela:** as novas (`assets/screenshots/app-*.png`) são do JSON real do motor numa página de teste, não do app compilado; as antigas (GTK) seguem na pasta, fora do README.
5. Quem instala o plugin passa a precisar do Rust para compilar o binário: não há binário publicado nem CI de release do `cemv` (o `.github/` e o `packaging/` de `app/` são do upstream e não se aplicam).
6. Identificador do app e arquivos de configuração ainda são os do upstream (`dev.koto.opensidian`, `~/.opensidian.json`); trocar exige migração.

## Armadilhas já encontradas
- **Atalho do GNOME em cache.** Trocar o `Exec` do `.desktop` não basta: o shell pode seguir com o antigo até a sessão reiniciar. O sintoma é o clique no ícone não abrir nada; o `journalctl --user` mostra o comando velho falhando. Contorno usado em 2026-12-09: redirecionador temporário em `~/.local/share/cemv/bin/gui/cemv_gui.py` (apagar depois de reiniciar a sessão).
- **`--help` e opção desconhecida:** o leitor de argumentos ignora opção desconhecida; `--help` é tratado à parte em `core/src/cli_main.rs`, mas `guard` recebe os argumentos crus.
- **Testes do app:** uma falha de compilação aparece como saída vazia se o `grep` filtrar só `test result`; confira o `error[` também.
- **Seletor de vaults:** o app guarda os recentes em `~/.opensidian.json` (chave `list`); o limite era 8 e agora é 40 (`cfgstore::RECENT_MAX`).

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
(cd app/src-tauri && cargo build --release && cargo test)   # gera o binário `cemv` (app + comandos)
python3 -I -m unittest discover -s tests                     # documentação e backup
bash scripts/install-tools.sh                                 # instala em ~/.local/share/cemv/bin
```

Para testar o app sem tocar nos dados reais, abra-o com um `HOME` temporário e um vault fictício. O `.gitignore` do upstream ignora `*.png`: arquivo novo ou alterado desse tipo precisa de `git add -f`. Atenção: o leitor de argumentos do motor ignora opção desconhecida (`cemv guard --instalar-hook --help` instala o hook).
