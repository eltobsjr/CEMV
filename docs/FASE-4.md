# Fase 4 · RAG híbrido local

Busca por significado opcional, local e desligada por padrão. Sem o modelo, o `cemv` se comporta como antes.

## Ativar

```bash
(cd core && cargo build --release --features vetores)      # ou, no app: cd app/src-tauri && cargo build --release --features vetores
CEMV_BIN="$PWD/core/target/release/cemv" bash scripts/install-tools.sh
bash scripts/install-modelo.sh                             # ~140 MB em ~/.local/share/cemv/modelo, só Linux x86_64
cemv index                                                 # adianta os vetores
```

Depois do download a busca não usa a rede. Para desativar, remova a pasta do modelo. `CEMV_MODELO` aponta para outra pasta; `CEMV_ONNXRUNTIME`, para outra biblioteca.

## Como funciona

1. A busca por palavras (TF-IDF e FTS5) roda primeiro. Se o primeiro resultado tem pelo menos 60% das palavras da pergunta, acabou: o modelo nem é carregado.
2. Senão, o modelo carrega, gera os vetores que faltam (um por seção) e compara a pergunta com os trechos que o leitor pode ver. O filtro de autorização vem antes da comparação.
3. As duas listas são fundidas por RRF. Achado só por significado conta como evidência a partir da similaridade `evidencia` do `modelo.json`.
4. Os vetores ficam na tabela `vetores` do índice e um gatilho os apaga junto com o trecho. Quando uma nota muda, os vetores dela são refeitos; trocar o modelo ou a revisão refaz todos.

O hook de sessão e a busca de soluções continuam só por palavras.

## `cemv contexto`

`cemv contexto <pergunta> [--orcamento N] [--limit K] [--project P] [--tambem Q] [--json]`

Entrega os trechos com referência `projeto:nota#seção @revisão` dentro de um orçamento (padrão: 1500 tokens, estimados em 4 caracteres cada), diz se a evidência é suficiente, lista relações de um salto no grafo e explica o que ficou de fora (substituída ou arquivada, relevância baixa, orçamento). De nota restrita de outro projeto sai só o título. Funciona com ou sem modelo.

## Medições

100 casos sintéticos de `evals/referencia.py` e 30 de validação (`evals/validacao.txt`), separados em commit antes de medir qualquer modelo. Os limiares foram ajustados só nos 100.

| 100 casos | Sem vetores | Com vetores |
|---|---:|---:|
| Aprovados | 76 | 92 |
| Termos exatos | 20/20 | 20/20 |
| Paráfrases | 2/25 | 17/25 |
| Perguntas sem resposta | 9/10 | 10/10 |
| Isolamento | 15/15 | 15/15 |
| MRR | 0,684 | 0,865 |

| Validação | Sem vetores | Com vetores |
|---|---:|---:|
| Paráfrases no top 3 | 3/20 | 17/20 |
| Perguntas sem resposta | 10/10 | 10/10 |

Custo num corpus sintético de 500 notas e 1000 trechos, numa máquina de 12 núcleos (varia com o hardware):

| Operação | Tempo | Pico de memória |
|---|---:|---:|
| Busca resolvida por palavras | 0,04 s | 13 MB |
| Busca que precisa do modelo | 0,71 s | 504 MB |
| Gerar os 1000 vetores | 8 s | 504 MB |
| `index` depois de mudar uma nota | 0,87 s | 504 MB |

O índice foi de 2,8 MB para 4,8 MB.

## Escolhas

- **Modelo:** `paraphrase-multilingual-MiniLM-L12-v2` em int8 (Apache-2.0, 118 MB). Com os E5 as similaridades de perguntas com e sem resposta se sobrepõem: no int8 os limiares testados não recuperaram a abstenção, e o fp32 (470 MB) chegou a 93/100, mas ficou atrás na validação (16/20, MRR 0,57 contra 0,75).
- **Sem `sqlite-vec`:** em 5 mil e 50 mil vetores de 384 dimensões, a soma em Rust sobre um BLOB levou 3 e 28 ms; o `sqlite-vec`, de 2,5 a 35 ms com os mesmos resultados. Não paga uma extensão em C a mais.
- **Desligado por padrão:** a qualidade melhora sem degradar termos exatos nem privacidade, mas a busca que usa o modelo passa do orçamento de recursos da linha de base (cerca de 14 ms e 11 MB). Ligar é escolha de quem instala.

## Limites

- Cada comando é um processo novo e paga a carga do modelo quando precisa dele. Manter um processo residente resolveria, e não foi feito.
- Reordenação com um segundo modelo não foi medida. O ganho possível no top 3 é limitado à diferença entre hit@5 e hit@3: 3 casos nos 100 e 2 nos 20 de validação.
- Os casos são curtos e sintéticos. Antes de confiar nos limiares, meça com perguntas suas: `cemv eval --local <arquivo>`.
- Uma paráfrase distante ainda escapa, e uma nota com 60% das palavras mas sobre outro assunto impede o modelo de entrar.
- Nota restrita de outro projeto continua achável só por palavras do título, não por significado.
- `cemv contexto` prioriza evidência atual excluindo o que está substituído ou arquivado; não usa os sinais de `cemv obsoletos`.
