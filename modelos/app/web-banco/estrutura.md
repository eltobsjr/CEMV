# Estrutura sugerida — web com banco ({{projeto}})

Padrão para TypeScript (Node) com Postgres. Em Python (Django/FastAPI) a ideia é a mesma: `app/`, `tests/`, `migrations/`.

```
{{projeto}}/
├── src/
│   ├── rotas/               ← HTTP: valida a entrada e chama o domínio
│   ├── dominio/             ← regras puras (o que mais se testa)
│   └── banco/               ← consultas e repositórios
├── migrations/              ← uma por mudança de esquema; nunca editar uma já aplicada
├── tests/                   ← unidade (domínio) e integração (rotas + banco de teste)
└── .env.example             ← só nomes das variáveis; o .env real nunca vai para o git
```

Regra: o teste de integração usa um banco descartável, nunca o de produção.
