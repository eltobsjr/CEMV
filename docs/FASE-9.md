# Fase 9 · CEMV 1.0.0

Versão para Linux x86-64, aprovada em 16/12/2026. Não há migração de vaults nesta entrega.

## Qual pacote usar

| Arquivo | Escolha |
|---|---|
| `cemv-padrao.tar.gz` | Janela e CLI com SQLite e FTS5. Comece por este pacote. |
| `cemv-vetores.tar.gz` | Mesma janela com suporte a ONNX. Funciona por palavras até configurar o modelo local. |

Os dois precisam de GTK3 e WebKitGTK 4.1. O pacote com vetores não inclui pesos. Consulte [a fase 4](FASE-4.md) antes de baixar o modelo. A reordenação experimental continua fora da distribuição.

## Instalação, atualização e reversão

1. Confira a origem dos arquivos. Na pasta dos dois pacotes, execute `sha256sum -c SHA256SUMS`. O manifesto detecta alteração em relação às cópias locais. Não é assinatura do editor.
2. Extraia a variante escolhida, por exemplo `tar -xzf cemv-padrao.tar.gz`. Entre em `cemv-padrao` e verifique `ldd desktop/target/release/cemv`. Resolva dependências ausentes antes de continuar.
3. Para instalar ou atualizar na conta escolhida, feche a janela, execute `bash scripts/install-tools.sh` e guarde o caminho da cópia de reversão impresso durante a atualização. Confira com `bash scripts/install-tools.sh --check`. O atalho CEMV e a CLI usam o mesmo executável em `~/.local/share/cemv/bin/cemv`. Sem argumentos, ele abre a janela.
4. A instalação das ferramentas não troca automaticamente as skills em cache. No Claude use o plugin da mesma versão. No Codex vincule as pastas em `skills/` à área de skills do cliente, mantendo as referências relativas pela raiz real. Antes de substituir vínculos existentes, registre seus destinos. Reinicie o cliente, confira a descoberta das 19 skills e compare `assistente codex contexto "cupom" --json` com `assistente claude contexto "cupom" --json` em um projeto de teste.
5. Para voltar, feche a janela e execute `bash scripts/install-tools.sh --reverter "$COPIA"`, com COPIA igual ao caminho completo informado na atualização. Se o manifesto divergir, a operação para antes da troca. Confira o arquivo `VERSION` ao lado do binário. Restaure separadamente a versão anterior do plugin e os vínculos dos clientes se os tiver trocado.

A reversão cobre executável, versão, scripts gerenciados, ícones e atalho. Não altera notas, banco, configuração do assistente ou modelos. A primeira instalação não tem versão anterior. O app legado permanece em `app/`. Mantenha-o se depender do editor avançado ou de plugins do Obsidian. Consulte as [diferenças da janela](FASE-8.md).

### O que muda ao atualizar

- A janela nova ocupa o lugar do app anterior, no mesmo executável e no mesmo atalho. O editor avançado, os plugins e o canvas deixam de abrir por ali até você reverter.
- Vault sem `_secondbrain.md` continua fora do índice, como na 0.10.2. A janela lista esses vaults em Projetos com a prévia de migração, mas não abre as notas deles. Edite-as por outro programa até a fase 10.
- O índice é o mesmo nas duas versões. Um ensaio com vaults fictícios alternou 0.10.2 e rc.1 sobre o mesmo banco sem erro.

## Operação por perfil

| Perfil | Começo | Quando ampliar |
|---|---|---|
| Essencial | Manifesto e estado com objetivo, próxima ação e verificação | Registre decisões curtas no estado. Proponha uma spec se o risco exigir. |
| Estruturado | Estado e módulos sob demanda | Ative decisões, soluções ou features quando surgir a primeira necessidade. |
| Completo | Specs, contratos, arquitetura, incidentes e evidências | Vincule requisito, critério, teste e prova. Referencie a mesma prova em vez de duplicá-la. |

Em Projetos, confira perfil e privacidade antes de trabalhar. A tarefa determina a prova exigida. Use [as regras de perfil](../references/perfis.md) e respeite os caminhos declarados. Preservar o perfil legado até a fase 10.

### Percurso na janela

1. **Início** mostra a próxima ação. **Projetos** permite conferir o projeto ativo e seu perfil.
2. Em **Buscar**, digite o sintoma, confirme fonte e revisão. Em **Soluções**, confira compatibilidade antes de reutilizar uma correção. Resultados restritos não autorizam leitura do corpo.
3. Em **Quadro**, acompanhe o trabalho. Em **Specs**, confira o comando exato e os critérios antes de aprovar uma verificação.
4. Em **Notas**, salve com Ctrl S e revise conflitos de edição. **Grafo** mostra relações e oferece lista navegável pelo teclado.
5. Use **Insights** para tendências, **Saúde** para diagnóstico do índice e **Ajustes** para conferir versão, acesso e modelo.

Ctrl K abre a paleta. Setas selecionam uma opção, Enter confirma e Esc fecha. Alt 1 a 9 troca de área. Alt ← volta.

### Cópia e recuperação

Confira `bash scripts/backup.sh sources` e faça uma simulação com `run --dry-run` antes de copiar para um disco marcado. O backup é legível sem criptografia. Um manifesto com `backup: false` exclui o vault e a memória do Claude vinculada pela chave do caminho do projeto. Confira manualmente pastas de memória antigas, renomeadas ou sem vínculo. A exclusão não apaga cópias anteriores.

Para incluir provas, logs e prevenção nas pastas padrão, use `CEMV_BACKUP_PROVAS=1` tanto na listagem quanto na execução do backup. Revise o conteúdo dos logs antes de autorizar. Dados em diretórios personalizados exigem cópia separada. O identificador das provas depende do caminho absoluto do vault. Restaure primeiro em área de teste, confira `verify --all` e `restore-test`, e valide o caminho original. Aprovações de execução são locais e devem ser revisadas novamente no destino. Reconstrua o índice a partir das fontes permitidas.

## Verificação feita antes do lançamento

| Capacidade | Evidência |
|---|---|
| Memória de falhas | `core/tests/solucoes.rs` cobre revisão, falha privada e revogação |
| Consolidação assistida | `core/tests/solucoes.rs` cobre duplicatas sem fusão automática |
| Contexto inteligente | `core/tests/contexto.rs` verifica fontes, orçamento, ausência de resposta e paráfrase |
| Memória preventiva | `core/tests/ciclo.rs` liga prevenção, execução e revisão das provas |
| Divergências | `core/tests/contradicoes.rs` aponta documentos conflitantes sem editá-los |
| Independência de assistente | `tests/test_auditoria_skills.py` compara permissões e formatos nos adaptadores |
| Evolução temporal | `core/tests/versoes.rs` verifica substituições, histórico e reversão |

Resultados locais em dados sintéticos

- 68 testes do motor sem vetores, 1.077 do app legado e 47 Python. A rodada com vetores e modelo foi feita antes das correções de revisão, com 66. A suíte Python inclui cópia adulterada, atualização, reversão e backup.
- Referência de busca nos binários desktop com 76/100 por palavras e 93/100 com MiniLM. Isolamento de 15/15 nas duas variantes. As 25 perguntas semânticas passaram de 2 para 18 acertos.
- Chrome com ponte Rust nas 11 áreas em 1920×1080, 1366×768 e 900×600, incluindo zoom de 150% na menor janela. Verificados carregamento, erros de página, nomes de controles, foco, paleta e navegação. Wayland virtual com Mutter e Orca em 1366×768. AT-SPI enumerou as 11 áreas, seletor de projeto e cabeçalhos. Qualidade da fala e usabilidade com pessoas ainda não foram avaliadas.
- Codex local detectou 38 entradas ativas, verificadas pelo destino dos links. Claude reconheceu as 19 skills, 19 aliases e três hooks na validação do plugin. Depois disso, `recall` e `feature` rodaram numa sessão real do Claude com projetos fictícios. Os demais roteiros e o Codex não foram executados por um modelo.

### Revisão posterior da janela

Corrigido e conferido na janela nativa em tela virtual:

- fechar a janela com texto não salvo agora pergunta antes;
- reindexar pela paleta não descarta mais a edição aberta;
- arrastar cartões grava a nova coluna;
- Enter confirma os formulários e o quadro vazio explica como começar.

Corrigido no motor, com testes em `core/tests/tela.rs`:

- salvar uma nota que não está em UTF-8 apagava caracteres. Agora ela abre só para leitura;
- salvar preserva o fim de linha do Windows;
- `CLAUDE.md` e memória do assistente citados na busca ou no grafo agora abrem, só para leitura.

### Repetir no checkout de desenvolvimento

Use um ambiente de testes com HOME e dados isolados. Os pacotes Rust precisam estar em cache. Para a interface use Python com Playwright e Chrome local. A variável CHROME permite indicar outro executável compatível.

```bash
(cd core && cargo test --locked --offline)
(cd core && CEMV_TEST_MODELO="$MINILM" cargo test --locked --offline --features vetores)
(cd app/src-tauri && cargo test --locked --offline)
(cd desktop && cargo build --offline --locked --release && cargo build --offline --locked --example ponte)
CEMV_TEST_BIN="$PWD/desktop/target/release/cemv" python3 -I -m unittest discover -s tests
python3 -P desktop/dev/validar.py
bash scripts/distribuir-local.sh
```

A distribuição usa arquivos versionados, compila a janela em pasta temporária e rejeita binários com o caminho da conta de compilação. Confira os pacotes em `desktop/target/distribuicao/`. Antes da publicação, confirme a versão final, gere novamente os arquivos e os hashes e repita a verificação no ambiente de destino.

### Ensaio de distribuição da rc.1

Em uma conta simulada, uma cópia da 0.10.2 recebeu primeiro a variante padrão e depois a variante com vetores. O instalador confirmou cada versão e o validador de atalhos aceitou os dois arquivos de menu. Após a reversão, o SHA-256 do executável coincidiu com o original da 0.10.2. A CLI instalada do usuário ficou fora do teste de escrita.

Os dois executáveis empacotados passaram nos 47 testes Python. Na validação separada com MiniLM, o pacote vetorial encontrou 17/20 respostas nas três primeiras posições, 20/20 nas cinco primeiras e rejeitou 10/10 perguntas sem resposta. O pacote padrão abriu em Wayland e passou na validação local do plugin do Claude. O Codex resolveu as 38 entradas do pacote. A validação ocorreu em uma distribuição Linux, sem certificação para outras distribuições.
