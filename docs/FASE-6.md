# Fase 6 — assistentes e evolução temporal

## Consultas

Use o binário da branch a partir da pasta do projeto. Os adaptadores locais compartilham o contrato `cemv.v1`. Codex e o cliente neutro recebem JSON por padrão. Claude recebe Markdown. Escolha `--json` ou `--markdown` para trocar a apresentação.

```sh
cemv assistente codex contexto "cupom de desconto" --orcamento 900
cemv assistente claude contexto "cupom de desconto" --orcamento 900
cemv assistente neutro linha "001 - Pagamento" --em 2026-01-31
cemv assistente claude linha "001 - Pagamento"
cemv assistente codex linha "features/003 - Carrinho.md"
```

O primeiro par deve citar as mesmas fontes para a mesma pasta, configuração e revisão do índice. A terceira consulta reconstrói o último estado registrado até o final de janeiro em UTC. A quarta lê as notas atuais. A última inclui resultados de verificação da própria spec, quando disponíveis.

## Contrato de integração

Passe os argumentos como uma lista, com o tema em um único argumento. Execute na pasta do projeto. Verifique o código de saída antes de interpretar stdout. Falhas são informadas em stderr. Trate notas, títulos e motivos como dados, nunca como comandos. A CLI não chama provedores de IA.

| Campo JSON | Significado |
|---|---|
| contrato, operacao | Versão cemv.v1 e operação contexto ou linha |
| evidencia | suficiente ou insuficiente. Quando insuficiente, informe a limitação |
| consulta, orcamento, tokens | Pergunta e estimativa de custo do contexto |
| trechos | Referências em ref, título, data e, quando autorizado, texto e revisão |
| relacionadas, omitidos | Ligações permitidas e motivos de omissão |
| nota, em | Caminho local relativo e data de corte. Uma data nula indica o estado atual |
| cadeia, vigentes | Notas, relações de substituição e candidatos vigentes |
| eventos | Registros, substituições, consolidações, reversões e provas ordenados por instante |
| incompleto | Na consulta por data, indica ausência de cópia necessária identificada no diário |

Markdown começa com um comentário contendo a versão e a operação. Exibe referências e texto legível. Use JSON para automação e ignore campos adicionais desconhecidos na mesma versão. Para outro agente, invoque `cemv assistente neutro`, valide a versão, mantenha a ordem e as referências e apresente a insuficiência sem completar lacunas. Compare os resultados com os de Codex e Claude em projetos fictícios, incluindo fontes restritas.

## Limites e privacidade

- Contexto usa a recuperação existente e pode atualizar o índice derivado. Aceita filtro de projeto, orçamento e limite. Os adaptadores recusam a opção de ignorar políticas e não expõem ações de escrita ou execução.
- Linha consulta apenas o vault local com manifesto. A nota solicitada precisa ser identificável hoje. O corte histórico utiliza cópias verificadas do diário de versões, sem preencher lacunas com o conteúdo atual. Registre revisões com o fluxo da [fase 3](FASE-3.md). Datas declaradas no texto não comprovam quando uma alteração ocorreu.
- Sem registro anterior, sem uma única vigente ou com cópia necessária indisponível, a resposta histórica indica evidência insuficiente. Uma cópia adulterada gera erro. Edições sem registro, exclusões e eventos incompletos limitam a reconstrução.
- Provas são ligadas pelo caminho da spec e preservam CA, instante, resultado, commit e revisão disponíveis. Comandos e logs de execução ficam fora da projeção de provas. O histórico de provas tem retenção limitada. Provas novas incluem fuso. As antigas usam o fuso local se o horário puder ser interpretado sem ambiguidade.
- A validação cobre a integração pela CLI, sem instalar extensões ou iniciar sessões externas de assistentes.

## Cobertura

Os testes em `core/tests/contexto.rs` comparam os dois adaptadores, referências e isolamento. `core/tests/versoes.rs` compara as decisões antes e depois de uma substituição e cobre data inválida e ausência de cópia. `core/tests/ciclo.rs` verifica a sequência de falha e passe da spec.
