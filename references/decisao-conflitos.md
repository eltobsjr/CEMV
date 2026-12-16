# Campos para detectar contradições

Opcionais no frontmatter da decisão:

```yaml
componente: api            # parte do sistema; omitir se vale para o projeto todo
escolhas:                  # só o que ficou fixado, com valor claro
  banco: sqlite
excecao-de: "[[001 - Título]]"   # exceção de contexto, não contradição
```

Depois de gravar, rode `"${SB:-$HOME/.local/share/cemv/bin}/cemv" contradicoes`. Mostre os pares apontados e deixe o usuário decidir: `substitui`, `componente`, `excecao-de` ou `contradiz`. Se o comando não existir no binário instalado, siga sem ele.
