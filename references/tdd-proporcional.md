# TDD proporcional

Risco alto ou arquitetura exigem tamanho grande e plano de reversão. Risco médio exige ao menos padrão. A regra independe do perfil do vault e do número de arquivos.

Entre a Especificação e a Verificação fica a implementação. O teste vem antes do código, na medida do tamanho da tarefa. O que conta como prova é a verificação rodando (`cemv spec verificar`), nunca o agente dizer que testou.

| Tamanho | Antes do código | Prova de que está pronto |
|---|---|---|
| **Mini** | 1 critério com 1 verificação (comando ou, sem jeito de automatizar, passo manual curto) | a verificação passou uma vez depois da mudança |
| **Padrão** | escreva o teste de cada critério e **mostre-o falhando** (`spec verificar --spec NNN --ca CAxx`: a falha fica no histórico da prova, com data e commit) | o mesmo comando passa; o histórico mostra falha antes e passe depois |
| **Grande** | `/cemv-rfc` com a decisão, depois um **contrato** (a interface pública: assinaturas, formato de dados, erros) e **fatias** pequenas, cada uma com os seus critérios | cada fatia fecha como uma spec padrão; o contrato tem o seu próprio teste |

## Regras

- **Falhar antes vale tanto quanto passar depois.** Um teste que nunca falhou pode não testar nada. No tamanho padrão, mostre ao usuário a saída da falha antes de escrever o código.
- **Critério diz comportamento, não implementação.** "A busca ignora acento", não "a função `normaliza()` usa NFD". O arquivo fica na seção `## Arquivos por critério` da spec (`- CA01: src/busca.py, tests/test_busca.py`), que é o que liga o critério ao código.
- **Ligação critério → arquivos.** Vem da seção `## Arquivos por critério` e dos caminhos que aparecem no comando de verificação. Sem isso, vale a convenção da linguagem (`tests/test_x.py` para `x.py`, `x.test.ts`, `x_test.go`, `test/x_test.dart`). É o que faz um ✅ virar `reconferir` quando o arquivo muda, e o que o `tdd-hook` aponta.
- **O `tdd-hook` só avisa.** Com `tdd-hook: true` no manifesto (desligado por padrão), editar um arquivo traz uma linha com os critérios e testes que ele afeta. Ele não roda teste nenhum; quem roda é você, com `spec verificar` ou o comando do teste.
- **Comando de verificação é de quem aprova:** o texto exato passa pelo dono antes da primeira execução (`references/vault-resolve.md`, seção 4).
