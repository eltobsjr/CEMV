# Fase 2 — memória coletiva de soluções

Quando a mesma falha aparece em outro projeto, `cemv recall` recupera os precedentes autorizados. O resultado inclui o ID da solução, o conteúdo permitido, a compatibilidade e eventuais alertas. A CLI registra o resultado de testes já realizados. Nenhum comando de correção ou de teste é executado pela biblioteca.

## Demonstração isolada

Execute na raiz da branch depois de compilar com `(cd core && cargo build --locked --release)`. O exemplo usa apenas dados fictícios em um diretório temporário. Os resultados de teste são simulados. Na operação real, confira a evidência e obtenha autorização antes de compartilhar, registrar uma aplicação ou promover um padrão.

```bash
(
  set -eu
  bin="$PWD/core/target/release/cemv"
  local_teste=$(mktemp -d)
  export HOME="$local_teste"
  mkdir -p "$HOME/dev/origem" "$HOME/dev/destino"
  cd "$HOME/dev/origem"
  "$bin" perfil OrigemSecondBrain --definir essencial --crossmem completo --sim
  id=$("$bin" solucao registrar --titulo "Reenvio de pedidos" \
    --sintoma "Pedidos repetidos após reconexão" --causa "Nova chave a cada envio" \
    --correcao "Preservar chave por cliente e evento" --restricoes "Requer ID estável" \
    --stack SQLite --versao 3.45 --condicao id-estavel \
    --descartada "Agrupar pela data" --motivo "Dois eventos no mesmo segundo" \
    --sim --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["id"])')
  "$bin" solucao validar "$id" --evidencia "Exemplo E01, duas entregas e um pedido" --sim
  "$bin" solucao compartilhar "$id" --escopo resumo \
    --resumo "Reenvio idempotente com chave única por cliente e evento" --confirmo --sim
  cd "$HOME/dev/destino"
  "$bin" perfil DestinoSecondBrain --definir estruturado --crossmem completo --sim
  "$bin" recall "reenvio idempotente" --stack SQLite --versao 3.45 --condicao id-estavel
  rev=$("$bin" solucao ver "$id" --json | python3 -c 'import json,sys; print(json.load(sys.stdin)["revisao_id"])')
  "$bin" solucao aplicar "$id" --stack SQLite --versao 3.45 --condicao id-estavel \
    --revisao-id "$rev" --resultado sucesso --evidencia "Exemplo E02, reenvio validado" --confirmo --sim
  cd "$HOME/dev/origem"
  "$bin" solucao padronizar "$id" --revisao "Exemplo de revisão de isolamento por cliente" --confirmo --sim
  "$bin" solucao ver "$id" --json
)
```

## Decisões de implementação

- Cada vault guarda as fichas e as aplicações próprias em `.cemv/solucoes.md`, Markdown com dados JSON. O arquivo tem modo 0600 e a escrita usa trava e substituição atômica. O diretório oculto evita a indexação genérica. Ao criar a pasta, a CLI gera regras locais de exclusão do Git se não houver .gitignore próprio. Confira regras já existentes em vaults versionados. O arquivo não é criptografado.
- A biblioteca funciona nos três perfis, inclusive sem pasta de soluções. O papel `solucoes` continua disponível para notas editoriais. Não copie fichas privadas nessas notas, pois elas seguem as regras gerais do vault.
- O motor lê as bibliotecas locais descobertas e aplica o escopo antes de criar um SQLite em memória por consulta. Reutiliza TF-IDF, FTS5 e fusão RRF. A próxima busca considera as políticas atuais e não precisa esperar por reindexação. Não há tabelas permanentes adicionais em xmem.db. O custo de reconstrução cresce com o acervo e deve ser medido na fase 3.
- O ID aleatório permanece estável. Uma impressão digital vincula a autorização à revisão aprovada. Edição manual do resumo interrompe o compartilhamento até nova aprovação. Isso detecta mudanças acidentais e não constitui autenticação de pessoas.
- A escolha de stack, versão e condição é declarada pelo responsável. Os três campos precisam coincidir, ignorando caixa e espaços nas extremidades. Versões distintas, inclusive correções menores, exigem nova análise. O motor não infere compatibilidade semântica nem executa o código sugerido.

## Permissões

| Manifesto da origem | Registro privado | Título autorizado | Resumo autorizado e validado |
|---|---|---|---|
| Ausente, inválido ou crossmem nenhum | Oculto | Oculto | Oculto |
| crossmem titulos | Oculto | ID e título | ID e título |
| crossmem completo | Oculto | ID e título | Resumo e contexto técnico aprovado |

A biblioteca exige crossmem explícito para divulgar informações. A política pode ser mais restritiva do que a das notas legadas. Acesso por outro projeto nunca inclui os campos privados de causa, correção, tentativas, provas ou revisão. O resumo, o título e a condição são textos revisados pelo responsável. Não inclua dados sensíveis nesses campos. A revogação afeta consultas futuras. Cada destino conserva o histórico de testes que ele mesmo realizou. Arquivos exportados anteriormente não podem ser recolhidos pelo índice.

## Confiança e falhas

1. **Registrada** — ficha local completa, privada por padrão.
2. **Validada** — a origem informou a evidência da revisão.
3. **Reutilizada** — outro projeto compatível registrou sucesso e autorizou o retorno com `--confirmo` e crossmem completo.
4. **Padronizada** — a origem revisou o conjunto de provas e confirmou a promoção. Alterar as provas compartilhadas exige reavaliação.

Sem autorização, um resultado de aplicação é local. Uma falha autorizada produz um alerta geral sem expor o motivo. A última tentativa por destino determina se há pendência. Após uma falha aberta, somente novo sucesso naquele destino permite voltar à revisão. O aviso histórico permanece. A revisão humana e o teste real continuam indispensáveis.

Para registrar falha, troque `--resultado sucesso` por `--resultado falha --motivo "descrição sanitizada"`. Para revogar na origem, use `cemv solucao compartilhar ID --escopo privado --sim`. Consulte aplicações locais com `cemv solucao historico ID`.

## Contrato de consulta

Use `cemv solucao buscar "sintoma" --json` para consultar a biblioteca diretamente. `cemv recall` também inclui soluções dos outros projetos e respeita o limite total. No JSON, itens com `tipo: solucao` têm ID e referência lógica em vez de caminho de arquivo. Filtros exclusivos de notas como --kind, --since e --project-atual mantêm a busca anterior. Veja o [protocolo das skills](../references/solucoes.md).

## Verificação

O comando `(cd core && cargo test --locked --test solucoes)` roda os dez testes da fase em projetos temporários. A suíte cobre isolamento lexical, título, revogação, compatibilidade, revisão obsoleta, acesso à evidência local, recuperação após falha, integridade de arquivo e reconstrução do índice.
