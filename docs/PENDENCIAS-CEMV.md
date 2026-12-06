# Pendências e pontos a confirmar da evolução CEMV

Registro do que ficou para o dono decidir ou conferir. Cada item diz de onde veio. Nada aqui foi alterado por conta própria quando dependia de decisão.

## Decisões do dono

(nenhuma por enquanto)

## Incoerências achadas na revisão do código (Fase 0)

1. **Link para documento que saiu do repositório.** O README apontava `docs/REVISAO-CLAUDE-MD.md`, que foi para o vault pessoal na limpeza do repositório público. *Corrigido* (o link saiu do README).
2. **Pastas `sp/` e `externo/` vazias na raiz.** Só diretórios vazios, nunca versionados, com a forma `<x>/secondbrain-backup/<host>/current`. A causa provável é uma versão antiga do backup ou do teste dele que partiu em palavras um caminho com espaço (o teste usa um HD chamado `HD externo`). *Removidas*; a suíte atual não as recria (conferido rodando a suíte depois).
3. **`ESTADO.md` do vault do plugin** dizia 21 skills e 164 testes. *Corrigido* (19 skills, 240 testes na linha de base).
4. **`CLAUDE.md` do repositório** citava as decisões até a 013; existem até a 016. *Corrigido*.
5. **`xmem.hybrid` calcula `norm` duas vezes** (linhas seguidas, mesmo valor). Inofensivo; não mexi para não tocar no ranking sem medir.
6. **`xmem.cmd_search`**: `kinds = None` seguido de `if recall: kinds = None` (código morto). Inofensivo.
7. **O hook de início sugere `python3 -I scripts/xmem.py recall`**, caminho que só existe dentro deste repositório. Num projeto do usuário o certo é o caminho instalado (`~/.local/share/secondbrain/bin/xmem.py`). A ser corrigido na Fase 4, quando o hook ganha orçamento fixo.
8. **`plugin.json` e `marketplace.json` em inglês**, enquanto a política do projeto é português primeiro. Fica para a Fase 9 (renomeio do visível); não é bug.
9. **`assets/logo/concepts/`** está fora do git de propósito (é do dono, segundo o ESTADO do plugin). Para o `git status` ficar limpo sem versioná-lo, entrou em `.git/info/exclude` (local, não versionado).
10. **`xmem.py global-init`** grava no índice do vault global o caminho `scripts/xmem.py`, que só existe no repositório do plugin. Mesmo caso do item 7 (corrigido no hook na Fase 4); não mexi no texto do vault global para não mudar arquivo que o dono já tem.
11. **Leitores de manifesto deixam arquivo aberto** (`xmem.manifest_scalars`, `_vault.read_manifest` usam `open().read()` sem `with`): só aviso `ResourceWarning` nos testes, inofensivo. Não mexi.
12. **Dividir `gui/secondbrain_gui.py`** (~1.700 linhas): adiado de propósito na Fase 7. Candidatos: o HTML do grafo para `graph_page.py` e os tratadores do quadro para `board_page.py`. Fazer quando houver como abrir a janela e conferir.
13. **Interface nova não conferida em janela real** (Specs, Início, diálogo de aprovação): desenho, teclado, contraste e saída ao vivo.
