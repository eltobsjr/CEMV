# Perfil do vault e risco da tarefa

O perfil dimensiona a documentação inicial. O risco define a prova. A política de acesso, os caminhos declarados, o idioma e os pedidos explícitos do usuário continuam valendo. Só altere o perfil por escolha expressa.

## Resolução

Resolva o vault pelo protocolo de `vault-resolve.md`. Sem a chave `perfil`, mantenha o fluxo legado e seus módulos. Se não houver manifesto, siga a migração assistida com cópia antes de propor perfil. Em um vault com perfil, consulte o plano a partir da pasta do projeto.

```bash
"${SB:-$HOME/.local/share/cemv/bin}/cemv" perfil "{vault}" --json --tarefa ajuste --risco baixo
```

Substitua tarefa e risco conforme a demanda. Use os caminhos de `papeis` retornados, inclusive quando apontarem para pastas personalizadas. O mapa diferencia o que já existe de `sob_demanda` e `alteracoes`. Uma sugestão não autoriza uma mudança. Se o plano falhar, preserve os arquivos e informe o motivo. Leituras e auditorias não devem criar estrutura. Sem índice, consulte apenas arquivos autorizados no vault atual.

## Regras de escrita por perfil

Estas regras prevalecem sobre modelos extensos e caminhos fixos das skills. Preserve arquivos anteriores, modelos locais e permissões. Módulos explicitamente configurados continuam disponíveis. Consulte o usuário para ampliar uma lista explícita de módulos. O perfil fornece os padrões quando a lista foi omitida.

- **Essencial** usa apenas manifesto e estado no início. Mantenha no estado o objetivo, o próximo passo e a verificação. Anexe decisões e aprendizados breves em seções datadas. Evite índices, históricos e pastas vazias. Para tarefa formal ou de alto risco, proponha os documentos indispensáveis no caminho aprovado, mesmo sem promoção.
- **Estruturado** acrescenta decisões, soluções e specs na primeira necessidade. Para criar uma dessas pastas use `perfil "{vault}" --ativar decisoes|solucoes|features` com um único papel e confira o plano antes de acrescentar `--sim`. Nenhuma outra pasta é obrigatória.
- **Completo** prepara os três papéis anteriores e contratos, RFCs, evidências, incidentes, histórico, arquitetura, padrões e releases. Use referências entre documentos em vez de repetir o texto. Mantenha apenas um registro para cada prova.

## Como escolher a prova

| Situação | Tamanho mínimo | Prova |
|---|---|---|
| Ajuste de baixo risco | Mini | Objetivo e uma verificação reproduzível |
| Funcionalidade ou risco médio | Padrão | Critérios e teste que falha antes da correção |
| Alteração arquitetural ou alto risco | Grande | RFC, contrato, teste de regressão, evidência e plano de reversão |

Trate perda potencial de dados, alteração de acesso, migração destrutiva ou impacto amplo como risco alto. Na dúvida sobre impacto, esclareça antes de minimizar. Nunca execute comandos de verificação sem a aprovação exigida. Uma correção de texto no Completo pode ser mini.
