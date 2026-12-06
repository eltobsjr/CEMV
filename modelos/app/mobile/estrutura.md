# Estrutura sugerida — app mobile ({{projeto}})

Padrão para Flutter (Dart). Em React Native, troque `lib/` por `src/` e `test/` por `__tests__/`.

```
{{projeto}}/
├── lib/
│   ├── main.dart            ← só inicialização
│   ├── telas/               ← uma pasta por tela (widget + estado)
│   ├── dominio/             ← regras puras, sem Flutter (o que mais se testa)
│   └── dados/               ← API, banco local, cache
├── test/                    ← espelha lib/: lib/dominio/x.dart -> test/dominio/x_test.dart
└── integration_test/        ← fluxos de ponta a ponta no aparelho ou emulador
```

Regra: lógica em `dominio/` (testável sem aparelho); a tela só mostra o estado.
