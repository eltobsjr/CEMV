# Fase 1 — vaults adaptativos

O comando `cemv perfil` funciona no motor Rust da branch `reestruturacao-cemv-1.0`. O perfil é uma chave opcional do manifesto de esquema 2. Um vault sem essa chave continua no fluxo legado até uma escolha explícita. O esquema do SQLite permanece igual.

## Prévia sem instalação global

Na raiz do repositório, compile a CLI e salve o caminho em uma variável da sessão. O exemplo abaixo apenas consulta o vault do próprio projeto.

```bash
(cd core && cargo build --locked --release)
export SB="$PWD/core/target/release"
"$SB/cemv" perfil SecondBrainSecondBrain --json
```

Em outro projeto, indique o caminho do vault correspondente. O motor detecta a stack na pasta que contém o vault. Use as opções para informar fatos que o código não revela. A prévia mostra os motivos da sugestão, o perfil atual, a proposta, os caminhos, os itens sob demanda, as mudanças e a verificação mínima.

```bash
"$SB/cemv" perfil LojaSecondBrain --equipe 3 --integracoes 1 --risco medio --tarefa feature
"$SB/cemv" perfil LojaSecondBrain --definir estruturado
```

Para gravar, repita o plano escolhido com `--sim`. Apenas a criação aceita `--crossmem`. Por precaução, um novo vault fica fora do índice por padrão (`nenhum`). Com `titulos`, outros projetos podem consultar títulos. Com `completo`, podem consultar o conteúdo. A CLI cria o manifesto com `versionado: false` e não altera o Git. Proteja a pasta pessoal no .gitignore antes de inserir notas. Ativar um perfil em um manifesto existente conserva a política anterior.

## Perfis e pastas

| Perfil | Estrutura inicial | Como evoluir |
|---|---|---|
| Essencial | Apenas _secondbrain.md e ESTADO.md | Guardar objetivo, situação, próximo passo e prova. Registrar decisões simples no estado. |
| Estruturado | Mesmos dois arquivos e caminhos disponíveis para três papéis | Ativar decisoes, solucoes ou features na primeira necessidade. |
| Completo | Base anterior e pastas para decisões, soluções, specs, contratos, RFCs, evidências, incidentes, devtracks, arquitetura, releases e padrões | Adicionar documentos quando existir uma decisão ou evidência real. |

O perfil fornece caminhos padrão. O manifesto não precisa repetir o mapa inteiro. Papéis declarados em `papeis` têm prioridade sobre pastas reconhecidas e padrões. Por exemplo, uma pasta ADR existente substitui decisions e HUs pode atender ao papel features. Em caso de ambiguidade, declare explicitamente o caminho antes de aplicar. Módulos e notas já existentes permanecem disponíveis mesmo após redução. As skills usam a referência [Perfis e risco](../references/perfis.md).

## Exemplo em pasta de teste

Este exemplo usa um diretório temporário e não instala ferramentas. A última prévia deve apresentar a lista de alterações vazia.

```bash
(
  exemplo=$(mktemp -d) || exit 1
  export HOME="$exemplo"
  cd "$exemplo" || exit 1
  "$SB/cemv" perfil LojaSecondBrain --definir estruturado --sim
  "$SB/cemv" perfil LojaSecondBrain --ativar features --sim
  "$SB/cemv" perfil LojaSecondBrain --definir completo --sim
  "$SB/cemv" perfil LojaSecondBrain --definir essencial --sim
  "$SB/cemv" perfil LojaSecondBrain --definir essencial --json
)
```

## Regras de sugestão

O sinal de maior complexidade prevalece. Os limites são heurísticas iniciais. A escolha manual prevalece sobre a recomendação.

- Uma pessoa, nenhuma integração e risco baixo são as hipóteses quando os parâmetros são omitidos. Sem outro sinal, a recomendação é Essencial.
- Aplicativo web ou mobile, equipe de 2 a 5, uma integração ou risco médio sugerem Estruturado.
- Monorepo, equipe de 6 ou mais, duas ou mais integrações ou risco alto sugerem Completo.

A tarefa usa uma escala independente. Um ajuste de baixo risco exige uma prova mini, uma feature ou risco médio pede teste e critério padrão, e arquitetura ou risco alto requer contrato, regressão, evidência e reversão. A CLI recomenda o tamanho. A execução de testes continua no fluxo de specs e exige aprovação. A recomendação nunca promove o vault sozinha.

## Migração e recuperação

1. Em vault não vazio sem manifesto, revisar primeiro `cemv auto migrar <vault>`. O comando de perfil recusa a gravação direta nesse caso. A migração anterior produz uma cópia integral ao receber `--sim`.
2. Conferir a prévia de `perfil` com o perfil de destino. Revisar principalmente caminhos personalizados, política de acesso e campos inválidos.
3. Aplicar com `--sim`. Antes de trocar um perfil existente, o motor salva o manifesto anterior fora do vault em backups/perfis na pasta de dados do CEMV. A saída indica a cópia exata. A troca do manifesto é atômica. A criação de pastas não é transacional. Se houver interrupção, conferir a prévia e repetir para completar o que falta.
4. Comparar o manifesto salvo e o atual para reverter. Reduzir o perfil nunca apaga pastas ou documentos. Para voltar ao comportamento legado, remover apenas a chave perfil após conferir a cópia. Não substituir notas ou alterações posteriores.

## Validação

Execute `(cd core && cargo test --locked --test perfis)` para os casos da fase e siga [a suíte completa](FASE-0.md). Os testes usam projetos temporários. Incluem promoção e redução, aplicação repetida, pasta personalizada, YAML compacto, CRLF, arquivo de estado, isolamento de política, links simbólicos, conflito de caminhos, sugestão por equipe, stack e risco, e recusa de gravação sem opção explícita.

### Resultado em 15/12/2026

Passaram 30 testes Rust, incluindo 11 específicos de perfis, e 43 testes Python com o binário de release. A verificação das 19 skills e dos aliases é estática e também compara comandos com a ajuda da CLI. Os corpos das skills somaram 95.458 caracteres, abaixo do teto de 96.000. A execução separada de `cemv check` nos três perfis recém-criados não apontou papéis ausentes. Os testes não migraram vaults reais. Esta fase não atualizou o cache global de plugins nem o aplicativo instalado.
