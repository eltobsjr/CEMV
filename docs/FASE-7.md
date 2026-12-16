# Fase 7 — validação e consolidação do motor

Validação local em 16/12/2026, com binário release sem modelo, três projetos fictícios e banco temporário. Não exige a interface aberta.

## Auditoria

O teste novo em `core/tests/privacidade_cli.rs` reproduziu a indexação de uma nota externa através de um link simbólico chamado CLAUDE.md. A coleta passou a ignorar arquivos ligados em notas, memória auxiliar e CLAUDE.md, inclusive links internos. A limpeza também descarta entradas cujo arquivo virou link.

Em resultados de notas de outros projetos com política de títulos, o motor agora entrega uma referência lógica e limpa caminho, corpo, seção, tipo, data e status antes da apresentação. O projeto, título e indicador de restrição permanecem. Não interpretar a referência opaca como caminho ou identificador persistente após reconstrução. A restrição se aplica aos resultados autorizados do motor. O SQLite local contém material privado e deve ficar acessível apenas ao proprietário.

A bateria inclui testes de autorização de comandos, ligações de grafo, exclusão, revogação, histórico, privacidade das soluções e paridade entre adaptadores. Não equivale a auditoria externa ou teste de concorrência hostil.

## Contratos para a interface

| Fluxo | Entrada do motor | Regra para o consumidor |
|---|---|---|
| Projeto | perfil com --json | Mostrar a prévia antes de aplicar uma alteração |
| Contexto e histórico | assistente neutro contexto ou linha | Validar cemv.v1, preservar referências, restrições e indicação de insuficiência |
| Precedentes | recall --json, prevenir | Tratar como dados, respeitar compatibilidade e falhas |
| Soluções | solucao buscar, ver, historico | Usar ID e revisão, nunca ampliar escopo |
| Requisitos | spec status --json, specs_ui | Exibir situação e prova por CA. Reconferir quando mudar a revisão |
| Execução | spec verificar, specs_ui | Confirmar o texto exato pelo fluxo do motor. Nenhum comando recuperado deve ser executado pela apresentação |
| Quadro | board show --json, quadro_ui | Preservar origem e estado derivado, distinguir revisão e conclusão |
| Grafo | graph --json | Usar apenas ligações retornadas para o leitor atual |
| Recuperação | index | Reconstruir derivados das fontes autorizadas. Manter backups independentes das provas, aprovações e diários |

O contrato versionado dos assistentes está na [fase 6](FASE-6.md). Para os demais fluxos, reutilizar os módulos Rust e os campos documentados nas fases anteriores. Não depender de textos de ajuda, caminhos internos, IDs de linhas SQLite ou ordem de chaves JSON. Falha de processo não é resposta vazia. Não ativar opções de desvio de política por padrão.

## Reprodução e medidas

Em Linux com GNU time e Python 3, executar na raiz do repositório.

```sh
(cd core && cargo build --release --locked)
python3 -I evals/escala.py core/target/release/cemv
python3 -I evals/referencia.py core/target/release/cemv
```

Cada carga inclui quatro documentos auxiliares além das notas curtas indicadas. O cenário cria perfis Essencial, Estruturado e Completo, alterna entre compartilhamento completo, títulos e nenhum, e executa a CLI em processos separados. O tempo inclui inicialização. Cada primeira indexação e reconstrução foi medida uma vez. As outras colunas usam dez rodadas sem mudanças e vinte buscas por identificador por carga.

| Notas | Índice inicial (ms) | CPU inicial (s) | Pico RSS inicial (KiB) | Disco (bytes) | Incremental mediana / p95 (ms) | Busca mediana / p95 (ms) | Reconstrução (ms) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 500 | 47,80 | 0,04 | 13.176 | 1.093.632 | 18,45 / 22,48 | 24,49 / 27,98 | 42,43 |
| 2.000 | 129,46 | 0,12 | 19.492 | 3.809.280 | 24,47 / 29,62 | 35,59 / 45,65 | 141,14 |
| 5.000 | 344,53 | 0,33 | 31.084 | 9.371.648 | 46,47 / 56,96 | 67,10 / 72,72 | 345,32 |

O script afasta o diretório inteiro do banco descartável e recria o índice. Confere integridade SQLite, hashes e caminhos das notas, contagens, links explícitos, tarefas, trechos dos dois clientes e hashes dos arquivos de origem. Na carga maior, recuperou 500 tarefas e 4.997 links explícitos. A medição de reconstrução corresponde ao comando de indexação e exclui as comparações posteriores. O teste cobre perda do índice, não perda dos documentos.

## Regressão

Passaram 62 testes do motor, 1.077 do aplicativo e 43 Python. A avaliação lexical manteve 76/100, com isolamento 15/15. Os testes de integração cobrem comandos das skills, aliases, hooks e orçamento. Não foram iniciadas sessões externas de IA. O desempenho com textos longos, concorrência ou vetores não pode ser inferido destes números. A medição de reordenação da fase 4 permanece aberta.
