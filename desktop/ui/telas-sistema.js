'use strict';
/* Insights, Saúde e Ajustes. */
TELAS.insights = async () => {
  const d = await ch('insights');
  const lado = (x) => { const c = card(h('span', { class: 'cap meta' }, `${dataBr(x.data)} · ${x.componente || 'sem componente'}`), h('span', { class: 'forte' }, x.titulo), meta(x.trecho), acoes(botao('Abrir', () => abrirNota(x.nota)))); c.style.flex = '1 1 240px'; return c; };
  const resolver = async (antiga, nova) => {
    const v = await formulario('Uma substitui a outra', [{ id: 'motivo', rotulo: 'Por que mudou' }], 'Registrar', `"${nova.titulo}" passa a valer no lugar de "${antiga.titulo}". Pode ser desfeito em Saúde.`);
    if (!v) return;
    await ch('versao', { acao: 'substituir', antiga: antiga.nota, nova: nova.nota, motivo: v.motivo, sim: true });
    avisar('Substituição registrada.', 'ok'); grafoFundo(); await desenhar();
  };
  const conflitos = painel('Contradições', d.conflitos.length ? 'Nada é escolhido sem você; a data não decide sozinha.' : `Nenhuma entre ${d.analisadas} decisões.`,
    d.conflitos.map((c) => h('div', { class: 'card alerta-crit' }, acoes(badge(c.nivel, c.nivel === 'possivel' ? 'warn' : 'crit'), meta(limpo(c.motivos.join('; ')))),
      h('div', { class: 'cols' }, lado(c.a), lado(c.b)),
      acoes(acao('A segunda substitui a primeira', () => resolver(c.a, c.b), 'primario'), acao('A primeira substitui a segunda', () => resolver(c.b, c.a))),
      meta('Se as duas convivem, declare componente: ou excecao-de: na nota.'))),
    d.legitimos.length ? card(sec('Diferenças legítimas', d.legitimos.length), d.legitimos.map((x) => linha({ titulo: `${x.a} × ${x.b}`, sub: x.motivo, cor: 'ok' }))) : null);
  const alvo = h('select', { class: 'sel', 'aria-label': 'Decisão ou spec' }, d.notas.map((n) => h('option', { value: n.rel }, n.titulo)));
  const em = h('input', { type: 'date', 'aria-label': 'Comparar com a data' });
  const resultado = h('div', { class: 'pilha' });
  const comparar = async () => {
    const r = await ch('linha', { rel: alvo.value, em: em.value });
    resultado.replaceChildren(
      r.em ? card(sec('Naquela data', dataBr(r.em)), meta(r.evidencia === 'insuficiente' ? 'Não há registro suficiente para afirmar o que valia.' : 'Valia: ' + (r.vigentes || []).map((x) => x.split('/').pop().replace(/\.md$/, '')).join(', '))) : '',
      card(sec(r.em ? 'Cadeia conhecida' : 'Como evoluiu'), r.cadeia.map((x) => linha({ titulo: x.nota.split('/').pop().replace(/\.md$/, ''), sub: `${dataBr(x.data)} · ${x.status || 'sem status'}${x.substitui.length ? ' · substitui outra' : ''}`,
        cor: x.vigente ? 'ok' : '', selo: x.vigente ? 'vigente' : 'anterior', corSelo: x.vigente ? 'ok' : '', onclick: () => abrirNota(x.nota) }))),
      r.eventos.length ? card(sec('Mudanças registradas'), r.eventos.map((e) => meta(`${dataBr(e.data)} · ${e.acao}${e.motivo ? ': ' + e.motivo : ''}`))) : '');
  };
  const tempo = painel('Linha do tempo', 'Compare o que vale hoje com o que valia numa data',
    d.notas.length ? [h('div', { class: 'acoes' }, alvo, em, acao('Ver', comparar, 'primario')), resultado] : meta('Sem decisões ou specs neste projeto.'));
  conflitos.style.flex = '1 1 520px'; tempo.style.flex = '1 1 360px';
  return h('div', { class: 'cols' }, conflitos, tempo);
};

TELAS.saude = async () => {
  const d = await ch('saude'), i = d.indice;
  const num = (t, v) => { const c = card(sec(t), h('span', { class: 'big num' }, v)); c.style.flex = '1'; return c; };
  const indice = painel('Índice', 'Reconstruível a partir das notas', i.fora ? meta('Este projeto está fora do índice.') : h('div', { class: 'cols' }, num('Notas', i.notas), num('Trechos', i.trechos), num('Vetores', i.vetores), num('Arquivo (todos)', `${(i.bytes / 1048576).toFixed(1)} MB`)),
    acoes(acao('Reindexar', async () => { const r = await ch('reindexar', { completo: true }); avisar(`Índice refeito: ${r.notas} notas em ${r.projetos} projetos.`, 'ok'); grafoFundo(); await desenhar(); }, 'primario')));
  const consolidar = async (a, b) => {
    const rel = (x) => x.replace(/^nota:/, '');
    const v = await formulario('Consolidar duplicatas', [{ id: 'principal', rotulo: 'Nota que fica como principal', tipo: 'escolha', opcoes: [rel(a), rel(b)] }, { id: 'motivo', rotulo: 'Motivo' }], 'Ver prévia', 'As originais são guardadas; a outra vira substituída.');
    if (!v) return;
    const outra = v.principal === rel(a) ? rel(b) : rel(a);
    const p = await ch('versao', { acao: 'consolidar', principal: v.principal, outra });
    const ok = await confirmar('Prévia da consolidação', [meta(`Fontes: ${p.principal} (principal) e ${p.redundante}`), card(sec('Será acrescentado à principal', p.acrescentado.length), h('pre', {}, p.acrescentado.join('\n\n') || 'Nada novo: só a marca de substituição.'))], 'Consolidar');
    if (!ok) return;
    await ch('versao', { acao: 'consolidar', principal: v.principal, outra, motivo: v.motivo, revisao: p.revisao, sim: true });
    avisar('Consolidado. Dá para desfazer no histórico.', 'ok'); grafoFundo(); await desenhar();
  };
  const dup = painel('Possíveis duplicatas', 'Similaridade de palavras; você decide', d.duplicatas.length ? d.duplicatas.map((x) => {
    const notas = x.origem.startsWith('nota:') && x.candidata.startsWith('nota:');
    return card(h('span', { class: 'forte' }, `${x.origem.replace(/^(nota|solucao):/, '')} ≈ ${x.candidata.replace(/^(nota|solucao):/, '')}`), meta(`${Math.round(x.similaridade * 100)}% das palavras em comum${x.texto_igual ? ' · texto igual' : ''}`),
      acoes(notas ? acao('Consolidar', () => consolidar(x.origem, x.candidata)) : meta('Envolve a biblioteca: confira em Soluções.')));
  }) : meta('Nenhuma duplicata provável.'));
  const velhos = painel('Pede revisão', 'Evidência local; revisar não é apagar', d.obsoletos.length ? d.obsoletos.map((x) => linha({ titulo: x.nota, sub: `${x.motivo}: ${x.detalhe}`, cor: 'warn', onclick: x.nota.endsWith('.md') ? () => abrirNota(x.nota) : null })) : meta('Nada a revisar.'));
  const hist = painel('Histórico de mudanças', 'Versões, substituições e consolidações', d.eventos.length ? d.eventos.slice().reverse().map((e) => h('div', { class: 'row' },
    h('div', { class: 'grow' }, h('span', { class: 'forte' }, `${e.acao}${e.motivo ? ': ' + e.motivo : ''}`), meta(dataBr(e.data))),
    e.arquivos && e.acao !== 'desfazer' ? acao('Desfazer', async () => {
      const p = await ch('versao', { acao: 'desfazer', id: e.id });
      if (await confirmar('Desfazer esta mudança?', meta('Voltam: ' + (p.notas.join(', ') || 'nenhuma nota')), 'Desfazer')) { await ch('versao', { acao: 'desfazer', id: e.id, sim: true }); avisar('Desfeito.', 'ok'); grafoFundo(); await desenhar(); }
    }) : null)) : meta('Nenhuma mudança registrada.'));
  indice.style.flex = '1 1 100%'; dup.style.flex = velhos.style.flex = hist.style.flex = '1 1 340px';
  return h('div', { class: 'cols' }, indice, dup, velhos, hist);
};

TELAS.ajustes = async () => {
  const d = await ch('ajustes');
  const info = (t, v, cor) => linha({ titulo: t, sub: v, cor: cor || false });
  const colunas = [
    painel('Privacidade', S.projeto, info('Outros projetos veem', VEEM[d.politica][0], VEEM[d.politica][1]), info('Sensibilidade do vault', d.sensibilidade), info('crossmem no manifesto', d.crossmem || 'não declarado'),
      acoes(acao('Mudar política', () => mudarPolitica(S.projeto), 'primario'))),
    painel('Busca por significado', 'Opcional e local; desligada até você instalar',
      info('Este programa', d.vetores_compilado ? 'compilado com suporte a vetores' : 'compilado sem suporte a vetores', d.vetores_compilado ? 'ok' : ''),
      info('Modelo', d.modelo || 'não instalado', d.modelo ? 'ok' : ''),
      meta('A busca por palavras funciona sempre. Para ligar a outra, compile com --features vetores e rode scripts/install-modelo.sh.')),
    painel('Assistentes', `Contrato ${d.contrato}`, meta('Claude Code e Codex leem a mesma memória pelo comando cemv, com as mesmas regras de privacidade.'),
      h('pre', {}, 'cemv assistente claude contexto "sua pergunta"\ncemv assistente codex linha decisao'), meta('Esta janela não verifica nem instala plugins.')),
    painel('Backup e recuperação', 'Os vaults são arquivos Markdown: a fonte é você quem guarda',
      info('Vault deste projeto', d.vault), info('Índice (pode ser refeito)', d.banco),
      meta('Cópia dos vaults: scripts/backup.sh no repositório do CEMV. Recuperar o índice: Saúde › Reindexar. Esta janela não agenda nem restaura cópias.')),
    painel('Sobre', `CEMV ${d.versao}`, meta('Ctrl K abre os comandos. Alt 1 a 9 trocam de área. Alt ← volta.'), meta('Nada é enviado para fora da máquina.'), acoes(botao('Refazer as boas-vindas', () => ir('boasvindas')))),
  ];
  for (const c of colunas) c.style.flex = '1 1 380px';
  return h('div', { class: 'cols' }, colunas);
};

/* Regras para todos os projetos: a mesma lista do `cemv regras`; gravar sempre passa por confirmação com o texto */
TELAS.regras = async () => {
  const d = await ch('regras');
  const gravar = async (acao, texto, novo, titulo, botaoOk) => {
    if (!(await confirmar(titulo, h('div', { class: 'pilha' }, h('p', {}, acao === 'trocar' ? novo : texto),
      meta('Vale para todos os projetos, atuais e futuros. Grava em: ' + d.destinos.map((x) => x.assistente).join(' e ') + '.')), botaoOk))) return false;
    await ch('regras_acao', { acao, texto, novo, sim: true });
    avisar('Regras atualizadas. Vale a partir da próxima sessão do assistente.', 'ok');
    await desenhar();
    return true;
  };
  const campo = h('textarea', { rows: 3, maxlength: 500, 'aria-label': 'Nova regra', placeholder: 'Ex.: rode os testes antes de propor um commit.' });
  let editando = null;
  const salvar = botao('Adicionar regra', async () => {
    const t = campo.value.replace(/\s+/g, ' ').trim();
    if (!t) return campo.focus();
    try { await (editando ? gravar('trocar', editando, t, 'Trocar a regra?', 'Trocar') : gravar('adicionar', t, '', 'Adicionar a regra?', 'Adicionar')); } catch (e) { falhou(e); }
  }, 'primario');
  const fora = d.destinos.filter((x) => x.situacao !== 'em dia');
  const minhas = painel('Regras para todos os projetos', d.regras.length === 1 ? '1 ativa' : `${d.regras.length} ativas`,
    card(sec('Nova regra'), campo, acoes(salvar)),
    d.regras.length ? d.regras.map((r) => card(h('p', {}, r), acoes(
      botao('Editar', () => { editando = r; campo.value = r; salvar.textContent = 'Salvar alteração'; campo.focus(); }),
      botao('Remover', () => gravar('remover', r, '', 'Remover a regra?', 'Remover').catch(falhou), 'perigo'))))
      : vazio('Nenhuma regra ainda. Escreva uma acima ou aproveite uma dos seus projetos.'),
    card(sec('Onde são aplicadas'), d.destinos.map((x) => linha({ titulo: x.assistente, sub: x.situacao, cor: false })),
      fora.length ? acoes(botao('Sincronizar', () => gravar('sincronizar', d.regras.join(' · '), '', 'Copiar as regras para os assistentes?', 'Sincronizar').catch(falhou))) : null));
  const cand = d.candidatas.candidatas;
  const sugestoes = painel('Já escritas nos seus projetos', `${d.candidatas.total} encontradas, só de projetos que abrem o conteúdo`,
    cand.length ? cand.map((c) => card(h('p', {}, c.texto), meta(c.projetos.join(', ')),
      acoes(botao('Aplicar a todos', () => gravar('adicionar', c.texto, '', 'Aplicar a todos os projetos?', 'Aplicar').catch(falhou)))))
      : vazio('Nada novo para sugerir.'));
  return h('div', { class: 'cols' }, minhas, sugestoes);
};
