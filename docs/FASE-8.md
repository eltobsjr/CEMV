# Fase 8 — janela nova do CEMV

A interface vive em `desktop/`: Tauri 2, HTML/CSS/JS sem build e o motor `cemv-core` como biblioteca. Não usa código do Opensidian. O app anterior (`app/`) continua como estava.

## Como abrir sem tocar nos seus dados

```sh
cd desktop
dev/demo.sh dados   # projetos fictícios em desktop/target/demo
dev/demo.sh app     # janela nativa, com HOME, XDG, banco e dados isolados
dev/demo.sh ponte   # a mesma interface em http://127.0.0.1:4178 (só desenvolvimento)
```

Para usar com os seus projetos: `cargo run --release` dentro de `desktop/`. A janela passa a ler e gravar nos vaults reais, como a CLI.

O binário se chama `cemv`: com argumentos é a CLI, sem argumentos abre a janela. Desde a [fase 9](FASE-9.md), o instalador prioriza esta janela quando compilada.

## Desenho

- Grafo das notas como fundo e painéis flutuantes por cima; Início mostra onde você parou.
- Padrão Eltob: Catppuccin Macchiato, tema escuro, cor só para estado, forma do nó para o tipo (losango decisão, quadrado spec, círculo demais).
- Mouse e teclado: `Ctrl K` comandos, `Alt 1`–`9` áreas, `Alt ←` voltar, `Ctrl S` salvar, setas movem cartão, `Esc` fecha.

## Contrato

Um comando Tauri, `api(op, p)`, repassa a `cemv_core::tela::chamar`. As regras ficam no motor:

- o projeto ativo é o leitor; corpo e caminho restritos de outro projeto não saem;
- o índice é atualizado antes de ler, então revogar vale na hora;
- caminhos de nota não saem do vault nem seguem link simbólico;
- salvar exige a revisão que a tela abriu; edição externa vira aviso de conflito;
- comando de spec só roda se o texto confirmado for o atual;
- a tela não escolhe em qual projeto grava.

`CSP` sem `unsafe-inline`; todo texto entra como nó de texto.

## Matriz das telas

| Tela | Operações do motor | Conferido |
|---|---|---|
| Estrutura | `projetos` | navegação, seletor, paleta, atalhos, estados de carga, vazio e erro |
| Início | `inicio`, `grafo`, `prevenir` | retomada, alertas com origem, últimas decisões |
| Buscar | `perguntar`, `fonte` | orçamento, evidência, omissões, revogação |
| Projetos | `projetos`, `perfil`, `politica`, `legados` | prévia antes de gravar |
| Quadro | `quadro`, `quadro_acao` | kanban, agenda, calendário, lista, filtros, teclado, arrastar |
| Specs | `specs`, `spec_rodar`, `aprendizado` | texto exato, cancelar, rodar uma vez, provas |
| Soluções | `solucoes`, `solucao` | registrar, validar, compartilhar, resultado, histórico |
| Notas | `notas`, `nota`, `nota_salvar`, `nota_nova`, `versao` | ligações, backlinks, conflito, texto não salvo |
| Grafo | `grafo` | filtros, outros projetos, restritos, lista por teclado |
| Insights | `insights`, `linha`, `versao` | conflito, substituição, comparação por data |
| Saúde | `saude`, `reindexar`, `versao` | índice, duplicatas, revisão, desfazer |
| Ajustes | `ajustes`, `politica` | privacidade, modelo, assistentes, backup |

## Verificação (16/12/2026)

- Motor 66 testes (4 novos de tela), app anterior 1077, Python 43. Avaliação da busca sem mudança.
- Navegador, pela ponte: 11 telas em 1920×1080, 1366×768 e 900×600, sem rolagem lateral da página; ações de escrita exercitadas sobre dados fictícios.
- Janela nativa (WebKitGTK em Xvfb, ambiente isolado): abertura, dados do motor, atalhos e busca.
- Release: binário de 17 MB; cerca de 200 MB de memória (PSS) somando os processos do WebKit, sem GPU.
- Grafo sintético no Chromium: cerca de 7 ms por quadro com 3000 nós e 15 ms com 6000.

## O que o app anterior faz e esta janela não

- editor com pré-visualização ao vivo, temas, plugins e canvas do Obsidian;
- tema claro e tradução;
- sandbox Landlock, instalador, atalho no menu e atualização;
- anexos, imagens e PDF nas notas;
- agendar ou restaurar backup, e aplicar a migração de vault antigo (a janela só mostra a prévia).

Pendências ao encerrar a fase 8, acompanhadas na [fase 9](FASE-9.md) — leitor de tela, Wayland nativo, escala de texto, instalador e a decisão sobre aposentar o app anterior.
