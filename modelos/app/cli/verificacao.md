# Comandos de verificação — CLI

| O quê | Comando | Observação |
|---|---|---|
| testes | `python3 -m pytest -q` | sem pytest: `python3 -m unittest discover -s tests` |
| lint | `ruff check .` | |
| o binário responde | `python3 -m {{pacote}} --help` | prova que a entrada carrega |

`pip install`, publicar no PyPI e gravar fora da pasta do projeto alteram estado: só com o sim de quem aprova.
