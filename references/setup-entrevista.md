# Setup: modos, entrevista por tipo e modelos

## Modos

- **Rápido** (padrão): `detectar.py` responde stack, testes e verificação; pergunte só as perguntas fixas e as de estrutura do Passo 2. Uma spec inicial e o README só se o usuário quiser.
- **Completo**: as perguntas fixas, as de estrutura e a entrevista do tipo de projeto abaixo. Gera a spec inicial, o esqueleto de teste e os documentos que o usuário marcar.

Uma pergunta por vez, sempre com o valor detectado pré-preenchido. Resposta vaga continua vaga: vira `[NEEDS CLARIFICATION: ...]`, nunca um chute.

## Entrevista por tipo (modo completo)

| Tipo | Perguntas |
|---|---|
| `mobile` | Plataformas (Android, iOS, ambas)? Há aparelho ou emulador no CI (senão o teste de integração é passo manual)? Funciona sem rede? Onde ficam os dados do usuário (local, nuvem)? |
| `web-banco` | Qual banco e como é a migração? Há banco descartável para teste (contêiner, esquema de teste)? Quem autentica? O que nunca pode ir para o log (dado pessoal, segredo)? |
| `cli` | Quem chama (pessoa, script, CI)? Precisa de `--json`? Quais códigos de saída? Grava fora da pasta do projeto? |
| qualquer | Design system? Issue tracker (se equipe)? Tem specs formais (HUs, RFCs, PRDs) ou tarefas soltas? |
| outro | Como se prova que funciona hoje (o comando que o time roda antes de entregar)? |

**Monorepo** (`tipo_sugerido: monorepo`, com `tipos` e `subprojetos`): faça a entrevista de cada tipo da lista e proponha um comando de verificação por subprojeto (`cd <pasta> && ...`); os marcados `pesado` (Maven, Gradle) não entram como verificação padrão sem o usuário pedir.

Para todos: **qual comando prova que está pronto?** Proponha a `verificacao_sugerida` do `detectar.py`; o usuário confirma ou corrige. Ela vira a coluna Verificação da spec inicial e só roda depois de aprovada (`xmem.py spec aprovar`).

## Modelos (`modelos/` do plugin)

```bash
M="${SB:-$HOME/.local/share/secondbrain/bin}/modelos.py"
python3 -I "$M" listar                                     # app/{mobile,web-banco,cli}/{estrutura,spec-inicial,teste,verificacao}, doc/{readme,...}
echo '{"projeto": "...", "funcionalidade": "...", "criterio_1": "..."}' | python3 -I "$M" preencher app/cli/spec-inicial --respostas - --destino "{vault}/{features}/001 - Nome.md" --vault "{vault}"
```

- Passe **só as respostas** (JSON); o script preenche. Chave sem resposta vira `[NEEDS CLARIFICATION: chave]`.
- O script **nunca sobrescreve** (sai com 1 se o destino existe). Para atualizar, mostre a diferença e edite com o sim do usuário.
- Se o vault tem `templates/{papel}.md`, ele vence o modelo do plugin (`--vault`).
- Documentos (`doc/*`) levam `fonte-de-verdade:` (de onde o fato vem) e `conferido-em:` (data da última conferência). `modelos.py conferir --documentos <pasta>` acusa o que falta.
