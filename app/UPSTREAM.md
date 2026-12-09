# Origem desta pasta

`app/` é uma cópia modificável do Opensidian (https://github.com/jpzk/opensidian),
commit `5f2d5b0a6d29c5527da3665f2d2c89aa3e8f3ca6`, copiado em 2026-12-08.

**Licença desta pasta: GPL-3.0-or-later** (ver `LICENSE` e `THIRD-PARTY.md` aqui dentro).
O restante do repositório continua sob a licença MIT da raiz.

Para trazer atualizações, compare o commit acima com o mais novo do projeto original.
Código do CEMV dentro de `app/` deve ficar em arquivos próprios, para facilitar essa comparação.

## Modificações do CEMV

- 2026-12-08: nome visível (título da janela e da tela inicial) e ícone trocados para os do CEMV (`src-tauri/tauri.conf.json`, `ui/index.html`, `src-tauri/icons/icon.png`, `ui/logo.svg`, títulos em `ui/main.js`).
- 2026-12-08: telas do CEMV (Início, Quadro e Specs, só leitura): `ui/cemv.js`, `ui/cemv.css`, `src-tauri/src/cemvui.rs`; dependência `cemv-core` em `Cargo.toml`.
- 2026-12-08: botão "Grafo dos projetos" (gera o mapa, uma cor por projeto, abre em janela nova).
