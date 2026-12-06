#!/usr/bin/env bash
# Cria, no workspace vazio do caso, um vault mínimo e fictício para a skill achar.
set -eu
v="app-loja/AppLojaSecondBrain"
mkdir -p "$v/devtrack" "$v/decisions"
cat > "$v/_secondbrain.md" <<'MANIFESTO'
---
schema: 2
sensibilidade: normal
backup: true
modulos: [devtrack, decisoes]
papeis:
  devtrack: devtrack/
  decisoes: decisions/
  estado: ESTADO.md
---

# Manifesto
MANIFESTO
printf -- '---\ntipo: estado\natualizado: 2026-01-01\n---\n\n# Estado\n\n## Agora\nTela de login em ajuste.\n' > "$v/ESTADO.md"
printf -- '---\ntipo: devtrack\ndata: 2026-01-01\n---\n\n# 2026-01-01 — Início\n\n## O que foi feito\n\nProjeto criado.\n' > "$v/devtrack/2026-01-01 - Início.md"
