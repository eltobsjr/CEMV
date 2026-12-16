# Auditoria das skills e dos adaptadores após a fase 8

**Prioridade para a fase 9** — validar a distribuição dos dois clientes com a mesma versão do motor, conferir o escopo do backup e testar uma sessão real em cada cliente com dados fictícios. A paridade da CLI foi verificada localmente. Ainda falta verificar descoberta, carregamento e execução pelo modelo em cada produto.

## Cobertura das fases 1 a 7

Todas as 19 skills remetem ao perfil e à resolução do vault (fase 1). Os fluxos compartilhados de solução (2) estão em `references/solucoes.md`. Auditoria e absorção cobrem governança (3). A recuperação (4) fica no motor e funciona sem modelo. Prevenção e provas (5) entram sobretudo pela feature. A linha do tempo e os formatos comuns (6) estão disponíveis pela CLI, com uso parcial nos roteiros. A fase 7 testa contratos, limites de tamanho e isolamento. Não é necessário executar todas as fases em cada skill.

A tabela separa o que o roteiro orienta hoje do teste de aceitação recomendado. Os nomes omitem o prefixo `cemv-`.

| Skill | Fluxo revisado | Verificação para a distribuição |
|---|---|---|
| setup | Detectar, selecionar perfil e modelos | Simular projeto mínimo e completo sem migrar legado |
| onboarding | Mapear dependências e variáveis pelo nome | Confirmar que valores e arquivos apontados por links ficam fora |
| analyze | Análise e mapa opcional do projeto | Em leitura, entregar só a resposta e conferir ausência de escrita |
| context | Painel do projeto e memória disponível | Comparar com contexto citado e omissões quando faltar evidência |
| resume | Painel, estado, quadro e fontes de verdade | Retomar sem memória do Claude e consultar linha histórica em divergências |
| recall | Busca reformulada e soluções compatíveis | Restringir títulos e impedir que caminho ausente seja reconstruído |
| learn | Absorção, memória opcional ou vault e soluções | Repetir fato curto sem duplicar e sem criar memória de outro cliente |
| patterns | Inicialização global, índice e padrões | Testar escopo autorizado antes de consolidar ou padronizar |
| postmortem | Incidente, ações, quadro e solução | Manter hipótese separada de causa validada e exigir prova para compartilhar |
| decision | Precedentes, absorção e conflitos | Conferir substituições com linha do tempo e preservar justificativa |
| feature | Spec, prevenção, TDD proporcional e soluções | Exercitar falha, correção e invalidação de prova após mudança |
| rfc | Proposta e numeração documental | Ligar proposta aceita à decisão e aos critérios verificáveis |
| devtrack | Encerramento, estado e índices | Confirmar que o fluxo local não solicita reindexação global |
| board | Quadro e fontes de verdade | Conferir que item pendente não aparece como verificado |
| standup | Painel e quadro | Distinguir bloqueios atuais de fatos antigos, inclusive sem módulo de estado |
| release | Síntese da entrega | Comparar escopo com Git e provas antes de sugerir publicação |
| audit | Checagem, duplicatas, reconciliação e indicadores | Revisar candidatos sem consolidar automaticamente ou ampliar escopo |
| backup | Script de cópia e restauração | Testar exclusões de memória e recuperação das provas em ambiente descartável |
| readme | Documentação pública por perfil | Revisar exemplos, links privados e informações locais antes de publicar |

## Achados e correções

1. **Distribuição.** Na máquina de teste, os links das 19 skills e dos 19 aliases do Codex apontavam para o cache 0.10.2 do plugin do Claude. A ajuda do binário instalado não anunciava `assistente`, `contexto`, `prevenir`, `solucao` ou `perfil`. A referência compartilhada agora orienta resolver o caminho real e verificar capacidades. Na fase 9, comparar o destino dos links e a ajuda da CLI após atualizar em ambiente descartável. O cache e a instalação existentes foram preservados.
2. **Backup.** Em `scripts/backup.sh`, a função `sources` percorre as memórias do Claude separadamente. O filtro de vault `backup: false` não se estende a essas pastas. A skill alerta para interromper a cópia se o escopo for incompatível e deixa de escolher um script arbitrário no cache. O script continua inalterado. Antes de distribuir, definir a política de exclusão para memórias e testar restauração dos dados externos ao vault, inclusive provas e aprovações.
3. **Portabilidade.** Analyze deixou de prometer leitura automática. Learn passou a tratar memória do cliente como opcional e carrega o modelo em referência separada. No Codex, conferir que um aprendizado autorizado permanece disponível pelo vault ao reiniciar o cliente.
4. **Escopo.** Recall descreve vetores opcionais e limita o uso de resultados restritos. Onboarding extrai nomes de variáveis. Devtrack separa a atualização global e deixa de ocultar erros. Essas alterações são instruções. O comportamento do agente precisa ser conferido em sessões reais.

## Evidência reproduzível

Na raiz do repositório, com dependências em cache, execute em ambiente de teste

```bash
(cd core && cargo test --offline --locked && cargo build --release --offline --locked --bin cemv)
CEMV_TEST_BIN="$PWD/core/target/release/cemv" python3 -I -m unittest discover -s tests
```

- `tests/test_fase0.py` cobre catálogo, aliases e nomes de comandos. `tests/test_auditoria_skills.py` acrescenta referências relativas no plugin e por links simulados, formatos padrão e explícitos, acesso completo, títulos e revogação no mesmo banco, além de opções rejeitadas.
- `core/tests/contexto.rs` e `core/tests/versoes.rs` cobrem citações, insuficiência e consultas históricas. `core/tests/orcamento_skills.rs` protege o orçamento de contexto.
- Para uma consulta fictícia, comparar `cemv assistente codex contexto "cupom" --json` com o mesmo comando usando `claude` e `neutro`. Repetir com `--markdown`. Por padrão Codex e neutro retornam JSON e Claude retorna Markdown. Testar em HOME descartável, pois consultas podem atualizar o índice.
