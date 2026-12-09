# Origem desta pasta

`app/` é uma cópia modificável do Opensidian (https://github.com/jpzk/opensidian),
commit `5f2d5b0a6d29c5527da3665f2d2c89aa3e8f3ca6`, copiado em 2026-12-08.

**Licença desta pasta: GPL-3.0-or-later** (ver `LICENSE` e `THIRD-PARTY.md` aqui dentro).
O restante do repositório continua sob a licença MIT da raiz.

Para trazer atualizações, compare o commit acima com o mais novo do projeto original.
Código do CEMV dentro de `app/` deve ficar em arquivos próprios, para facilitar essa comparação.

## Modificações do CEMV

- 2026-12-08: nome visível (título da janela e da tela inicial) e ícone trocados para os do CEMV (`src-tauri/tauri.conf.json`, `ui/index.html`, `src-tauri/icons/icon.png`, `ui/logo.svg`, títulos em `ui/main.js`).
- 2026-12-08: telas do CEMV: `ui/cemv.js` (moldura) e uma aba por arquivo (`ui/cemv-quadro.js`, `cemv-specs.js`, `cemv-inicio.js`, `cemv-insights.js`, `cemv-notas.js`), `ui/cemv*.css`, `src-tauri/src/cemvui.rs`; dependência `cemv-core` em `Cargo.toml`.
- 2026-12-09: Quadro completo (mover, planejar, prazo, criar, descartar em lote), Specs com aprovar e verificar ao vivo, Insights e Notas. Mudanças em arquivos do upstream: `ui/index.html` (links dos scripts) e `src-tauri/src/main.rs` (registro dos comandos `cemv_*`).
- Guarda de publicação: no `main.rs`, que deixou de ser idêntico ao original, e-mail e caminho de exemplo só passam em linha que existe palavra por palavra no original; linha nova ou alterada é checada por inteiro.
- 2026-12-08: botão "Grafo dos projetos" (gera o mapa, uma cor por projeto, abre em janela nova).
- 2026-12-09: o binário e o nome do app passam a ser `cemv` (`[[bin]]` em `src-tauri/Cargo.toml`, `productName` e `mainBinaryName` em `tauri.conf.json`, `APP_NAME` em `src/appid.rs`). **Não mudaram:** o nome do pacote (`opensidian`), o identificador `dev.koto.opensidian` e os arquivos de configuração (`~/.opensidian.json`), que o upstream usa em testes, migração e empacotamento.
- 2026-12-09: `src-tauri/src/main.rs`: o app aceita comandos do `cemv` (`cemv <comando>` ou `cemv cemv <comando>`) e roda o motor sem abrir janela; a lista de leituras fora do `vaultfs` ganhou `cemvui.rs` (pastas do mapa gerado, que não são vault).
- **CI e empacotamento do upstream** (`.github/`, `packaging/`, `flake.nix` etc.) **não são usados** por este repositório e continuam com o nome antigo (`target/release/opensidian`, `dev.koto.opensidian`): foram mantidos idênticos ao original para facilitar a comparação. Quem for gerar pacotes precisa ajustar esses caminhos.
- 2026-12-09: `src-tauri/src/cfgstore.rs`: `RECENT_MAX` de 8 para 40 (um vault por projeto; o seletor inicial lista todos) e os testes que dependiam do 8 em `cfgstore.rs` e `main.rs`.
