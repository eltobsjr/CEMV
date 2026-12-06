# Execução da evolução CEMV

Diário da evolução do SecondBrain para o ciclo CEMV (Contexto, Especificação, Memória, Verificação), fase a fase, com a evidência de cada uma. Tudo rodou com `HOME` isolado num diretório temporário e `python3 -I`; nada foi instalado nas ferramentas do dono.

## Fase 0 — Arrumar a casa

**O que mudou**
- Branch local `cemv` criada a partir do estado da pasta de trabalho (sem worktree, para não perder o pendente).
- O trabalho pendente (44 arquivos alterados e 9 novos) foi lido e commitado em seis commits lógicos: motor (frontmatter, segredos, busca, ciclo de vida), pendências e quadro, hooks, backup, interface e skills/evals.
- Textos defasados corrigidos: `CLAUDE.md` (decisões até 016), README (link para documento que saiu do repositório), `ESTADO.md` do vault do plugin (19 skills, 240 testes).
- `sp/` e `externo/` eram só diretórios vazios, nunca versionados: listados e removidos com `rmdir` (que só apaga diretório vazio).
- Linha de base de tokens: `scripts/orcamento.py` mede descrição e corpo de cada skill (caracteres e tokens ≈ caracteres/4) e `tests/test_orcamento.py` cobra um teto. Entrou na lista `FILES` do instalador; `tests/test_install.py` agora exige que todo script de `scripts/` esteja na lista e seja instalado.
- Incoerências registradas em `docs/PENDENCIAS-CEMV.md`.

**Linha de base medida**

| | caracteres | tokens estimados |
|---|---|---|
| descrições (entram em toda sessão) | 10.433 | ≈ 2.609 |
| corpos (entram quando a skill roda) | 99.334 | ≈ 24.834 |

**Testes**: antes 240 (OK); depois 246 (OK), os 6 novos são de orçamento e instalação. `guard_publico.py --tree`: árvore limpa.

**Pendente**: nada que bloqueie a Fase 1.
