'use strict';
/* Início, Perguntar, Projetos e Quadro. */
const abrirNota = (rel) => ir('notas', { rel });

/* fonte citada: do projeto ativo abre em Notas; de outro, leitura quando a política deixa */
async function abrirFonte(ref) {
  const i = ref.indexOf(':'), nome = ref.slice(0, i), rel = ref.slice(i + 1).split('#')[0].replace(/(\.md)?$/, '.md');
  try {
    if (nome === S.projeto) return await abrirNota(rel);
    const n = await ch('fonte', { ref });
    await dialogo(`${n.projeto} · ${n.rel}`, [meta('Somente leitura: nota de outro projeto.'), markdown(n.corpo)], [{ t: 'Fechar', v: true, cls: 'primario' }], { largo: true });
  } catch (e) { falhou(e); }
}

/* risco preventivo: precedentes, padrões e alertas antes de começar */
async function preventiva(temaInicial) {
  const v = await formulario('Antes de começar', [{ id: 'tema', rotulo: 'O que você vai fazer', valor: temaInicial || '' },
    { id: 'risco', rotulo: 'Risco', tipo: 'escolha', opcoes: ['baixo', 'medio', 'alto'] }, { id: 'tarefa', rotulo: 'Tamanho', tipo: 'escolha', opcoes: ['ajuste', 'feature', 'arquitetura'], valor: 'feature' },
    { id: 'stack', rotulo: 'Stack (opcional)' }, { id: 'versao', rotulo: 'Versão (opcional)' }, { id: 'condicao', rotulo: 'Pré-condição (opcional)' }], 'Verificar');
  if (!v || !v.tema.trim()) return;
  try {
    const r = await ch('prevenir', v);
    await dialogo('Riscos e precedentes: ' + r.tema, [
      meta(`Tamanho ${r.tamanho}: ${r.prova}.`),
      card(sec('Precedentes', r.precedentes.length), r.precedentes.length ? r.precedentes.map((p) => linha({ titulo: p.titulo, sub: p.resumo || (p.restrito ? 'só o título é visível' : `${p.stack || ''} ${p.versao || ''}`),
        cor: p.compatibilidade === 'compativel' ? 'ok' : 'warn', selo: p.compatibilidade, onclick: () => { document.querySelector('#camadas .fundo').fechar(null); ir('biblioteca', { id: p.id }); } })) : meta('Nenhum precedente para este tema.')),
      r.alertas.length ? h('div', { class: 'card alerta-warn' }, sec('Alertas'), r.alertas.map((a) => h('span', {}, typeof a === 'string' ? a : a.historico || `${a.id}: compatibilidade ${a.compatibilidade}`))) : null,
      r.historico_local.length ? card(sec('Já registrado neste projeto'), r.historico_local.map((d) => h('span', { class: 'meta' }, `${d.tipo}: ${d.texto || d.motivo || d.tema}`))) : null,
    ], [{ t: 'Fechar', v: true, cls: 'primario' }], { largo: true });
  } catch (e) { falhou(e); }
}

/* retomar num terminal: o prompt vem do estado, o agente é escolhido na hora */
async function retomar(nome) {
  try {
    const r = await api('retomar', { projeto: nome });
    if (!r.agentes.length || !r.terminal) {
      return void (await dialogo('Retomar ' + nome, [meta(r.terminal ? 'Não achei Claude Code, Codex nem OpenCode nesta máquina.' : 'Não achei um terminal conhecido.'), h('pre', {}, r.prompt)], [{ t: 'Fechar', v: true }]));
    }
    const salvo = localStorage.getItem('agente');
    const agente = h('select', { class: 'sel', 'aria-label': 'Agente' }, r.agentes.map(([id, n]) => h('option', { value: id, selected: id === salvo }, n)));
    const texto = h('textarea', { class: 'editor', rows: 9, 'aria-label': 'Prompt de retomada', style: { minHeight: '180px', flex: 'none' } });
    texto.value = r.prompt;
    const ok = await dialogo('Retomar ' + nome, [
      meta(r.origem === 'estado' ? 'Prompt gravado no encerramento da última sessão. Pode ajustar antes de abrir.' : 'Ainda sem prompt de retomada: este foi montado pelo próximo passo. O /cemv-devtrack grava um ao encerrar a sessão.'),
      h('label', { class: 'campo' }, h('span', { class: 'sec' }, 'Agente'), agente), texto, meta(`Abre no ${r.terminal}, na pasta ${r.pasta}`),
    ], [{ t: 'Cancelar', v: false }, { t: 'Abrir terminal', v: true, cls: 'primario' }], { largo: true });
    if (!ok) return;
    await api('retomar', { projeto: nome, agente: agente.value, prompt: texto.value, sim: true });
    localStorage.setItem('agente', agente.value);
    avisar('Terminal aberto.', 'ok');
  } catch (e) { falhou(e); }
}

TELAS.inicio = async () => {
  const d = await ch('inicio');
  const p = d.painel, e = d.estado, alvo = { Specs: 'specs', Quadro: 'quadro', Notas: 'notas' }[d.agora.pagina] || 'notas';
  const pend = p ? [...p.quadro.fazendo.map((t) => [t, 'fazendo', 'accent']), ...p.quadro.bloqueado.map((t) => [t, 'bloqueado', 'crit']), ...p.quadro.prontos.map((x) => [x.titulo, 'a fazer', ''])] : [];
  const esquerda = painel('Onde você parou', `${S.projeto} · estado de ${dataBr(e.atualizado)}${e.rascunho ? ' (rascunho)' : ''}`,
    card(sec('Próxima ação'), h('p', { class: 'ttl' }, limpo(d.agora.texto)), e.agora ? meta(limpo(e.agora)) : null,
      acoes(botao('Retomar no terminal', () => retomar(S.projeto), 'primario'), botao('Abrir ' + d.agora.pagina, () => ir(alvo, alvo === 'notas' ? { rel: 'ESTADO.md' } : null)), botao('Ver riscos', () => preventiva(limpo(d.agora.texto).slice(0, 80))), botao('Perguntar', () => ir('perguntar')))),
    p ? card(sec('Pendências', p.quadro.colunas['a-fazer'] + p.quadro.colunas.fazendo + p.quadro.colunas.bloqueado),
      pend.length ? pend.map(([t, s, c]) => linha({ titulo: limpo(t), sub: s, cor: c, onclick: () => ir('quadro') })) : meta('Nada pendente no quadro.')) : null,
    p ? card(sec('Specs'), acoes(badge(`${p.specs.provado} provado${p.specs.provado === 1 ? '' : 's'}`, 'ok'), badge(`${p.specs.pendente} pendente${p.specs.pendente === 1 ? '' : 's'}`), p.specs.reconferir ? badge(`${p.specs.reconferir} a reconferir`, 'warn') : null),
      meta(`${p.git.branch ? `git ${p.git.branch} · ${p.git.alterados} arquivo(s) alterado(s)` : 'sem git'}${p.devtrack.titulo ? ` · último log: ${p.devtrack.titulo} (${dataBr(p.devtrack.data)})` : ''}`)) : null,
    d.indexado ? null : h('div', { class: 'card alerta-warn' }, meta('Este projeto está fora do índice (crossmem: nenhum): quadro, busca e grafo ficam desligados para ele. Notas, specs e estado continuam aqui.')));
  const direita = h('div', { class: 'pilha', style: { flex: '0 1 380px' } },
    painel('Antes de mexer', d.alertas.length ? `${d.alertas.length} ponto(s) de atenção` : 'Nada pede atenção agora',
      d.alertas.map((a) => h('div', { class: 'card ' + (a.tipo === 'contradicao' || a.tipo === 'risco' ? 'alerta-crit' : 'alerta-warn') }, h('span', { class: 'forte' }, a.titulo), meta(a.detalhe || ''),
        acoes(botao('Ver', () => ir(a.tela, a.id ? { id: a.id } : a.rel ? { rel: a.rel } : null))))),
      d.alertas.length ? null : meta('Sem critério a reconferir, decisão em conflito ou falha conhecida.')),
    painel('Últimas decisões', null, d.decisoes.length ? d.decisoes.map((n) => linha({ titulo: n.titulo, sub: `${dataBr(n.data)} · ${n.status || 'sem status'}`, cor: 'accent', onclick: () => abrirNota(n.rel) })) : meta('Nenhuma decisão registrada.')),
    painel('Projetos', null, S.projetos.filter((x) => x.nome !== S.projeto).slice(0, 4).map((x) => linha({ titulo: x.nome, sub: limpo(x.proximo) || x.perfil, onclick: () => trocarProjeto(x.nome, 'inicio') }))));
  esquerda.style.flex = '0 1 440px';
  return h('div', { class: 'cols', style: { justifyContent: 'space-between' } }, esquerda, direita);
};
TELAS.inicio.vazado = true;
TELAS.inicio.veu = '.2';

const LIGACAO = { links_to: 'citada na nota', related: 'assunto parecido', supersedes: 'substitui', implements: 'implementa', fixes: 'corrige' };
let ultimaPergunta = null;
TELAS.perguntar = async () => {
  if (ultimaPergunta && ultimaPergunta.projeto !== S.projeto) ultimaPergunta = null;
  const campo = h('input', { type: 'search', 'aria-label': 'Pergunta', placeholder: 'Como resolvi a cobrança duplicada?', value: ultimaPergunta ? ultimaPergunta.q : '', style: { flex: '1', fontSize: '15px' } });
  const orc = h('select', { class: 'sel', 'aria-label': 'Orçamento de tokens' }, [800, 1500, 3000, 6000].map((n) => h('option', { value: n, selected: n === (ultimaPergunta ? ultimaPergunta.n : 1500) }, `${n} tokens`)));
  const saida = h('div', { class: 'pilha', 'aria-live': 'polite' });
  const pintar = (r) => {
    saida.replaceChildren(
      card(sec('Material encontrado', `${r.tokens} de ${r.orcamento} tokens`),
        acoes(badge(r.evidencia === 'suficiente' ? 'evidência suficiente' : 'evidência insuficiente', r.evidencia === 'suficiente' ? 'ok' : 'warn'), badge(r.semantica ? 'palavras + significado' : 'busca por palavras'), badge('local')),
        meta(r.trechos.length ? 'São trechos das suas notas, não uma resposta gerada. Abra a fonte para conferir.' : 'Nada com relevância suficiente. Tente outras palavras ou registre o que descobrir.'),
        r.indexado ? null : meta('Este projeto está fora do índice: só aparecem fontes de outros projetos.')),
      ...r.trechos.map((t) => h('div', { class: 'card' },
        h('div', { class: 'row', style: { padding: '0' } }, h('div', { class: 'grow' }, h('span', { class: 'forte' }, t.titulo), meta(`${t.ref}${t.revisao ? ' @' + t.revisao : ''}${t.data ? ' · ' + dataBr(t.data) : ''}`)),
          t.restrito ? badge('só o título', 'warn') : botao('Abrir fonte', () => abrirFonte(t.ref))),
        t.texto ? h('p', {}, t.texto, t.cortado ? ' …' : '') : meta('O outro projeto só libera o título.'))),
      r.relacionadas.length ? card(sec('Ligadas a essas fontes'), r.relacionadas.map((x) => linha({ titulo: x.titulo || x.ref, sub: LIGACAO[x.ligacao] || x.ligacao, onclick: x.restrito ? null : () => abrirFonte(x.ref) }))) : '',
      r.omitidos.length ? card(sec('Ficou de fora', r.omitidos.length), r.omitidos.slice(0, 12).map((x) => linha({ titulo: x.ref, sub: x.motivo, cor: '' }))) : '');
  };
  const perguntar = async () => {
    const q = campo.value.trim();
    if (!q) return campo.focus();
    saida.replaceChildren(h('div', { class: 'esqueleto' }));
    try {
      const r = await ch('perguntar', { pergunta: q, orcamento: Number(orc.value) });
      ultimaPergunta = { projeto: S.projeto, q, n: Number(orc.value), r };
      pintar(r);
    } catch (e) { saida.replaceChildren(); falhou(e); }
  };
  campo.addEventListener('keydown', (e) => { if (e.key === 'Enter') perguntar(); });
  if (ultimaPergunta) pintar(ultimaPergunta.r);
  setTimeout(() => campo.focus());
  const p = painel('Pergunte à memória', 'Busca local nas notas que este projeto pode ver. Nada sai da máquina.', h('div', { class: 'acoes' }, campo, orc, botao('Buscar', perguntar, 'primario')), saida);
  Object.assign(p.style, { maxWidth: '920px', margin: '0 auto' });
  return p;
};

const VEEM = { completo: ['tudo', 'ok'], titulos: ['só títulos', 'warn'], nenhum: ['nada', 'crit'] };

async function mudarPolitica(nome) {
  const atual = S.projetos.find((p) => p.nome === nome);
  const v = await formulario(`O que outros projetos veem de ${nome}`, [{ id: 'crossmem', rotulo: 'Política', tipo: 'escolha', valor: atual.crossmem || 'nenhum',
    opcoes: [['completo', 'Conteúdo completo'], ['titulos', 'Só os títulos'], ['nenhum', 'Nada (fora do índice)']] }], 'Ver prévia',
    'Vault de sensibilidade média ou alta nunca entrega o conteúdo, mesmo com a opção "completo".');
  if (!v) return;
  const p = await ch('politica', { projeto: nome, crossmem: v.crossmem });
  if (!(await confirmar('Aplicar nova política?', [meta(`Hoje: outros veem ${VEEM[p.antes][0]}. Depois: ${VEEM[p.depois][0]}.`), meta('O manifesto ganha cópia de segurança e o índice é refeito na hora.')], 'Aplicar'))) return;
  await ch('politica', { projeto: nome, crossmem: v.crossmem, sim: true });
  avisar('Política aplicada e índice atualizado.', 'ok');
  await carregarProjetos(); grafoFundo(); await desenhar();
}

async function mudarPerfil(nome) {
  const atual = S.projetos.find((p) => p.nome === nome);
  const v = await formulario(`Perfil de ${nome}`, [{ id: 'definir', rotulo: 'Perfil', tipo: 'escolha', opcoes: ['essencial', 'estruturado', 'completo'], valor: atual.perfil === 'legado' ? 'essencial' : atual.perfil },
    { id: 'ativar', rotulo: 'Criar também a pasta de um papel (opcional)', tipo: 'escolha', opcoes: ['', 'decisoes', 'features', 'devtrack', 'aprendizados', 'rfcs', 'contratos', 'evidencias', 'postmortems', 'releases'] }], 'Ver prévia');
  if (!v) return;
  const r = await ch('perfil', { projeto: nome, definir: v.definir, ativar: v.ativar });
  const corpo = [meta(`Atual: ${r.atual || 'legado'} · escolhido: ${r.perfil} · sugerido: ${r.sugerido} (${r.motivos.join(', ')})`), meta(r.aviso),
    card(sec('Arquivos e pastas que mudam', r.alteracoes.length), r.alteracoes.length ? h('pre', {}, r.alteracoes.join('\n')) : meta('Nenhuma mudança.')),
    r.sob_demanda.length ? card(sec('Criadas só quando usadas'), meta(r.sob_demanda.join(', '))) : null];
  if (!r.alteracoes.length) return void (await dialogo('Prévia do perfil', corpo, [{ t: 'Fechar', v: true }]));
  if (!(await confirmar('Prévia do perfil', corpo, 'Aplicar'))) return;
  await ch('perfil', { projeto: nome, definir: v.definir, ativar: v.ativar, sim: true });
  avisar('Perfil aplicado. Documentos existentes foram preservados.', 'ok');
  await carregarProjetos(); await desenhar();
}

function previaMigracao(v) {
  return dialogo('Prévia de migração', [meta(v.vault), meta(`${v.notas} nota(s). Nada foi alterado: isto é só o plano.`),
    card(sec('O que aconteceria'), meta('1. Cópia completa do vault para fora dele. 2. Gravação apenas do _secondbrain.md abaixo. Nada é movido, renomeado ou apagado.')),
    card(sec('Manifesto proposto'), h('pre', {}, v.manifesto)),
    card(sec('Para aplicar, no terminal'), h('pre', {}, `cemv auto migrar "${v.vault}" --sim`))], [{ t: 'Fechar', v: true, cls: 'primario' }], { largo: true });
}

TELAS.projetos = async () => {
  const antigos = await ch('legados');
  const grade = h('div', { class: 'grade' }, S.projetos.map((p) => {
  const el = painel(null, null,
    h('div', { class: 'row', style: { padding: '0' } }, h('span', { class: 'dot ' + (p.nome === S.projeto ? 'accent' : '') }), h('h2', { class: 'ttl grow' }, p.nome), badge(p.perfil, 'accent')),
    meta(`${p.notas} notas · estado de ${dataBr(p.atualizado)}`),
    h('p', {}, limpo(p.proximo) || 'Sem próximo passo registrado.'),
    meta(p.pasta),
    card(sec('Outros projetos veem'), acoes(badge(VEEM[p.politica][0], VEEM[p.politica][1]), meta('sensibilidade ' + p.sensibilidade))),
    acoes(botao('Retomar', () => retomar(p.nome), 'primario'), botao('Abrir', () => trocarProjeto(p.nome, 'inicio')), botao('Notas', () => trocarProjeto(p.nome, 'notas')),
      acao('Perfil', () => mudarPerfil(p.nome)), acao('Privacidade', () => mudarPolitica(p.nome))));
  return el;
}));
  const novos = painel(null, null, await projetosSemCemv());
  if (!antigos.length) return h('div', { class: 'pilha' }, grade, novos);
  return h('div', { class: 'pilha' }, grade, novos, painel('Vaults sem manifesto', 'Ainda no formato antigo: fora do índice até migrar',
    antigos.map((v) => linha({ titulo: v.vault.split('/').pop(), sub: `${v.notas} nota(s) · ${v.vault}`, cor: 'warn', extra: botao('Prévia de migração', () => previaMigracao(v)) }))));
};

const Q = { visao: 'kanban', texto: '', prio: '', tipo: '' };
async function quadroAcao(mensagem) {
  let r = await ch('quadro_acao', { mensagem });
  if (r.confirmar) {
    if (!(await confirmar('Confirmar gravação', meta(r.confirmar), 'Gravar'))) return;
    r = await ch('quadro_acao', { mensagem, confirmo: true });
  }
  avisar(r.mensagem || 'Feito.', 'ok');
  await desenhar();
}
const origemDe = (k) => (k.origem && k.origem.nota) || '';
async function cartaoMenu(k, colunas) {
  const origem = origemDe(k);
  const escolha = await dialogo(limpo(k.titulo), [
    meta(`${colunas.find((c) => c[0] === k.status)[1]} · ${k.prioridade || 'sem prioridade'} · ${k.prazo ? 'prazo ' + dataBr(k.prazo) : 'sem prazo'} · ${k.idade_dias} dia(s)`),
    origem ? meta(`Origem: ${origem}, linha ${k.origem.linha}`) : meta('Cartão criado no quadro.'),
    k.evidencia ? card(sec('Evidência'), h('span', {}, k.evidencia)) : null,
  ], [origem ? { t: 'Abrir origem', v: 'origem' } : null, { t: 'Planejar', v: 'plan' }, { t: 'Prazo', v: 'prazo' }, { t: 'Mover', v: 'move', cls: 'primario' }].filter(Boolean));
  try {
    if (escolha === 'origem') return abrirNota(origem);
    if (escolha === 'move') {
      const v = await formulario('Mover cartão', [{ id: 'col', rotulo: 'Coluna', tipo: 'escolha', opcoes: colunas, valor: k.status },
        { id: 'prioridade', rotulo: 'Prioridade', tipo: 'escolha', opcoes: ['', 'P0', 'P1', 'P2', 'P3'], valor: k.prioridade }], 'Mover');
      if (v) await quadroAcao({ op: 'move', id: k.id, col: v.col, prioridade: v.prioridade });
    }
    if (escolha === 'plan') {
      const v = await formulario('Planejar', [{ id: 'semana', rotulo: 'Semana', tipo: 'escolha', opcoes: [['atual', 'Esta semana'], ['proxima', 'Próxima semana'], ['backlog', 'Backlog']] }], 'Planejar');
      if (v) await quadroAcao({ op: 'plan', id: k.id, semana: v.semana });
    }
    if (escolha === 'prazo') {
      const v = await formulario('Prazo', [{ id: 'prazo', rotulo: 'Data (vazio remove)', tipo: 'data', valor: k.prazo }], 'Salvar');
      if (v) await quadroAcao({ op: 'prazo', id: k.id, prazo: v.prazo });
    }
  } catch (e) { falhou(e); }
}

TELAS.quadro = async () => {
  const d = await ch('quadro');
  if (d.desligado) return painel('Quadro desligado', S.projeto, meta('O manifesto deste projeto desliga o quadro ou o deixa fora do índice.'));
  const colunas = d.colunas, corpo = h('div', { style: { flex: '1', minHeight: '0' } });
  const selo = (k) => [k.prioridade ? badge(k.prioridade, k.prioridade === 'P0' ? 'crit' : 'warn') : null,
    k.flag === 'atrasado' ? badge(k.flag_texto, 'crit') : k.flag && k.flag !== 'sem-prazo' ? badge(k.flag_texto, 'warn') : null,
    k.status === 'revisao' ? badge('reconferir', 'warn') : null, k.parado ? badge('parado') : null];
  const filtrados = () => d.cartoes.filter((k) => !k.oculto && (!Q.prio || k.prioridade === Q.prio) && (!Q.tipo || k.tipo === Q.tipo) && limpo(k.titulo).toLowerCase().includes(Q.texto.toLowerCase()));
  const cartao = (k) => h('button', { type: 'button', class: 'card', draggable: 'true', 'data-id': k.id, onclick: () => cartaoMenu(k, colunas),
    ondragstart: (e) => e.dataTransfer.setData('text/plain', k.id),
    onkeydown: async (e) => {
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      if (e.altKey) return;
      e.preventDefault();
      const i = colunas.findIndex((c) => c[0] === k.status) + (e.key === 'ArrowRight' ? 1 : -1);
      if (colunas[i]) await quadroAcao({ op: 'move', id: k.id, col: colunas[i][0] }).catch(falhou);
    } },
    h('span', { class: 'forte' }, limpo(k.titulo)), meta(`${k.tipo}${origemDe(k) ? ' · ' + origemDe(k).split('/').pop().replace(/\.md$/, '') : ''}`), h('span', { class: 'acoes' }, selo(k)));
  const itemLinha = (k) => linha({ titulo: limpo(k.titulo), sub: `${colunas.find((c) => c[0] === k.status)[1]} · ${k.prazo ? dataBr(k.prazo) : 'sem prazo'}`, cor: k.flag === 'atrasado' ? 'crit' : '', selo: k.prioridade, corSelo: 'warn', onclick: () => cartaoMenu(k, colunas) });
  const grupos = (lista) => h('div', { class: 'cols', style: { height: '100%', overflow: 'auto' } }, lista.map(([t, ks]) => { const p = painel(null, null, sec(t, ks.length), ks.length ? ks.map(itemLinha) : meta('Vazio.')); p.style.flex = '1 1 300px'; return p; }));
  const VISOES = {
    kanban: () => h('div', { class: 'kanban' }, colunas.map(([col, nome]) => {
      const ks = filtrados().filter((k) => k.status === col);
      const p = h('section', { class: 'isl painel' + (ks.length ? '' : ' sem'), 'aria-label': nome,
        ondragover: (e) => { e.preventDefault(); p.classList.add('alvo'); }, ondragleave: () => p.classList.remove('alvo'),
        ondrop: (e) => { e.preventDefault(); p.classList.remove('alvo'); const id = e.dataTransfer.getData('text/plain'); if (d.cartoes.some((k) => k.id === id && k.status !== col)) quadroAcao({ op: 'move', id, col }).catch(falhou); } },
        sec(nome, ks.length), ks.map(cartao));
      return p;
    })),
    agenda: () => grupos(d.janelas.map(([j, n]) => [n, filtrados().filter((k) => k.janela === j && !['feito', 'descartado'].includes(k.status))])),
    calendario: () => grupos(d.semanas.map((w) => [`${w === d.semana_hoje ? 'Esta semana · ' : ''}${d.rotulos[w] || w}`, filtrados().filter((k) => k.semana_ef === w)]).concat([['Backlog', filtrados().filter((k) => k.backlog)]])),
    lista: () => {
      const p = painel(null, null, h('table', {}, h('tr', {}, ['Cartão', 'Coluna', 'Prioridade', 'Prazo', 'Origem'].map((t) => h('th', {}, t))),
        filtrados().map((k) => h('tr', {}, h('td', {}, h('button', { type: 'button', class: 'forte', onclick: () => cartaoMenu(k, colunas) }, limpo(k.titulo))), h('td', {}, colunas.find((c) => c[0] === k.status)[1]),
          h('td', {}, k.prioridade || '·'), h('td', {}, k.prazo ? dataBr(k.prazo) : '·'), h('td', {}, origemDe(k) || 'quadro')))));
      p.style.maxHeight = '100%'; p.style.overflow = 'auto';
      return p;
    },
  };
  const pintar = () => corpo.replaceChildren(filtrados().length || Q.visao === 'kanban' ? VISOES[Q.visao]() : painel(null, null, vazio('Nenhum cartão com esses filtros.')));
  const abas = h('div', { class: 'abas', role: 'tablist' }, [['kanban', 'Kanban'], ['agenda', 'Agenda'], ['calendario', 'Calendário'], ['lista', 'Lista']].map(([v, n]) =>
    h('button', { type: 'button', role: 'tab', 'aria-selected': String(Q.visao === v), onclick: (e) => { Q.visao = v; for (const b of abas.children) b.setAttribute('aria-selected', String(b === e.currentTarget)); pintar(); } }, n)));
  const escolha = (rotulo, chave, opcoes) => h('select', { class: 'sel', 'aria-label': rotulo, onchange: (e) => { Q[chave] = e.target.value; pintar(); } }, h('option', { value: '' }, rotulo), opcoes.map((o) => h('option', { value: o, selected: Q[chave] === o }, o)));
  const barra = h('div', { class: 'isl painel', style: { flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', padding: '8px 12px' } }, abas, h('span', { style: { flex: '1' } }),
    h('input', { type: 'search', 'aria-label': 'Filtrar cartões', placeholder: 'Filtrar', value: Q.texto, oninput: (e) => { Q.texto = e.target.value; pintar(); } }),
    escolha('Prioridade', 'prio', ['P0', 'P1', 'P2', 'P3']), escolha('Tipo', 'tipo', [...new Set(d.cartoes.map((k) => k.tipo))]),
    acao('Limpar triagem antiga', async () => { if (await confirmar('Descartar triagem antiga?', meta(`Cartões em Triagem há mais de ${d.triagem_dias} dias. As notas de origem não mudam.`), 'Descartar', 'perigo')) await quadroAcao({ op: 'discard-old' }); }),
    botao('Novo cartão', async () => {
      const v = await formulario('Novo cartão', [{ id: 'titulo', rotulo: 'Título' }, { id: 'col', rotulo: 'Coluna', tipo: 'escolha', opcoes: colunas, valor: 'a-fazer' }, { id: 'prioridade', rotulo: 'Prioridade', tipo: 'escolha', opcoes: ['', 'P0', 'P1', 'P2', 'P3'] }], 'Criar');
      if (v && v.titulo.trim()) await quadroAcao({ op: 'add', ...v }).catch(falhou);
    }, 'primario'));
  pintar();
  return h('div', { class: 'pilha', style: { height: '100%' } }, barra,
    d.cartoes.some((k) => !k.oculto) ? null : meta('Nenhum cartão ainda. Crie um em Novo cartão, ou marque uma pendência (- [ ]) numa nota.'), corpo);
};
