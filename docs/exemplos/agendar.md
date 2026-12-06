# Agendar a auditoria e a revisão semanal

Nada aqui é instalado pelo plugin: copie à mão se quiser. Os dois comandos só leem e só propõem; nenhum grava nota, memória ou quadro.

```bash
X="$HOME/.local/share/secondbrain/bin/xmem.py"
python3 -I "$X" auto semanal app-loja        # avisos (fato velho, spec parada, revisão vencida) + "feito" que o git confirma
python3 -I "$X" auto avisos app-loja --json  # só os avisos, para integrar
python3 -I "$HOME/.local/share/secondbrain/bin/check_vault.py" ~/dev/app-loja/AppLojaSecondBrain   # auditoria mecânica
```

## systemd (usuário, sem sudo)

`~/.config/systemd/user/secondbrain-semanal.service`:

```ini
[Unit]
Description=Revisão semanal do SecondBrain (só leitura)

[Service]
Type=oneshot
ExecStart=/bin/sh -c 'python3 -I %h/.local/share/secondbrain/bin/xmem.py auto semanal app-loja > %h/.local/share/secondbrain/semanal-app-loja.txt'
```

`~/.config/systemd/user/secondbrain-semanal.timer`:

```ini
[Unit]
Description=Revisão semanal do SecondBrain

[Timer]
OnCalendar=Mon 09:00
Persistent=true

[Install]
WantedBy=timers.target
```

Ative com `systemctl --user enable --now secondbrain-semanal.timer`; o relatório fica no arquivo de texto e o `/context` da segunda-feira pode lê-lo.

## cron

```cron
0 9 * * 1  python3 -I $HOME/.local/share/secondbrain/bin/xmem.py auto semanal app-loja > $HOME/.local/share/secondbrain/semanal-app-loja.txt 2>&1
```

## O que nunca é automatizado

Gravar memória, mudar status por passo manual, rodar comando de verificação novo ou alterado, apagar ou substituir nota, commitar ou publicar. Para fechar o que o git confirma, quem roda é você: `xmem.py reconcile app-loja --aplicar A --sim`.
