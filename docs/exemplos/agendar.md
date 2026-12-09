# Agendar a auditoria e a revisão semanal

Nada aqui é instalado pelo plugin: copie à mão se quiser. Os dois comandos só leem e só propõem; nenhum grava nota, memória ou quadro.

```bash
X="$HOME/.local/share/cemv/bin/cemv"
"$X" auto semanal app-loja        # avisos (fato velho, spec parada, revisão vencida) + "feito" que o git confirma
"$X" auto avisos app-loja --json  # só os avisos, para integrar
"$X" check ~/dev/app-loja/AppLojaSecondBrain   # auditoria mecânica
```

## systemd (usuário, sem sudo)

`~/.config/systemd/user/cemv-semanal.service`:

```ini
[Unit]
Description=Revisão semanal do CEMV (só leitura)

[Service]
Type=oneshot
ExecStart=/bin/sh -c '%h/.local/share/cemv/bin/cemv auto semanal app-loja > %h/.local/share/cemv/semanal-app-loja.txt'
```

`~/.config/systemd/user/cemv-semanal.timer`:

```ini
[Unit]
Description=Revisão semanal do CEMV

[Timer]
OnCalendar=Mon 09:00
Persistent=true

[Install]
WantedBy=timers.target
```

Ative com `systemctl --user enable --now cemv-semanal.timer`; o relatório fica no arquivo de texto e o `/cemv-context` da segunda-feira pode lê-lo.

## cron

```cron
0 9 * * 1  $HOME/.local/share/cemv/bin/cemv auto semanal app-loja > $HOME/.local/share/cemv/semanal-app-loja.txt 2>&1
```

## O que nunca é automatizado

Gravar memória, mudar status por passo manual, rodar comando de verificação novo ou alterado, apagar ou substituir nota, commitar ou publicar. Para fechar o que o git confirma, quem roda é você: `cemv reconcile app-loja --aplicar A --sim`.
