# Manifesto do vault — `_secondbrain.md`

Fica na raiz do vault. Markdown com frontmatter YAML: abre no Obsidian e pode ser editado à mão. Toda chave é opcional; o que faltar usa o padrão de `references/vault-resolve.md`.

```markdown
---
schema: 2
# perfil: completo         # opcional. essencial | estruturado | completo. Omitir preserva o legado.
versionado: false          # true = vault vai para o git (ex.: monorepo com vault dentro)
sensibilidade: normal      # normal | alta (alta = startup/institucional: nunca versionar, atenção no backup)
crossmem: completo         # completo | titulos | nenhum: o que OUTROS projetos veem na busca cruzada (padrão: titulos se sensibilidade alta)
backup: true               # false = este vault fica fora do backup para HD externo (scripts/backup.sh)
hooks: false               # true = ativa os hooks opcionais do plugin neste projeto
quadro: manual             # manual = só entra no quadro o que o dono aceitar (board add); derivado = caixas e critérios viram cartões (padrão sem a chave); off = sem quadro
tdd-hook: false            # true = ao editar um arquivo, avisa quais critérios e testes ele afeta (só avisa, nunca roda teste)
repos:                     # repositórios git do projeto, relativos à pasta ao lado do vault
  - codigo ativo           # ativo = entra na conciliação (cemv reconcile)
  - referencias/antigo referencia   # só se consulta quando o usuário pedir
diataxis: false            # true = usa tipo-doc e o aviso no /cemv-audit
modulos: [devtrack, decisoes, features, rfcs, prioridade, estado]
papeis:                    # papel -> caminho real dentro do vault
  devtrack: devtrack/
  decisoes: decisions/
  features: features/      # pode ser HUs/ ou docs/hu/
  rfcs: rfcs/
  prioridade: prioridade/atual.md
  estado: ESTADO.md
  indice: INDEX.md         # mapa gerado por `cemv build-index` (não editar à mão)
  analise: analise/        # relatórios do /cemv-analyze
extras:                    # pastas próprias do projeto (respeitadas, nunca "desorganização")
  - { path: requisitos/, descricao: "Requisitos, casos de uso, rastreabilidade" }
  - { path: entregas/,   descricao: "O que saiu para terceiros" }
nomes:                     # convenção de nome por papel
  decisoes: "NNN - Título"
  devtrack: "AAAA-MM-DD - Título"
campos-extra:              # frontmatter próprio do projeto; sempre preservado
  features: [fase, uc, us, rf]
criado: AAAA-MM-DD
migrado-de: legado         # presente só em vaults adaptados
---

# {Projeto} — Manifesto do vault

Mapa humano do vault: o que cada pasta guarda e por quê. Edite livremente; as skills leem o frontmatter acima.
```

## Mudar a estrutura depois

Edite o frontmatter à mão, ou rode `/cemv-setup --estrutura`. Renomear uma pasta? Troque o caminho em `papeis`/`extras` — nada mais precisa mudar. Quer um módulo novo? Adicione em `modulos` e em `papeis`.
