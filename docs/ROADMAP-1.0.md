# CEMV 1.0 — plano de desenvolvimento

Plano de 15/12/2026. Versões propostas, sem datas fechadas. As caixas representam trabalho a validar, inclusive recursos existentes. Este plano substitui a sequência anterior. A interface atual permanece utilizável. O novo aplicativo é a última entrega funcional, após a estabilização dos contratos Rust, CLI e skills. Depois vêm validação, distribuição e, por último, a adaptação assistida dos vaults existentes.

## Branch de desenvolvimento

Toda a reestruturação, da fase 0 à 1.0, permanece na branch `reestruturacao-cemv-1.0`, criada a partir de `ff490a1`. Manter `main` e `rust` inalteradas até decisão de integração. Registrar os incrementos por fase na mesma branch. O cache local de plugins e o vault pessoal ficam fora do Git.

## Progresso local até a fase 9

83 de 91 tarefas concluídas na branch de reestruturação. Consulte a [fase 0](FASE-0.md), a [fase 1](FASE-1.md), a [fase 2](FASE-2.md), a [fase 3](FASE-3.md) e a [fase 4](FASE-4.md). A instalação global permanece inalterada. A [fase 5](FASE-5.md) foi validada localmente. A [reordenação](REORDENACAO.md) foi medida. Veja a [auditoria das skills e integrações](AUDITORIA-SKILLS.md). A [fase 6](FASE-6.md) foi validada pela CLI. A [fase 7](FASE-7.md) consolidou os contratos e mediu escala e recuperação. A [fase 8](FASE-8.md) entregou a janela nova em `desktop/`. A [fase 9](FASE-9.md) preparou a candidata local. A 1.0.0 foi aprovada e lançada em 16/12/2026. Falta a fase 10, a adaptação dos vaults existentes.

## Persistência e recuperação

- **Fonte durável** — Markdown nos vaults. O manifesto define perfil, caminhos e política. Preservar notas, resumos aprovados e evidências nos backups.
- **Banco escolhido** — SQLite embarcado, acessado pelo Rust com rusqlite. O arquivo padrão é `~/.local/share/cemv/xmem.db`, com substituição por `CEMV_XMEM_DB`. Confirmar em `core/Cargo.toml` e `core/src/indice.rs`. O banco é um índice reconstruível.
- **Hoje** — notes e chunks guardam documentos e seções. chunks_fts, post e idf sustentam a busca lexical. edges, todos e meta apoiam relações, tarefas e controle.
- **Fase 2** — fichas e aplicações ficam em .cemv/solucoes.md em cada vault. A busca monta um índice SQLite em memória com os campos autorizados. Avaliar embeddings e filas de sincronização em fases posteriores.
- **Vetores opcionais** — avaliar sqlite-vec e multilingual-e5-small local via ONNX Runtime na fase 4. Comparar com outros modelos em português e manter a busca lexical disponível. Nenhum servidor vetorial dedicado previsto.
- **Acesso** — filtrar fontes antes da recuperação. Indexar separadamente o resumo autorizado. Se o filtro vetorial não puder garantir isolamento, separar conjuntos ou limitar a busca aos candidatos permitidos. Revogar acesso imediatamente, invalidar derivados e conferir a revisão antes de gravar tarefas pendentes.
- **Fluxo** — consulta autorizada → busca textual e vetorial opcional → fusão RRF → verificação de compatibilidade → contexto limitado → fontes citáveis → teste local → evidência → nova revisão. Conteúdo recuperado é dado. Comandos exigem autorização.

## Avaliação

Referência histórica local de 14 perguntas positivas, com 13 acertos no top 3, 14 no top 5 e MRR 0,871. Repetir antes de comparar. Conjunto alvo de 100 casos com 20 literais, 25 semânticos, 15 precedentes, 15 de atualização, 10 sem resposta e 15 de isolamento. Usar exemplos sintéticos no CI e manter acervos pessoais locais. Qualquer divulgação indevida bloqueia a entrega.

## Responsabilidades das 19 skills

- setup, onboarding e analyze identificam ambiente e perfil.
- recall, context e resume selecionam precedentes, fontes e contexto.
- learn, patterns, postmortem e decision consolidam experiências e decisões.
- feature, rfc e devtrack ligam requisitos, provas e implementação.
- board, standup e release acompanham progresso e entregas.
- audit, backup e readme verificam consistência, recuperação e documentação.

## Sequência de entrega

Cada fase usa critérios testáveis, teste proporcional ao risco, validação e registro de aprendizado. Os mockups são referências de navegação. Não representam implementação concluída.

### Fase 0 · 0.11 — Estabilizar o motor Rust

- [x] Reproduzir a falha do job motor e validar o checkout com histórico completo
- [x] Conferir a compilação do binário Rust e os comandos existentes
- [x] Alinhar as 13 skills instaladas que chamavam xmem.py
- [x] Validar as 19 skills principais e seus aliases
- [x] Testar hooks, instalação e atualização em ambiente isolado
- [x] Restaurar um backup em um vault de teste
- [x] Registrar latência, consumo de recursos e qualidade da busca atual

**Aceite.** Instalação limpa e atualização passam na mesma suíte. Um backup restaurado preserva notas e permissões.

### Fase 1 · 0.12 — Vaults adaptativos

- [x] Essencial para scripts com manifesto e ESTADO.md
- [x] Estruturado para aplicações com decisões, soluções e specs sob demanda
- [x] Completo para serviços com contratos, RFCs, evidências e incidentes
- [x] Sugerir perfil por stack, equipe, integrações e risco
- [x] Permitir escolha manual, promoção e redução sem apagar notas
- [x] Mapear pastas existentes e mostrar prévia antes de migrar
- [x] Adaptar as 19 skills ao manifesto
- [x] Dimensionar a documentação por tarefa e risco

**Aceite.** Aplicar a migração duas vezes sem perda ou duplicação. Uma mudança crítica em projeto pequeno continua exigindo teste proporcional ao risco.

### Fase 2 · 0.13 — Memória coletiva de soluções

- [x] Indexar uma biblioteca de soluções com IDs estáveis
- [x] Registrar sintoma, causa, ambiente, correção, restrições e evidência
- [x] Guardar tentativas descartadas e motivos de falha
- [x] Comparar projetos por stack e sintomas e conferir versões e pré-condições antes de sugerir adaptação
- [x] Buscar precedentes com o motor lexical existente
- [x] Registrar sucesso ou falha em cada reutilização
- [x] Distinguir solução registrada, validada, reutilizada e padronizada
- [x] Exigir revisão para promover um padrão
- [x] Respeitar escopos privado, título e resumo autorizado conforme política da origem

**Aceite.** Uma solução validada em A ajuda B com autorização. A aplicação incompatível é recusada e uma falha anterior aparece como alerta.

### Fase 3 · 0.14 — Governança e qualidade

- [x] Ampliar de 14 para 100 casos de referência
- [x] Encontrar duplicatas
- [x] Sinalizar decisões contraditórias
- [x] Detectar conteúdo obsoleto
- [x] Consolidar por prévia aprovada com originais preservados
- [x] Versionar conhecimento e registrar substituições
- [x] Propagar exclusão e revogação a índices, vetores e caches
- [x] Medir acerto entre os primeiros resultados, MRR, abstenção e latência p95
- [x] Testar isolamento em busca, grafo, citações e sugestões

**Aceite.** Os testes cobrem ausência de resposta, atualização e privacidade. Rejeitar uma consolidação mantém os arquivos intactos.

### Fase 4 · 0.15 — RAG híbrido local

- [x] Avaliar sqlite-vec no mesmo SQLite
- [x] Comparar modelos multilíngues locais em português
- [x] Gerar vetores incrementalmente por hash, modelo e revisão
- [x] Fragmentar por seção e manter contexto autorizado
- [x] Fundir TF-IDF, FTS5 e similaridade vetorial com RRF
- [x] Expandir relações autorizadas do grafo
- [x] Medir o custo e benefício de reordenar resultados
- [x] Priorizar evidência atual na seleção de contexto
- [x] Limitar tokens e explicar omissões
- [x] Citar nota, seção e revisão ou indicar evidência insuficiente
- [x] Preservar busca offline sem modelo

**Aceite.** Comparar os mesmos casos com e sem vetores. Só ativar a opção se melhorar equivalências sem degradar termos exatos, privacidade ou o orçamento de recursos definido na linha de base.

Resultado: 92/100 com vetores contra 76/100 sem. Como o custo passa da linha de base, a opção fica desligada por padrão. Ver [fase 4](FASE-4.md).

### Fase 5 · 0.16 — SDD, TDD e prevenção

- [x] Alertar sobre riscos conhecidos antes da mudança
- [x] Comparar o projeto com padrões aprovados e registrar exceções
- [x] Consultar precedentes antes de criar uma funcionalidade
- [x] Escolher spec mini, padrão ou grande
- [x] Relacionar requisito, critério e teste
- [x] Reproduzir a falha antes de implementar a correção
- [x] Executar somente verificações autorizadas
- [x] Registrar revisão, comando, resultado sanitizado e data
- [x] Vincular commits às specs
- [x] Derivar estado do quadro das evidências
- [x] Registrar aprendizados após validação
- [x] Realimentar a biblioteca com o resultado da reutilização

**Aceite.** Um requisito percorre teste inicialmente falho, correção e evidência. Mudança relevante pede nova verificação. Exceções justificadas ficam rastreáveis.

### Fase 6 · 0.17 — Assistentes e evolução temporal

- [x] Definir contrato Markdown e JSON independente de assistente
- [x] Validar adaptadores para Codex e Claude e documentar extensão para outros agentes
- [x] Reconstruir a linha do tempo de decisões, substituições e provas

**Aceite.** Dois adaptadores recuperam as mesmas referências autorizadas. Uma consulta histórica distingue a decisão antiga da vigente.

### Fase 7 · 0.18 — Validar e consolidar o motor

- [x] Auditar segurança e privacidade dos contratos
- [x] Executar regressão e testes de escala
- [x] Medir memória, CPU, disco e tempo de indexação
- [x] Validar os três perfis com dados fictícios
- [x] Testar compartilhamento, revogação e isolamento entre dois projetos
- [x] Simular perda do índice e restaurar o sistema a partir das fontes

**Aceite.** Todos os fluxos essenciais funcionam por CLI e skills com o app fechado. Documentar contratos estáveis antes de construir a interface.

### Fase 8 · 0.19 — Construir a interface completa

- [x] Integrar barra lateral, seletor de projeto e navegação por teclado
- [x] Início com retomada, grafo e alertas preventivos
- [x] Pergunte à memória com fontes e orçamento
- [x] Projetos com seleção de perfil e prévia de migração
- [x] Quadro com kanban, agenda, calendário e lista
- [x] Specs e testes com aprovação de comandos e evidências
- [x] Biblioteca com soluções, falhas e compatibilidade
- [x] Leitor e editor de notas com relações e backlinks
- [x] Grafo interativo com filtros e relações entre projetos
- [x] Insights com divergências e evolução temporal
- [x] Saúde da memória com índice, métricas e consolidação
- [x] Configurações de privacidade, IA e assistentes

Feito em 16/12/2026 na pasta `desktop/`; limites e medidas no [registro da fase](FASE-8.md).

**Aceite.** Última fase de desenvolvimento. Testar as 11 telas com dados do motor e comparar recursos com o aplicativo atual, incluindo agenda, calendário, lista e filtros.

### Fase 9 · 1.0 — Validar e distribuir

- [x] Validar acessibilidade, responsividade e usabilidade
- [x] Executar regressão integrada e verificar as sete capacidades transversais
- [x] Validar instalador, atualização e reversão
- [x] Verificar binários de distribuição
- [x] Concluir documentação por perfil e notas de versão
- [x] Aprovar e lançar a versão 1.0

**Aceite.** Testar a versão integrada, documentar resultados e liberar somente após aprovação.

### Fase 10 · 1.1 — Adaptar os vaults existentes

Esta etapa começa depois da versão 1.0 construída, validada e distribuída. A migração será gradual, com prévia e aprovação para cada vault.

- [ ] Inventariar vaults, perfis, manifestos, políticas de privacidade e estado dos índices
- [ ] Criar e verificar backup restaurável de cada vault antes da alteração
- [ ] Mostrar prévia individual com arquivos a criar, atualizar, preservar ou mover
- [ ] Migrar primeiro vaults de teste e comparar conteúdo, links, permissões e buscas
- [ ] Adaptar vaults existentes por lotes, com aprovação explícita de cada lote
- [ ] Reconstruir índices e vetores a partir das fontes autorizadas
- [ ] Verificar skills, CLI, interface e memória coletiva em cada vault migrado
- [ ] Registrar resultado e permitir reversão por vault sem afetar os demais

**Aceite.** Cada vault mantém suas notas e políticas, passa nas verificações do perfil e pode ser restaurado ou revertido individualmente. Nenhum vault é migrado sem prévia aprovada.

## Sete capacidades incluídas

- 0.13 — Memória de falhas
- 0.14 — Consolidação assistida
- 0.15 — Contexto inteligente
- 0.16 — Memória preventiva
- 0.16 — Detecção de divergências
- 0.17 — Independência de assistente
- 0.17 — Evolução temporal
