# Evals do plugin

Casos do `claude plugin eval` que medem o que as skills fazem **de verdade** quando um modelo as recebe: a skill certa dispara, a errada fica quieta e nada é gravado antes do "sim" do usuário. Todos os casos são fictícios (o repositório é público).

```bash
# gratuitos: só olham chamadas de ferramenta e regex (ainda gastam as chamadas do modelo sob teste)
claude plugin eval . --tag free --runs 1 --no-publish
# com juiz de LLM (qualidade da spec): caro, rode na mão
claude plugin eval . --tag judge --no-publish
# um caso só
claude plugin eval . --case devtrack-dispara --runs 1 --no-publish
```

- Cada caso roda 3 vezes por padrão e, com o plugin carregado, também **sem** ele (a diferença aparece como `Δ`). Os graders `tool_used: Skill` que acusam "a skill disparou" só indicam e não entram na nota do braço sem plugin.
- Os casos com `Write` liberado (`*-nao-grava-sem-sim`, `decision-propoe-sem-gravar`) pedem `--allow-tools Write`; sem isso o teste não prova nada, porque o agente nem consegue gravar.
- `context-dispara` é um diagnóstico: `/cemv-context` e `/cemv-resume` disputam o mesmo gatilho ("por onde eu estava?"). Nota abaixo de 1,0 ali é o sinal de que a descrição precisa mudar, não um bug do teste.
- Resultados vão para `evals/results/` (fora do git). O relatório local fica em HTML; use `--no-publish` para não enviá-lo ao claude.ai.
- Ponto de partida, não verdade: um caso que falha a cada rodada costuma ser caso mal escrito. Leia o transcript antes de mexer na skill.
