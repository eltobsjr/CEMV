# Fase 4 · Vale a pena reordenar?

**Manter fora do fluxo padrão.** O segundo modelo trouxe um acerto semântico adicional nas primeiras três posições. O maior ganho veio no conjunto separado, pequeno e sintético. Só a etapa extra com o modelo carregado já custa mais que os cerca de 14 ms da busca lexical de referência.

## Medição na base da fase 8

A execução de controle com MiniLM acertou 93/100, inclusive 15/15 de isolamento, 15/15 de precedentes e 10/10 de abstenção. A [medição histórica](FASE-4.md) deu 92/100. A comparação abaixo usa os mesmos candidatos na mesma execução, sem atribuir essa diferença ao segundo modelo.

| Grupo | Casos | Acertos nos 3 primeiros antes → depois | Acertos nos 5 primeiros | MRR@5 antes → depois |
|---|---:|---:|---:|---:|
| Literal | 20 | 20 → 20 | 20 | 1 → 1 |
| Semântica | 25 | 18 → 19 | 20 | 0,5933 → 0,6100 |
| Atual | 15 | 15 → 15 | 15 | 1 → 1 |
| Validação separada com resposta | 20 | 17 → 20 | 20 | 0,7542 → 0,7917 |

O exemplo Rust consulta a busca híbrida com limite 8 e retém, entre os primeiros cinco, apenas documentos completos dentro da pasta de ensaio. O Python pontua pares de consulta e título com corpo, truncados a 512 tokens. A ordem original desempata. MRR@5 é a média de 1/posição, com zero para ausentes. Cinco respostas semânticas ficaram fora dos cinco candidatos. Para recuperá-las será necessário melhorar a seleção inicial.

A segunda etapa não decide abstenção, nem avalia precedentes ou isolamento. A validação separada tinha ainda dez perguntas sem resposta, todas rejeitadas pelo controle. Não há pontuação de ponta a ponta das 100 consultas com o segundo modelo.

Em CPU com duas threads, 63 consultas tinham pelo menos dois candidatos. Carga de 648 ms, mediana adicional de 38,32 ms e p95 de 59,27 ms por lote, incluindo tokenização e ordenação. Pico de 594.616 KiB (581 MiB) do processo Python inteiro em Linux. Esse pico inclui runtime e bibliotecas. O arquivo ONNX ocupa cerca de 114 MiB. A repetição sobre a base anterior teve os mesmos acertos e p95 de 59,47 ms. Reavaliar com exemplos mais variados se houver demanda por um modo opcional de maior precisão.

## Reprodução isolada

Use Linux x86_64 com AVX2, Python 3.12 em ambiente isolado com numpy 2.5.5, tokenizers 0.22.2 e onnxruntime 1.32.0. Prepare MiniLM int8 com sua biblioteca ONNX conforme a fase 4 em pasta local. Do repositório de modelos `cross-encoder/mmarco-mMiniLMv2-L12-H384-v1`, revisão `1427fd652930e4ba29e8149678df786c240d8825`, copie `onnx/model_quint8_avx2.onnx` como `model.onnx` e `tokenizer.json` para outra pasta. O script confere os dois SHA-256 antes de carregar o reordenador.

Na raiz, com o ambiente ativo e as duas variáveis apontando às respectivas pastas, execute

```bash
(cd core && cargo build --release --locked --offline --features vetores --bin cemv --example candidatos)
python -I evals/reordenacao.py core/target/release/cemv "$MINILM" "$REORDENADOR"
```

O ensaio usa bases descartáveis e requer os pacotes Rust já em cache. Nenhum modelo acompanha o repositório.
