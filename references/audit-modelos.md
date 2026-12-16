# Modelos do /cemv-audit

Texto longo tirado de `skills/cemv-audit/SKILL.md` para economizar contexto: a skill aponta para cada modelo e você o abre só quando for gerar o arquivo correspondente.


## Modelo 1 — Passo 3 — Gerar o relatório

```markdown
# Auditoria CEMV — {NomeProjeto} ({data-de-hoje})

## Resumo

| Verificação | Status | Problemas |
|---|---|---|
| Links no MEMORY.md | {✅ OK / ⚠️ N problemas} | {N} |
| Caminhos nas memórias | {✅ OK / ⚠️ N problemas} | {N} |
| Tarefas abandonadas | {✅ OK / ⚠️ N problemas} | {N} |
| Padrão dos devtracks | {✅ OK / ⚠️ N problemas} | {N} |
| Memórias conflitantes | {✅ OK / ⚠️ N problemas} | {N} |
| Vault x manifesto | {✅ OK / ⚠️ N problemas} | {N} |
| README atualizado | {✅ OK / ⚠️ N problemas} | {N} |
| Limites do MEMORY.md | {✅ OK / ⚠️ N problemas} | {N} |
| Links e referências | {✅ OK / ⚠️ N problemas} | {N} |
| Frontmatter e frescor | {✅ OK / ⚠️ N problemas} | {N} |
| Segredos (se versionado) | {✅ OK / ⚠️ N problemas / — não se aplica} | {N} |
| Tipo de documento (se ligado) | {✅ OK / ⚠️ N avisos / — não se aplica} | {N} |
| Equipe em vault privado | {✅ OK / ⚠️ N avisos} | {N} |
| Índice, estado e backup | {✅ OK / ⚠️ N avisos} | {N} |
| Integridade de caminhos | {✅ OK / ⚠️ N problemas} | {N} |
| Memória cruzada (parados, contradições, duplicatas) | {✅ OK / ⚠️ N avisos} | {N} |

{Se tudo OK}: Nenhum problema encontrado. CEMV saudável.

---

## Problemas encontrados

{Para cada problema, uma seção:}

### ⚠️ {Nome do problema}
**Onde:** {arquivo ou local específico}
**O que está errado:** {descrição clara}
**Ação sugerida:** {o que fazer para corrigir}
```

## Comandos de governança

Se o binário instalado os tiver, use `cemv obsoletos`, `cemv contradicoes` e `cemv duplicatas`. Para unificar ou substituir, mostre a prévia de `cemv consolidar` ou `cemv versao substituir` e só grave com o sim do usuário.
