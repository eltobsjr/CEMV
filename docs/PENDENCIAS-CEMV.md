# Pendências e pontos a confirmar da evolução CEMV

Registro do que ficou para o dono decidir ou conferir. Cada item diz de onde veio. Nada aqui foi alterado por conta própria quando dependia de decisão.

## Decisões do dono

1. **`name` do plugin.** Ficou `secondbrain`. Mudar para `cemv` quebraria a instalação existente (`/plugin install secondbrain@secondbrain`, o marketplace, os comandos `/secondbrain-*` e as skills que os testes leem). Caminho sugerido, se o dono quiser: publicar um marketplace novo `cemv` com o mesmo código e manter o `secondbrain` por algumas versões, com aviso no hook; ou só manter o nome técnico e usar CEMV no que é visível (o que foi feito).
2. **Conferir se o nome CEMV já é usado por outro projeto ou marca** antes de divulgar. Não pesquisei (pedido explícito para não publicar o nome) e não divulguei em lugar nenhum fora deste repositório local.
3. **Rodar os evals pagos** (`claude plugin eval . --tag free --runs 1 --no-publish` e os novos `resume-dispara`, `recall-dispara`, `board-dispara`) para medir o efeito das descrições curtas no disparo das skills.
4. **Testar numa sessão nova do Claude Code:** o hook de início (linhas novas), o `tdd-hook` (com `tdd-hook: true` num vault de teste) e o `/feature verificar` pedindo o sim antes de aprovar.
5. **Abrir a interface** e conferir as páginas Início e Specs (desenho, teclado, contraste, diálogo de aprovação, saída ao vivo). O Início virou a tela de abertura; se preferir que continue sendo Notas, é uma linha (`set_visible_child_name`).
6. **Push, tag e instalação** ficaram para o dono (a branch `cemv` só tem commits locais).

## Incoerências achadas na revisão do código (Fase 0)

1. **Link para documento que saiu do repositório.** O README apontava `docs/REVISAO-CLAUDE-MD.md`, que foi para o vault pessoal na limpeza do repositório público. *Corrigido* (o link saiu do README).
2. **Pastas `sp/` e `externo/` vazias na raiz.** Só diretórios vazios, nunca versionados, com a forma `<x>/secondbrain-backup/<host>/current`. A causa provável é uma versão antiga do backup ou do teste dele que partiu em palavras um caminho com espaço (o teste usa um HD chamado `HD externo`). *Removidas*; a suíte atual não as recria (conferido rodando a suíte depois).
3. **`ESTADO.md` do vault do plugin** dizia 21 skills e 164 testes. *Corrigido* (19 skills, 240 testes na linha de base).
4. **`CLAUDE.md` do repositório** citava as decisões até a 013; existem até a 016. *Corrigido*.
5. **`xmem.hybrid` calcula `norm` duas vezes** (linhas seguidas, mesmo valor). Inofensivo; não mexi para não tocar no ranking sem medir.
6. **`xmem.cmd_search`**: `kinds = None` seguido de `if recall: kinds = None` (código morto). Inofensivo.
7. *Corrigido na Fase 4.* **O hook de início sugeria `python3 -I scripts/xmem.py recall`**, caminho que só existe dentro deste repositório. Num projeto do usuário o certo é o caminho instalado (`~/.local/share/secondbrain/bin/xmem.py`). A ser corrigido na Fase 4, quando o hook ganha orçamento fixo.
8. **`plugin.json` e `marketplace.json` em inglês**, enquanto a política do projeto é português primeiro. Fica para a Fase 9 (renomeio do visível); não é bug.
9. **`assets/logo/concepts/`** está fora do git de propósito (é do dono, segundo o ESTADO do plugin). Para o `git status` ficar limpo sem versioná-lo, entrou em `.git/info/exclude` (local, não versionado).
10. **`xmem.py global-init`** grava no índice do vault global o caminho `scripts/xmem.py`, que só existe no repositório do plugin. Mesmo caso do item 7 (corrigido no hook na Fase 4); não mexi no texto do vault global para não mudar arquivo que o dono já tem.
11. **Leitores de manifesto deixam arquivo aberto** (`xmem.manifest_scalars`, `_vault.read_manifest` usam `open().read()` sem `with`): só aviso `ResourceWarning` nos testes, inofensivo. Não mexi.
12. **Dividir `gui/secondbrain_gui.py`** (~1.700 linhas): adiado de propósito na Fase 7. Candidatos: o HTML do grafo para `graph_page.py` e os tratadores do quadro para `board_page.py`. Fazer quando houver como abrir a janela e conferir.
13. **Interface nova não conferida em janela real** (Specs, Início, diálogo de aprovação): desenho, teclado, contraste e saída ao vivo.
