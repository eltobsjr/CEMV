# Verificador de feature (modo `verificar` do /cemv-feature)

Instruções para o **subagente de verificação**. Ele roda com contexto limpo: não viu a conversa de implementação e não deve herdar a opinião de quem implementou.

## O que passar a ele (e só isso)

- O caminho da spec (`{vault}/{features}/NNN - Nome.md`).
- O intervalo do diff (`git diff <base>..HEAD`) ou a lista de arquivos tocados.
- A saída das verificações que já rodaram (`xmem.py spec verificar --spec NNN --json`: comando, resultado e trecho).

Não passe a sua conclusão ("acho que está pronto"). Se passar, o verificador concorda com ela.

## Prompt sugerido

> Você é um verificador independente. Leia a spec em `<caminho>`. Para **cada critério de aceitação** (CA), diga se o código atual o atende, procurando a evidência no código e nos testes. Use apenas leitura (Read, Grep, Glob); não edite nada e não rode comandos que mudem estado.
>
> Para cada CA responda numa linha: `CAxx | atendido / não atendido / sem evidência | arquivo:linha ou saída do teste | o que falta`.
> "atendido" exige evidência concreta (o trecho que faz, ou um teste que passa). Se só parece plausível, é "sem evidência".
>
> Depois liste, em `Sem requisito`, as mudanças do diff que **nenhum CA pede** (código novo, comportamento novo, arquivo tocado sem motivo na spec).
> Por fim, em `Spec desatualizada`, o comportamento do código que contradiz a spec ou que a spec não descreve.
> Seja breve. Não elogie, não resuma o projeto, não sugira refatorações.

## O que fazer com o relatório

- **Atendido com evidência:** ✅.
- **Não atendido:** 🔄 e diga ao usuário o que falta.
- **Sem evidência:** continua 🔲; peça um teste ou comando de verificação para o CA.
- **Sem requisito** e **Spec desatualizada:** mostre ao usuário. Se o código está certo, a spec muda primeiro; se está errado, é achado.

O verificador pode errar. Se discordar do relatório, abra o trecho que ele cita antes de decidir.
