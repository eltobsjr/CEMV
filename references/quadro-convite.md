# Quadro por convite

Com `quadro: manual` no manifesto (o padrão de vault novo), nada entra no quadro sem o sim do dono. As caixas `- [ ]` das notas e os critérios das specs continuam onde estão (os critérios aparecem na tela e no comando de Specs); o quadro mostra só os cartões do `quadro.md`.

1. **Ao entrar no projeto, uma vez:** mostre onde paramos (Agora) e para onde vamos (Próximo passo) e as candidatas de `xmem.py board propose <projeto>` (até 5: Próximo passo e Bloqueios do ESTADO e caixas abertas dos últimos 14 dias que ainda não estão no quadro, nem descartadas). Termine com **uma** pergunta: colocar todas, escolher ou nenhuma. Não repita a pergunta na mesma sessão.
2. **Pedido com várias coisas novas:** trabalhe e, no fim, uma única pergunta ("coloco estas N no quadro?"), nunca uma por mensagem.
3. **No /cemv-devtrack:** a pergunta em lote que já existe.
4. **`board add` só depois de um sim explícito**, com os títulos que o dono aceitou. "Nenhuma" é resposta válida: não insista.

`quadro: derivado` (ou sem a chave) mantém o comportamento antigo: caixas e critérios viram cartões. `quadro: off` deixa o quadro vazio e a interface sem a página do quadro para o projeto. O `quadro: false` antigo continua como antes (mostra o derivado e não grava).
