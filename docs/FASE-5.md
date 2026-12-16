# Fase 5 — SDD, TDD e prevenção

## Inventário antes da implementação

Caminhos relativos a core/src. A coluna de cobertura indica testes existentes em core/tests ou lacunas a fechar.

| Item | Estado inicial | Motor | Cobertura inicial |
|---|---|---|---|
| 1. Risco | Parcial | checagem.rs, obsoletos.rs | obsoletos.rs, sem plano |
| 2. Padrões e exceções | Parcial | solucoes.rs | solucoes.rs, sem exceção |
| 3. Precedentes | Parcial | contexto.rs, solucoes.rs | contexto.rs, sem fluxo de feature |
| 4. Tamanho | Existe | perfil.rs | perfis.rs |
| 5. Requisito, critério e teste | Parcial | specs.rs | specs_ui.rs, falta invalidar mudança de texto |
| 6. Falha inicial | Parcial | specs.rs | falta comprovar sequência |
| 7. Aprovação | Existe | specs.rs | specs_ui.rs |
| 8. Prova | Parcial | specs.rs | falta sanitização |
| 9. Commit da prova | Existe | specs.rs | falta conferir vínculo |
| 10. Quadro | Parcial | quadro.rs | quadro_ui.rs, falta rever sem prova |
| 11. Aprendizado | Falta vínculo verificável | specs.rs | sem teste |
| 12. Reutilização | Existe | solucoes.rs | solucoes.rs |

## Fluxo na raiz de um projeto com manifesto

1. Recuperar contexto autorizado com `cemv contexto "pedidos repetidos"`. Consultar `cemv prevenir "pedidos repetidos" --risco medio --tarefa feature --stack SQLite --versao 3.45 --condicao id-estavel`. O segundo comando usa a biblioteca de soluções, os sinais de revisão do vault e o diário privado. Ambos os novos comandos retornam JSON.
2. Comparar os padrões encontrados com os valores declarados. Ausência de dados deixa a compatibilidade pendente. Para documentar uma exceção, repetir a consulta com `--padrao ID --excecao "contrato legado"`. Conferir a prévia antes de acrescentar `--sim`. O registro contém ID, revisão, tema, compatibilidade, justificativa e data. Uma exceção não libera execução nem autoriza aplicação incompatível.
3. Usar o tamanho sugerido por risco e tarefa. Ajuste simples admite mini, feature ou risco médio pedem padrão, arquitetura ou risco alto exigem grande. Seguir [TDD proporcional](../references/tdd-proporcional.md). Cada requisito da spec liga um CA ao comportamento esperado, comando e arquivos em “Arquivos por critério”.
4. Conferir o comando exato com `cemv spec aprovar --spec 001`. Apenas o dono pode autorizar. Executar `cemv spec verificar --spec 001 --ca CA01` antes de corrigir e repetir após a mudança. Verificar a causa da falha. Comando reconhecido como mutável ou vault versionado exige confirmação a cada execução. O classificador é heurístico e não inspeciona efeitos internos de scripts.
5. Consultar `cemv spec status --spec 001 --json`. A prova inclui data, comando, resultado, revisão do critério, hashes dos arquivos e commit corrente quando disponível. Uma árvore suja aparece como tal. O commit identifica a base da verificação e não comprova que as mudanças já estejam nele. O indicador tdd exige passe vigente e falha anterior na sequência da mesma revisão no histórico disponível. Não prova intenção nem identifica por que o teste falhou.
6. Mudanças de critério, comando ou arquivos ligados pedem nova conferência. No quadro derivado, um CA automatizado marcado como concluído sem prova fica em revisão. Passos manuais continuam dependendo do operador.
7. Registrar `cemv aprendizado 001 CA01 "Reutilizar a chave em reenvios"` após prova vigente. Conferir e repetir com `--sim`. O diário JSON por vault fica na pasta privada de dados do motor, em `prevencao/`, separado dos documentos compartilháveis. O histórico recuperado por termos é informativo. Incluir o diretório no backup caso seja necessária portabilidade dos registros.
8. Para realimentar a biblioteca, registrar sucesso ou falha com `cemv solucao aplicar`, seguindo [o protocolo de reutilização](../references/solucoes.md). O operador declara a evidência e decide se autoriza o compartilhamento.

## Revisão e validação

Na revisão das fases 3 e 4, a recuperação lexical filtra corpos restritos, o contexto limita ligações às duas pontas permitidas e o índice sincroniza políticas e exclusões. Os testes cobrem decisões substituídas, propostas, componentes e obsolescência por evidência. Não foi feita uma medição de falsos positivos em dados reais. A restauração de uma consolidação aceitava uma cópia adulterada. Agora valida o identificador, a integridade da cópia e rejeita links simbólicos no histórico.

O filtro de dados sensíveis cobre padrões conhecidos por linha antes do log, trecho e saída ao vivo. Ele não garante detecção de formatos desconhecidos ou fragmentados. Nunca inserir segredos em comandos ou documentos.

- `core/tests/ciclo.rs` cobre itens 4 a 11, incluindo falha real, correção, commit Git sintético, log filtrado, invalidação e quadro.
- `core/tests/solucoes.rs` cobre itens 1 a 3 e 12, incluindo promoção, incompatibilidade, justificativa, histórico e falhas.
- `core/tests/versoes.rs` cobre cópia adulterada. `specs_ui.rs` cobre aprovação exata. `privacidade_cli.rs` cobre revogação e isolamento.
- Execução local com dados descartáveis e sem modelo opcional. Motor 59 testes, aplicativo 1077, Python 43. Referência lexical 76/100 e isolamento 15/15. A reordenação da fase 4 segue pendente.
