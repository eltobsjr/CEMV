# Fase 10 — adaptar vaults existentes

Um vault sem `perfil` segue o fluxo antigo até o dono escolher um. Adaptar é escolher o perfil: o manifesto ganha a linha `perfil:` e, conforme o perfil, são criadas pastas vazias ou um `ESTADO.md` em branco. Nenhuma nota é movida, renomeada ou apagada, e a política de acesso não muda.

## Procedimento

1. **Inventário.** `cemv vaults` e, em cada um, `cemv perfil NomeSecondBrain` (sem `--sim`, só mostra a prévia). A sugestão é uma heurística: confira antes de aceitar.
2. **Backup.** Copiar cada vault para fora do projeto, comparar os hashes e ensaiar a restauração.
3. **Simulação.** Aplicar o perfil em uma cópia e comparar arquivos, `cemv check` e o índice, usando um banco separado em `CEMV_XMEM_DB`.
4. **Aprovação.** Mostrar ao dono a mudança exata de cada vault antes de gravar.
5. **Lotes.** Começar por poucos vaults pequenos e fora do git. Depois de cada um, comparar com a simulação e parar na primeira diferença.
6. **Índice.** `cemv index --full`. Os vetores só existem se houver modelo instalado.

```bash
cemv perfil ProjetoSecondBrain --definir essencial --sim
```

## Reversão

Restaurar o `_secondbrain.md` da cópia e remover as pastas vazias e o `ESTADO.md` criados. Cada vault é independente. Vault versionado mostra a alteração no git do projeto; o commit é do dono.

## Resultado

O procedimento foi aplicado em 16/12/2026, em lotes aprovados, sem perda de nota nem mudança de política. Perfil, checagem, specs e painel foram conferidos por comando em cada vault; o dono conferiu a janela. As skills não foram executadas por um assistente em cada vault. Sem modelo instalado, não houve vetores a reconstruir.
