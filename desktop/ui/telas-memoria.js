'use strict';
/* Specs e testes, Biblioteca, Notas e Grafo. */
const SIT = { provado: 'ok', reconferir: 'warn', 'sem-prova': 'warn', manual: 'accent', pendente: '', 'em-progresso': 'accent', descartado: '' };

async function rodarSpec(rel, ca, saida) {
  let r = await ch('spec_rodar', { rel, ca });
  if (r.confirmar) {
    const guarda = r.confirmar.every((x) => x.pode_guardar);
    const escolha = await dialogo('Rodar estes comandos?', [
      meta('Vêm da coluna Verificação da spec e rodam com o seu usuário nesta pasta:'), h('pre', {}, r.pasta),
      r.confirmar.map((x) => card(sec(x.ca), h('pre', {}, x.comando), meta(x.motivo))),
      guarda ? null : meta('Há comando que altera estado, ou o vault é versionado: o sim vale só para esta vez.'),
    ], [{ t: 'Cancelar', v: null }, guarda ? { t: 'Aprovar e rodar', v: 'guardar' } : null, { t: 'Rodar só desta vez', v: 'vez', cls: 'primario' }].filter(Boolean), { largo: true });
    if (!escolha) return;
    saida.replaceChildren(card(sec('Rodando'), meta('Aguarde o fim do comando…')));
    r = await ch('spec_rodar', { rel, ca, comandos: r.confirmar.map((x) => x.comando), guardar: escolha === 'guardar' });
    if (r.confirmar) throw 'a spec mudou: confira os comandos de novo';
  }
  const res = r.resultados.filter((x) => x.ca);
  avisar(res.map((x) => `${x.ca}: ${x.resultado}`).join(' · ') || 'Nada a rodar.', res.every((x) => x.resultado === 'passou') ? 'ok' : 'crit');
  S.params = { rel, log: r.log };
  await desenhar();
}

TELAS.specs = async (params) => {
  const d = await ch('specs');
  if (!d.specs.length) return painel('Specs e testes', S.projeto, vazio('Nenhuma spec com tabela de critérios na pasta de features.'), meta('Crie uma com /cemv-feature no assistente.'));
  const spec = d.specs.find((s) => s.rel === params.rel) || d.specs[0];
  const saida = h('div', { class: 'pilha' }, params.log && params.log.length ? card(sec('Saída da última execução'), h('pre', {}, params.log.join('\n'))) : null);
  const lista = painel('Specs', `${d.specs.length} em ${S.projeto}`, d.specs.map((s) => {
    const r = s.resumo, total = s.criterios.length;
    return linha({ titulo: `${s.numero ? String(s.numero).padStart(3, '0') + ' · ' : ''}${s.titulo}`, sub: `${r.provado} de ${total} provados${r.reconferir ? ` · ${r.reconferir} a reconferir` : ''}`,
      cor: r.reconferir ? 'warn' : r.provado === total ? 'ok' : '', atual: s === spec, onclick: () => ir('specs', { rel: s.rel }) });
  }));
  lista.style.flex = '0 0 300px';
  const criterio = (c) => {
    const p = c.prova, hist = (p && p.historico) || [];
    return h('div', { class: 'card' },
      h('div', { class: 'row', style: { padding: '0' } }, h('div', { class: 'grow' }, h('span', { class: 'forte' }, `${c.ca} · ${limpo(c.criterio)}`),
        meta(c.tipo === 'comando' ? 'verificação por comando' : 'passo manual: ' + limpo(c.verificacao))), c.tdd ? badge('TDD', 'accent') : null, badge(c.situacao, SIT[c.situacao])),
      c.comando ? h('pre', {}, c.comando) : null,
      c.mudaram.length ? meta('Mudou depois da prova: ' + c.mudaram.join(', ')) : null,
      c.motivo ? meta(c.motivo) : null,
      p && p.resultado ? meta(`Última execução: ${p.resultado} em ${dataBr(String(p.data))}${p.commit ? ' · commit ' + p.commit : ''}${p.revisao ? ' · revisão ' + String(p.revisao).slice(0, 8) : ''}`) : meta('Ainda não executado.'),
      hist.length ? h('details', {}, h('summary', { class: 'meta' }, `Histórico da prova (${hist.length})`), hist.slice().reverse().map((x) => linha({ titulo: x.resultado, sub: `${dataBr(String(x.data))}${x.commit ? ' · ' + x.commit : ''}`, cor: x.resultado === 'passou' ? 'ok' : 'crit' }))) : null,
      acoes(c.comando ? acao('Rodar', () => rodarSpec(spec.rel, c.ca, saida), 'primario') : null,
        c.situacao === 'provado' ? acao('Registrar aprendizado', async () => {
          const v = await formulario('Aprendizado com prova', [{ id: 'texto', rotulo: 'O que aprendeu', tipo: 'longo' }], 'Gravar', 'Fica ligado a este critério, à revisão e ao commit provados.');
          if (v && v.texto.trim()) { await ch('aprendizado', { rel: spec.rel, ca: c.ca, texto: v.texto.replace(/\s+/g, ' '), sim: true }); avisar('Aprendizado registrado.', 'ok'); }
        }) : null));
  };
  const detalhe = painel(spec.titulo, spec.rel,
    acoes(acao('Rodar todos', () => rodarSpec(spec.rel, null, saida), 'primario'), botao('Consultar precedentes', () => preventiva(spec.titulo)), botao('Abrir a spec', () => abrirNota(spec.rel))),
    saida, spec.criterios.map(criterio));
  detalhe.style.flex = '1';
  return h('div', { class: 'duas' }, lista, detalhe);
};

/* Biblioteca de soluções: privadas por padrão, nada roda sozinho */
const ESTADOS = { registrada: '', validada: 'ok', reutilizada: 'ok', padronizada: 'accent' };
async function solucaoAcao(acaoNome, alvo, campos, confirmo) {
  const r = await ch('solucao', { acao: acaoNome, alvo, campos, confirmo, sim: true });
  avisar('Gravado na biblioteca local.', 'ok');
  await ir('biblioteca', { id: r.id || alvo });
  await desenhar();
}
async function registrarSolucao() {
  const v = await formulario('Registrar solução', [['titulo', 'Título'], ['sintoma', 'Sintoma', 'longo'], ['causa', 'Causa', 'longo'], ['correcao', 'Correção', 'longo'], ['restricoes', 'Restrições'],
    ['stack', 'Stack'], ['versao', 'Versão'], ['condicao', 'Pré-condição'], ['descartada', 'O que não funcionou (opcional)'], ['motivo', 'Por que não funcionou (se preencheu acima)']]
    .map(([id, rotulo, tipo]) => ({ id, rotulo, tipo })), 'Registrar', 'Fica privada neste projeto até você compartilhar.');
  if (v) await solucaoAcao('registrar', null, v);
}
TELAS.biblioteca = async (params) => {
  const todas = (await ch('solucoes')).solucoes;
  const atual = todas.find((s) => s.id === params.id) || todas[0];
  const itens = h('div', { class: 'pilha', style: { gap: '0' } });
  const pintar = (q) => {
    const v = todas.filter((s) => [s.titulo, s.sintoma, s.resumo, s.stack].join(' ').toLowerCase().includes(q.toLowerCase()));
    itens.replaceChildren(...v.map((s) => linha({ titulo: s.titulo, sub: s.acesso === 'local' ? 'deste projeto' : s.acesso === 'titulo' ? 'outro projeto · só o título' : 'outro projeto',
      cor: s.falha_pendente || s.alerta ? 'warn' : ESTADOS[s.estado], selo: s.estado, corSelo: ESTADOS[s.estado], atual: s === atual, onclick: () => ir('biblioteca', { id: s.id }) })));
    if (!v.length) itens.append(vazio(todas.length ? 'Nada com esse texto.' : 'Biblioteca vazia.'));
  };
  pintar('');
  const lista = painel('Biblioteca de soluções', 'Privadas por padrão', h('input', { type: 'search', placeholder: 'Buscar', 'aria-label': 'Buscar solução', oninput: (e) => pintar(e.target.value) }),
    botao('Registrar solução', () => registrarSolucao().catch(falhou), 'primario'), itens);
  lista.style.flex = '0 0 340px';
  if (!atual) return h('div', { class: 'duas' }, lista);
  const s = atual, local = s.acesso === 'local';
  const bloco = (t, x, cls) => x ? h('div', { class: 'card ' + (cls || '') }, sec(t), h('p', {}, x)) : null;
  const botoes = [];
  if (local) {
    botoes.push(acao('Validar', async () => { const v = await formulario('Validar solução', [{ id: 'evidencia', rotulo: 'Evidência de que funcionou', tipo: 'longo' }], 'Validar'); if (v) await solucaoAcao('validar', s.id, v); }, 'primario'),
      acao('Compartilhar', async () => {
        const v = await formulario('Compartilhar', [{ id: 'escopo', rotulo: 'O que os outros veem', tipo: 'escolha', opcoes: [['privado', 'Nada (privada)'], ['titulo', 'Só o título'], ['resumo', 'Resumo (exige validação)']], valor: s.escopo },
          { id: 'resumo', rotulo: 'Resumo autorizado (só para "Resumo")', tipo: 'longo', valor: s.resumo || '' }], 'Revisar');
        if (!v) return;
        const campos = { escopo: v.escopo, resumo: v.escopo === 'resumo' ? v.resumo : '' };
        if (v.escopo === 'privado' || await confirmar('Confirmar o que sai deste projeto', [meta(s.titulo), h('pre', {}, campos.resumo || '(somente o título)')], 'Compartilhar')) await solucaoAcao('compartilhar', s.id, campos, v.escopo !== 'privado');
      }));
    if (s.estado === 'reutilizada') botoes.push(acao('Padronizar', async () => { const v = await formulario('Tornar padrão', [{ id: 'revisao', rotulo: 'Revisão humana', tipo: 'longo' }], 'Aprovar'); if (v) await solucaoAcao('padronizar', s.id, v, true); }));
  } else if (s.acesso === 'resumo') {
    botoes.push(acao('Registrar resultado aqui', async () => {
      const v = await formulario('Resultado neste projeto', [{ id: 'resultado', rotulo: 'Resultado', tipo: 'escolha', opcoes: ['sucesso', 'falha'] }, { id: 'evidencia', rotulo: 'Evidência', tipo: 'longo' },
        { id: 'motivo', rotulo: 'Motivo da falha (só se falhou)' }, { id: 'stack', rotulo: 'Stack daqui', valor: s.stack }, { id: 'versao', rotulo: 'Versão daqui', valor: s.versao }, { id: 'condicao', rotulo: 'Pré-condição atendida', valor: s.condicao },
        { id: 'compartilhar', rotulo: 'A origem pode ver?', tipo: 'escolha', opcoes: [['nao', 'Não, fica aqui'], ['sim', 'Sim, compartilhar o resultado']] }], 'Registrar');
      if (!v) return;
      const { compartilhar, ...campos } = v;
      await solucaoAcao('aplicar', s.id, Object.assign(campos, { 'revisao-id': s.revisao_id }), compartilhar === 'sim');
    }, 'primario'));
  }
  if (local) botoes.push(acao('Histórico', async () => {
    const r = await ch('solucao', { acao: 'historico', alvo: s.id });
    await dialogo('Aplicações registradas', r.length ? r.map((e) => linha({ titulo: e.resultado, sub: `${dataBr(e.data)} · ${e.evidencia}${e.motivo ? ' · ' + e.motivo : ''}`, cor: e.resultado === 'sucesso' ? 'ok' : 'crit' })) : meta('Nenhuma aplicação ainda.'), [{ t: 'Fechar', v: true }]);
  }));
  botoes.push(botao('Usar como precedente', () => preventiva(s.titulo)));
  const detalhe = painel(s.titulo, s.acesso === 'local' ? `Deste projeto · ${s.escopo === 'privado' ? 'privada' : 'compartilhada: ' + s.escopo}` : 'De outro projeto',
    acoes(badge(s.estado || 'título', ESTADOS[s.estado]), s.compatibilidade ? badge(s.compatibilidade, s.compatibilidade === 'compativel' ? 'ok' : 'warn') : null, s.stack ? badge(`${s.stack} ${s.versao}`) : null),
    s.alerta ? h('div', { class: 'card alerta-warn' }, sec('Atenção'), h('p', {}, s.alerta)) : null,
    s.acesso === 'titulo' ? card(meta('O projeto de origem liberou só o título.')) : [bloco('Resumo autorizado', s.resumo), bloco('Sintoma', s.sintoma), bloco('Causa', s.causa), bloco('Correção', s.correcao), bloco('Restrições', s.restricoes),
      bloco('Não funcionou', s.descartada ? `${s.descartada}: ${s.motivo}` : null, 'alerta-crit'), bloco('Pré-condição', s.condicao), bloco('Evidência da validação', s.evidencia)],
    meta('Nada daqui é executado nem copiado para o projeto automaticamente.'), acoes(botoes));
  detalhe.style.flex = '1';
  return h('div', { class: 'duas' }, lista, detalhe);
};

/* Notas */
const PASTAS = [['', 'Raiz do vault'], 'decisions', 'features', 'devtrack', 'learnings'];
async function novaNota() {
  const v = await formulario('Nova nota', [{ id: 'titulo', rotulo: 'Título' }, { id: 'pasta', rotulo: 'Pasta', tipo: 'escolha', opcoes: PASTAS }], 'Criar');
  if (!v || !v.titulo.trim()) return;
  const r = await ch('nota_nova', v);
  grafoFundo();
  await ir('notas', { rel: r.rel, editar: true });
}
TELAS.notas = async (params) => {
  const notas = (await ch('notas')).notas;
  if (params.nova) { params.nova = false; setTimeout(() => novaNota().catch(falhou)); }
  const rel = params.rel || (notas[0] && notas[0].rel);
  const n = rel ? await ch('nota', { rel }) : null;
  const itens = h('div', { class: 'pilha', style: { gap: '0' } });
  const item = (x) => linha({ titulo: x.titulo, sub: `${x.tipo} · ${dataBr(x.data)}`, cor: false, atual: x.rel === rel, onclick: () => ir('notas', { rel: x.rel }) });
  const pintar = (v) => { itens.replaceChildren(...v.map(item)); if (!v.length) itens.append(vazio('Nenhuma nota.')); };
  pintar(notas);
  let espera, pedido = 0;
  const busca = h('input', { type: 'search', placeholder: 'Buscar no texto', 'aria-label': 'Buscar nas notas', oninput: () => {
    clearTimeout(espera);
    espera = setTimeout(async () => { const meu = ++pedido; try { const r = await ch('notas', { q: busca.value }); if (meu === pedido) pintar(r.notas); } catch (e) { falhou(e); } }, 200);
  } });
  const lista = painel('Notas', `${notas.length} em ${S.projeto}`, busca, botao('Nova nota', () => novaNota().catch(falhou), 'primario'), itens);
  lista.style.flex = '0 0 280px';
  if (!n) return h('div', { class: 'duas' }, lista);
  const resolver = (alvo) => {
    const nome = alvo.split('/').pop().replace(/\.md$/, '').toLowerCase();
    const x = notas.find((y) => y.rel.split('/').pop().replace(/\.md$/, '').toLowerCase() === nome);
    if (x) ir('notas', { rel: x.rel }); else avisar('Ligação sem nota neste projeto: ' + alvo);
  };
  const artigo = h('article', { class: 'isl painel', style: { flex: '1', padding: '24px' } });
  let base = n.revisao, original = n.texto;
  const ler = () => {
    S.sujo = null;
    const topo = h('span', { class: 'cap meta' }, `${n.rel} · @${base.slice(0, 8)}`);
    if (n.somente_leitura) return artigo.replaceChildren(topo, h('div', { class: 'card alerta-warn' }, meta('Somente leitura. ' + n.motivo_leitura)), markdown(n.corpo, resolver));
    artigo.replaceChildren(topo, acoes(botao('Editar', editar, 'primario'),
      acao('Registrar versão', async () => {
        const v = await formulario('Registrar esta versão', [{ id: 'motivo', rotulo: 'Por que este marco' }, { id: 'evidencia', rotulo: 'Evidência (opcional)' }], 'Registrar');
        if (v) { await ch('versao', { acao: 'registrar', nota: n.rel, ...v, sim: true }); avisar('Versão guardada.', 'ok'); await desenhar(); }
      }),
      n.meta.some((m) => m[0] === 'tipo' && m[1] === 'decisao') ? acao('Substituída por…', async () => {
        const outras = notas.filter((x) => x.tipo === 'decisao' && x.rel !== n.rel).map((x) => [x.rel, x.titulo]);
        if (!outras.length) return avisar('Não há outra decisão.');
        const v = await formulario('Esta decisão foi substituída', [{ id: 'nova', rotulo: 'Pela decisão', tipo: 'escolha', opcoes: outras }, { id: 'motivo', rotulo: 'Motivo' }], 'Substituir', 'As duas notas ganham a marca. A mudança pode ser desfeita em Saúde.');
        if (v) { await ch('versao', { acao: 'substituir', antiga: n.rel, ...v, sim: true }); avisar('Substituição registrada.', 'ok'); grafoFundo(); await desenhar(); }
      }) : null), markdown(n.corpo, resolver));
  };
  function editar() {
    const area = h('textarea', { class: 'editor', 'aria-label': 'Texto da nota', spellcheck: 'false' });
    area.value = original;
    S.sujo = () => area.value !== original;
    const salvar = async () => {
      const r = await ch('nota_salvar', { rel: n.rel, texto: area.value, base });
      if (r.conflito) {
        const x = await dialogo('A nota mudou no disco', [meta('Outro programa gravou depois que você abriu. Nada foi sobrescrito.'), card(sec('Versão do disco'), h('pre', {}, r.atual.slice(0, 1500)))],
          [{ t: 'Continuar editando', v: null }, { t: 'Copiar meu texto', v: 'copiar' }, { t: 'Ficar com a do disco', v: 'disco', cls: 'perigo' }]);
        if (x === 'copiar') await navigator.clipboard.writeText(area.value).then(() => avisar('Seu texto está na área de transferência.', 'ok'), () => { area.select(); avisar('Selecionei o texto: copie com Ctrl C.'); });
        if (x === 'disco') { S.sujo = null; await desenhar(); }
        return;
      }
      base = r.revisao; original = area.value;
      avisar('Nota salva.', 'ok');
      grafoFundo(); await desenhar();
    };
    area.addEventListener('keydown', (e) => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') { e.preventDefault(); salvar().catch(falhou); } });
    artigo.replaceChildren(h('span', { class: 'cap meta' }, `${n.rel} · editando · Ctrl S salva`), acoes(acao('Salvar', salvar, 'primario'), botao('Cancelar', async () => { if (await podeSair()) ler(); })), area);
    area.focus();
  }
  if (params.editar && !n.somente_leitura) { params.editar = false; editar(); } else ler();
  const ligacoes = painel('Ligações', null,
    card(sec('Cita', n.cita.length), n.cita.length ? n.cita.map((x) => linha({ titulo: x.titulo, sub: x.rel ? x.tipo : 'sem nota neste projeto', cor: false, onclick: x.rel ? () => ir('notas', { rel: x.rel }) : null })) : meta('Nenhuma.')),
    card(sec('Citada por', n.citada_por.length), n.citada_por.length ? n.citada_por.map((x) => linha({ titulo: x.titulo, sub: x.tipo, cor: false, onclick: () => ir('notas', { rel: x.rel }) })) : meta('Nenhuma.')),
    n.meta.length ? card(sec('Propriedades'), n.meta.map(([k, v]) => meta(`${k}: ${v}`))) : null,
    n.historico.length ? card(sec('Revisões'), n.historico.slice().reverse().map((e) => meta(`${dataBr(e.data)} · ${e.acao}${e.motivo ? ': ' + e.motivo : ''}`))) : null);
  ligacoes.style.flex = '0 0 260px';
  return h('div', { class: 'duas' }, lista, artigo, ligacoes);
};

/* Grafo: o fundo vira a tela; a lista ao lado é o caminho por teclado */
const F = { ocultos: new Set(), sugeridas: true, todos: false, mapa: true, linhas: false };
const TIPOS = { decisao: '◆', feature: '■' };
const escolhaGrafo = () => h('div', { class: 'acoes', role: 'group', 'aria-label': 'O que mostrar' },
  [[true, 'Mapa de projetos'], [false, 'Notas']].map(([v, t]) => botao(t, async () => { F.mapa = v; if (!v) await grafoFundo(F.todos); await desenhar(); }, F.mapa === v ? 'primario' : '', { 'aria-pressed': String(F.mapa === v) })));

/* Mapa: um nó por projeto; a espessura da linha é quantas ligações entre notas os dois têm */
async function telaMapa() {
  const vez = S.vez, d = await ch('mapa');
  if (vez !== S.vez) return h('div');
  const maior = Math.max(1, ...d.pares.map((p) => p.total)), n = (q, um, muitos) => `${q} ${q === 1 ? um : muitos}`;
  // com muitos projetos tudo se liga a tudo: de saída, só as três mais fortes de cada um
  const fortes = new Set(d.projetos.flatMap((x) => d.pares.filter((p) => p.a === x.nome || p.b === x.nome).sort((a, b) => b.total - a.total).slice(0, 3)));
  const carregar = () => G.carregar({ mapa: true,
    nos: d.projetos.map((p) => ({ id: p.nome, titulo: p.nome, projeto: p.nome, tipo: 'projeto', restrito: p.fechado, notas: p.notas, raio: 6 + Math.sqrt(p.notas) * 0.9 })),
    arestas: d.pares.filter((p) => F.linhas || fortes.has(p)).map((p) => ({ a: p.a, b: p.b, largura: 1 + 7 * Math.sqrt(p.total / maior), par: p })) }, S.projeto);
  carregar();
  const detalhe = h('div', { class: 'isl painel', style: { flex: '0 1 340px', display: 'none', maxHeight: '100%', overflow: 'auto' } });
  const rotulo = (p) => ({ titulo: `${p.a} ↔ ${p.b}`, sub: n(p.total, 'ligação', 'ligações') + (p.declaradas ? ` · ${n(p.declaradas, 'declarada', 'declaradas')}` : ''), cor: false, onclick: () => G.escolherPar(p) });
  const abrir = (x) => linha({ titulo: x.titulo, sub: x.projeto, cor: false, onclick: () => abrirFonte(`${x.projeto}:${x.rel}`) });
  G.ouvir((no, par) => {
    detalhe.style.display = no || par ? '' : 'none';
    if (par) detalhe.replaceChildren(sec('Ligação', n(par.total, 'par de notas', 'pares de notas')), h('p', { class: 'ttl' }, `${par.a} ↔ ${par.b}`),
      meta(par.declaradas ? 'Declaradas primeiro; o resto é sugestão por semelhança de texto.' : 'Sugestões por semelhança de texto; nenhuma foi declarada.'),
      acoes(botao('Fechar', () => G.escolherPar(null))),
      ...par.exemplos.map((x) => card(abrir(x.de), abrir(x.para))));
    else if (no) {
      const meus = d.pares.filter((p) => p.a === no.id || p.b === no.id).sort((a, b) => b.total - a.total);
      detalhe.replaceChildren(sec('Projeto', n(no.notas, 'nota', 'notas')), h('p', { class: 'ttl' }, no.titulo),
        meta(no.restrito ? 'Este vault não abre o conteúdo para outros, por isso as ligações dele não aparecem daqui.' : n(meus.length, 'projeto ligado', 'projetos ligados')),
        acoes(botao('Abrir projeto', () => trocarProjeto(no.id, 'inicio'), 'primario'), botao('Fechar', () => G.escolher(null))),
        ...meus.map((p) => linha(rotulo(p))));
    }
  });
  const controles = painel('Grafo', `${n(d.projetos.length, 'projeto', 'projetos')} · vistos de ${S.projeto}`, escolhaGrafo(),
    acoes(botao('+', () => G.zoom(1.3), '', { 'aria-label': 'Aproximar' }), botao('−', () => G.zoom(1 / 1.3), '', { 'aria-label': 'Afastar' }), botao('Enquadrar', () => G.enquadrar())),
    meta('Linha mais grossa: mais notas parecidas ou ligadas. Clique num projeto ou numa linha.'),
    h('label', { class: 'row' }, h('input', { type: 'checkbox', checked: F.linhas, onchange: (e) => { F.linhas = e.target.checked; G.escolher(null); carregar(); } }),
      h('span', { class: 'grow' }, `Mostrar todas as ligações (${d.pares.length})`)),
    card(sec('Ligações mais fortes'), d.pares.length ? [...d.pares].sort((a, b) => b.total - a.total).slice(0, 12).map((p) => linha(rotulo(p))) : vazio('Nenhuma ligação entre projetos visível daqui.')));
  Object.assign(controles.style, { flex: '0 1 300px', maxHeight: '100%', overflow: 'auto' });
  return h('div', { class: 'cols', style: { justifyContent: 'space-between', height: '100%', flexWrap: 'nowrap' } }, controles, detalhe);
}

TELAS.grafo = async () => {
  if (F.mapa) return telaMapa();
  if (F.todos) await grafoFundo(true);
  else if (!G.nos.length || G.mapa) await grafoFundo(false);
  G.filtrar(F.ocultos, F.sugeridas);
  const detalhe = h('div', { class: 'isl painel', style: { flex: '0 1 320px', display: 'none' } });
  const mostrar = (n) => {
    detalhe.style.display = n ? '' : 'none';
    if (!n) return;
    const viz = G.vizinhos(n);
    detalhe.replaceChildren(sec('Selecionado', n.restrito ? 'restrito' : n.tipo), h('p', { class: 'ttl' }, n.titulo), meta(`${n.projeto} · ${viz.length} ligações`),
      acoes(n.restrito ? meta('O projeto dono libera só o título.') : botao('Abrir nota', () => (n.projeto === S.projeto ? abrirNota(n.rel) : abrirFonte(`${n.projeto}:${n.rel}`)), 'primario'), botao('Fechar', () => G.escolher(null))),
      ...viz.slice(0, 30).map((v) => linha({ titulo: v.no.titulo, sub: `${v.sugerida ? 'sugerida' : 'declarada'} · ${v.tipo}${v.no.projeto !== S.projeto ? ' · ' + v.no.projeto : ''}`, cor: false, onclick: () => G.escolher(v.no) })));
  };
  G.ouvir(mostrar);
  const contagem = {};
  for (const n of G.nos) contagem[n.tipo] = (contagem[n.tipo] || 0) + 1;
  const achados = h('div', { class: 'pilha', style: { gap: '0' } });
  const procurar = (q) => achados.replaceChildren(...G.nos.filter((n) => q ? n.titulo.toLowerCase().includes(q.toLowerCase()) : n.g > 1).sort((a, b) => b.g - a.g).slice(0, 8)
    .map((n) => linha({ titulo: n.titulo, sub: n.projeto === S.projeto ? n.tipo : n.projeto, cor: false, onclick: () => G.escolher(n) })));
  procurar('');
  const marca = (rotulo, marcado, mudar) => h('label', { class: 'row' }, h('input', { type: 'checkbox', checked: marcado, onchange: (e) => mudar(e.target.checked) }), h('span', { class: 'grow' }, rotulo));
  const controles = painel('Grafo', `${G.nos.length} nós · ${F.todos ? 'todos os projetos autorizados' : S.projeto}`, escolhaGrafo(),
    marca('Ligações com outros projetos', F.todos, async (v) => { F.todos = v; if (!v) await grafoFundo(false); await desenhar(); }),
    marca('Ligações sugeridas (tracejadas)', F.sugeridas, (v) => { F.sugeridas = v; G.filtrar(F.ocultos, v); }),
    card(sec('Tipos'), Object.entries(contagem).sort().map(([t, q]) => marca(`${TIPOS[t] || '●'} ${t} (${q})`, !F.ocultos.has(t), (v) => { v ? F.ocultos.delete(t) : F.ocultos.add(t); G.filtrar(F.ocultos, F.sugeridas); }))),
    acoes(botao('+', () => G.zoom(1.3), '', { 'aria-label': 'Aproximar' }), botao('−', () => G.zoom(1 / 1.3), '', { 'aria-label': 'Afastar' }), botao('Enquadrar', () => G.enquadrar())),
    h('input', { type: 'search', placeholder: 'Achar um nó', 'aria-label': 'Achar um nó', oninput: (e) => procurar(e.target.value) }), achados,
    meta('Arraste um nó: os vizinhos acompanham. Roda do mouse aproxima.'));
  Object.assign(controles.style, { flex: '0 1 300px', maxHeight: '100%', overflow: 'auto' });
  detalhe.style.maxHeight = '100%'; detalhe.style.overflow = 'auto';
  return h('div', { class: 'cols', style: { justifyContent: 'space-between', height: '100%', flexWrap: 'nowrap' } }, controles, detalhe);
};
TELAS.grafo.vazado = true;
TELAS.grafo.veu = '0';
