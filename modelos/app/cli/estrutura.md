# Estrutura sugerida — CLI ({{projeto}})

Padrão para Python. Em Go ou Rust, a mesma divisão: entrada fina, núcleo testável.

```
{{projeto}}/
├── src/{{pacote}}/
│   ├── __main__.py          ← só lê argumentos e chama o núcleo
│   ├── nucleo.py            ← a lógica (funções puras quando possível)
│   └── saida.py             ← formatação (texto e --json)
├── tests/                   ← tests/test_nucleo.py para src/{{pacote}}/nucleo.py
└── pyproject.toml           ← [project.scripts] {{projeto}} = "{{pacote}}.__main__:main"
```

Regra: código de saída 0 = sucesso, 1 = achado/erro esperado, 2 = uso errado. `--json` para quem integra.
