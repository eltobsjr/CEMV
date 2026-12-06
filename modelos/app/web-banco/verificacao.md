# Comandos de verificação — web com banco

| O quê | Comando | Observação |
|---|---|---|
| testes | `npm test` | com Vitest ou Jest; em Python, `python3 -m pytest -q` |
| tipos | `npx tsc --noEmit` | |
| lint | `npx eslint .` | |
| integração com banco | `npm run test:integracao` | só contra banco descartável (contêiner ou esquema de teste) |

Migração, seed, deploy e qualquer comando contra banco real alteram estado: nunca rodam sozinhos, nem com aprovação guardada.
