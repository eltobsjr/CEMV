# Fase 0 — estabilização local do CEMV

Verificação de 15/12/2026 sobre a base ff490a1. A fase 0 foi validada localmente. O fluxo remoto ainda depende de envio ao GitHub. Esta etapa não publica uma release.

## Reprodução do CI

O mesmo código foi verificado em dois clones locais. Com profundidade 1, os testes e a compilação passaram, mas a guarda encerrou com código 1 e dez ocorrências. Com histórico completo, a guarda encerrou com código 0. Ela precisa dos blobs originais dos arquivos de terceiros para comparar linhas idênticas. O job motor passou a usar fetch-depth 0. As regras da guarda permanecem intactas.

O job roda o Cargo dentro de core/ para respeitar rust-toolchain.toml. A opção --locked protege a resolução registrada no Cargo.lock. Em uma instalação Rust sem toolchain padrão, executar Cargo na raiz com --manifest-path não selecionou o toolchain de core/.

## Como repetir

Na raiz do repositório, com Rust, Python 3, PyYAML, Git, Bash, rsync e GNU time instalados, use um checkout com histórico completo. O teste de integração exige Linux com permissões POSIX.

```sh
(cd core && cargo test --locked && cargo build --release --locked)
CEMV_TEST_BIN=core/target/release/cemv python3 -I -m unittest discover -s tests -v
core/target/release/cemv guard --tree
python3 -I scripts/medir-motor.py core/target/release/cemv
```

O conjunto completo local passou com 19 testes Rust e 42 testes Python. Sem CEMV_TEST_BIN, a descoberta Python ignora os testes que executam o binário. O job motor sempre fornece esse caminho. Os testes das skills verificam nomes, aliases, encaminhamento de argumentos e comandos contra a ajuda da CLI. Não medem a escolha de skill por um modelo remoto.

## Instalação e continuidade

- Testar instalação limpa e atualização simulada em pastas temporárias. Detectar ferramenta desatualizada, restaurar o binário, guardar o legado e conferir compatibilidade do caminho antigo.
- Executar SessionStart, SessionEnd e PostToolUse habilitados e desabilitados. Validar consulta de uma nota fictícia em outro projeto.
- Verificar a cópia de um vault sintético em disco simulado, manifesto SHA-256, restauração integral em outro HOME, permissões e busca após reconstruir o índice. O destino de teste passa a excluir discos reais.
- Caso de regressão confirmado antes da correção. Após mudar um arquivo de 0640 para 0600 sem editar o conteúdo, a cópia permanecia em 0640. Em volumes POSIX o script passa a propagar modos. Proprietários, grupos, ACLs, criptografia e mídia física não são cobertos por esse teste.
- A atualização local das skills e hooks mantém o aplicativo instalado. Arquivos em cache podem ser substituídos ao reinstalar a versão publicada. A distribuição definitiva depende de uma versão que inclua as mudanças.

## Linha de base da CLI

Amostra sintética local de 500 notas curtas. SQLite com 839.680 bytes. Cada rodada inclui o início de um processo da CLI. Os tempos variam com hardware, cache e carga. O tempo de CPU é a soma aproximada das leituras de usuário e sistema do GNU time.

| Operação | Execuções | Mediana | p95 | Pico de RSS | CPU acumulada |
|---|---:|---:|---:|---:|---:|
| Primeiro índice | 1 | 39,02 ms | — | 12.132 KiB | 0,02 s |
| Índice sem alterações | 20 | 16,02 ms | 20,86 ms | 9.000 KiB | 0,07 s |
| Busca por identificador | 50 | 13,69 ms | 25,95 ms | 10.816 KiB | 0,19 s |

A avaliação de relevância local usa outro conjunto, privado, com 14 casos positivos. A resposta esperada apareceu no top 3 em 13 casos e no top 5 em 14. MRR de 0,871. Esta amostra não mede abstenção. A fase 3 prevê ampliá-la para 100 casos.
