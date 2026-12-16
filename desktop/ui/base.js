'use strict';
/* Estrutura comum. Todo texto vai para a tela por nó de texto: nada de innerHTML. */
const S = { projeto: null, projetos: [], tela: 'inicio', params: {}, volta: [], vez: 0, sujo: null };
const TELAS = {};

function h(tag, props, ...filhos) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v === null || v === undefined || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k === 'style') Object.assign(e.style, v);
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'value' || k === 'checked' || k === 'selected') e[k] = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  e.append(...filhos.flat(9).filter((x) => x !== null && x !== undefined && x !== false && x !== ''));
  return e;
}

const ICONES = {
  inicio: 'M3 11l9-8 9 8M5 10v10h14V10', perguntar: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM21 21l-5-5',
  projetos: 'M3 7h6l2 2h10v10H3z', quadro: 'M4 4h4v16H4zM10 4h4v10h-4zM16 4h4v13h-4z', specs: 'M9 11l3 3 8-8M20 12v8H4V4h11',
  biblioteca: 'M9 18h6M10 21h4M12 3a6 6 0 0 0-3 11v1h6v-1a6 6 0 0 0-3-11z', notas: 'M6 3h9l4 4v14H6zM9 12h7M9 16h7',
  regras: 'M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01', grafo: 'M6 6h.01M18 8h.01M10 18h.01M6 6l12 2-8 10z', insights: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
  saude: 'M3 12h4l3-7 4 14 3-7h4', ajustes: 'M4 7h10M18 7h2M4 17h4M12 17h8M16 5v4M10 15v4', voltar: 'M15 5l-7 7 7 7',
};
function icone(nome, pequeno) {
  const ns = 'http://www.w3.org/2000/svg';
  const s = document.createElementNS(ns, 'svg');
  const p = document.createElementNS(ns, 'path');
  s.setAttribute('viewBox', '0 0 24 24'); s.setAttribute('class', pequeno ? 'i p' : 'i'); s.setAttribute('aria-hidden', 'true');
  p.setAttribute('d', ICONES[nome]); s.append(p);
  return s;
}

/* componentes */
const painel = (titulo, meta, ...corpo) => h('section', { class: 'isl painel' },
  titulo ? h('div', { class: 'row', style: { padding: '0', minHeight: '0' } }, h('div', { class: 'grow' }, h('h2', { class: 'ttl' }, titulo), meta ? h('span', { class: 'meta' }, meta) : null)) : null, corpo);
const card = (...c) => h('div', { class: 'card' }, c);
const sec = (t, lado) => h('h3', { class: 'sec' }, h('span', {}, t), lado ? h('span', { class: 'lado' }, lado) : null);
const badge = (t, cor) => h('span', { class: 'badge ' + (cor || '') }, t);
const meta = (...t) => h('span', { class: 'meta' }, t);
const botao = (t, onclick, cls, extra) => h('button', Object.assign({ type: 'button', class: 'btn ' + (cls || ''), onclick }, extra), t);
const acoes = (...b) => h('div', { class: 'acoes' }, b);
const vazio = (t) => h('p', { class: 'vazio' }, t);
function linha({ titulo, sub, cor, selo, corSelo, onclick, atual, extra }) {
  const filhos = [cor !== false ? h('span', { class: 'dot ' + (cor || '') }) : null,
    h('span', { class: 'grow' }, h('span', { class: 'forte' }, titulo), sub ? h('span', { class: 'meta' }, sub) : null), selo ? badge(selo, corSelo) : null, extra];
  return onclick ? h('button', { type: 'button', class: 'row', onclick, 'aria-current': atual ? 'true' : null }, filhos) : h('div', { class: 'row' }, filhos);
}
const limpo = (t) => String(t || '').replace(/\[\[([^\]|]+\|)?([^\]]+)\]\]/g, '$2').replace(/`/g, '');
const dataBr = (d) => (/^\d{4}-\d\d-\d\d/.test(d || '') ? `${d.slice(8, 10)}/${d.slice(5, 7)}/${d.slice(0, 4)}` : d || 'sem data');

/* ponte com o motor */
async function api(op, p) {
  if (window.__TAURI__) return window.__TAURI__.core.invoke('api', { op, p: p || {} });
  const r = await fetch('/api', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ op, p: p || {} }) });
  const j = await r.json();
  if ('erro' in j) throw j.erro;
  return j.ok;
}
const VELHA = Symbol('resposta velha');
/* chamada de tela: leva o projeto ativo e descarta o que chegar depois de o usuário ter saído */
async function ch(op, p) {
  const vez = S.vez, r = await api(op, Object.assign({ projeto: S.projeto }, p));
  if (vez !== S.vez) throw VELHA;
  return r;
}
function avisar(texto, tipo) {
  const a = h('div', { class: 'aviso ' + (tipo || '') }, String(texto));
  document.getElementById('avisos').append(a);
  setTimeout(() => a.remove(), tipo === 'crit' ? 9000 : 4500);
}
const falhou = (e) => { if (e !== VELHA) avisar(e && e.message ? e.message : e, 'crit'); };
/* botão que chama o motor: trava enquanto roda e mostra o erro */
function acao(t, fn, cls, extra) {
  const b = botao(t, async () => { b.disabled = true; try { await fn(); } catch (e) { falhou(e); } finally { b.disabled = false; } }, cls, extra);
  return b;
}

/* diálogos */
function dialogo(titulo, corpo, botoes, opcoes = {}) {
  const antes = document.activeElement;
  return new Promise((resolver) => {
    const fechar = (v) => { fundo.remove(); if (antes && antes.isConnected) antes.focus(); resolver(v); };
    const caixa = h('div', { class: 'isl painel dialogo' + (opcoes.largo ? ' largo' : ''), role: 'dialog', 'aria-modal': 'true', 'aria-label': titulo },
      h('h2', { class: 'ttl' }, titulo), corpo,
      h('div', { class: 'acoes', style: { justifyContent: 'flex-end' } }, botoes.map((b) => botao(b.t, () => fechar(typeof b.v === 'function' ? b.v() : b.v), b.cls))));
    const fundo = h('div', { class: 'fundo', onclick: (e) => { if (e.target === fundo) fechar(null); }, onkeydown: (e) => {
      if (e.key === 'Escape') { e.stopPropagation(); fechar(null); }
      if (e.key === 'Enter' && e.target.tagName === 'INPUT') { e.preventDefault(); caixa.querySelector('.acoes .primario')?.click(); }
      if (e.key === 'Tab') {
        const f = [...caixa.querySelectorAll('button,input,select,textarea,[tabindex="0"]')].filter((x) => !x.disabled);
        const i = f.indexOf(document.activeElement);
        if (f.length && (e.shiftKey ? i <= 0 : i === f.length - 1)) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0].focus(); }
      }
    } }, caixa);
    fundo.fechar = fechar;
    document.getElementById('camadas').append(fundo);
    (caixa.querySelector('input,textarea,select') || caixa.querySelector('.acoes button') || caixa).focus({ preventScroll: true });
    caixa.scrollTop = 0;
  });
}
const confirmar = (titulo, corpo, rotulo, cls) => dialogo(titulo, corpo, [{ t: 'Cancelar', v: false }, { t: rotulo, v: true, cls: cls || 'primario' }]).then(Boolean);
/* campos: {id, rotulo, tipo: texto|longo|escolha|data, opcoes, valor} */
async function formulario(titulo, campos, rotulo, nota) {
  const els = {};
  const corpo = campos.map((c) => {
    let e;
    if (c.tipo === 'longo') e = h('textarea', { rows: 3 });
    else if (c.tipo === 'escolha') e = h('select', { class: 'sel' }, c.opcoes.map((o) => h('option', { value: Array.isArray(o) ? o[0] : o }, Array.isArray(o) ? o[1] : o)));
    else e = h('input', { type: c.tipo === 'data' ? 'date' : 'text' });
    if (c.valor !== undefined) e.value = c.valor;
    els[c.id] = e;
    return h('label', { class: 'campo' }, h('span', { class: 'sec' }, c.rotulo), e);
  });
  const ok = await dialogo(titulo, [nota ? meta(nota) : null, corpo], [{ t: 'Cancelar', v: false }, { t: rotulo, v: true, cls: 'primario' }]);
  return ok ? Object.fromEntries(Object.entries(els).map(([k, e]) => [k, e.value])) : null;
}

/* markdown seguro: só cria nós; link externo não vira link clicável */
function emLinha(t, aoLigar) {
  return t.split(/(`[^`]+`|\*\*[^*]+\*\*|\[\[[^\]]+\]\])/).map((x) => {
    if (x.startsWith('`')) return h('code', {}, x.slice(1, -1));
    if (x.startsWith('**')) return h('strong', {}, x.slice(2, -2));
    if (x.startsWith('[[')) {
      const [alvo, rotulo] = x.slice(2, -2).split('|');
      return h('button', { type: 'button', class: 'wl', onclick: () => aoLigar && aoLigar(alvo.split('#')[0]) }, rotulo || alvo);
    }
    return x;
  });
}
function markdown(texto, aoLigar) {
  const ls = texto.split('\n'), doc = h('div', { class: 'doc' });
  const lista = /^\s*([-*]|\d+\.)\s+/;
  for (let i = 0; i < ls.length;) {
    const l = ls[i];
    if (!l.trim()) { i++; continue; }
    if (l.startsWith('```')) {
      const c = [];
      for (i++; i < ls.length && !ls[i].startsWith('```'); i++) c.push(ls[i]);
      i++; doc.append(h('pre', {}, h('code', {}, c.join('\n'))));
    } else if (/^#{1,6} /.test(l)) {
      const n = Math.min(l.indexOf(' '), 4); doc.append(h('h' + n, {}, emLinha(l.slice(l.indexOf(' ') + 1), aoLigar))); i++;
    } else if (l.startsWith('|')) {
      const t = h('table');
      for (let n = 0; i < ls.length && ls[i].startsWith('|'); i++, n++) {
        if (/^\|[\s:|-]+$/.test(ls[i])) continue;
        t.append(h('tr', {}, ls[i].replace(/^\||\|\s*$/g, '').split('|').map((c) => h(n ? 'td' : 'th', {}, emLinha(c.trim(), aoLigar)))));
      }
      doc.append(t);
    } else if (lista.test(l)) {
      const u = h(/^\s*\d/.test(l) ? 'ol' : 'ul');
      for (; i < ls.length && lista.test(ls[i]); i++) u.append(h('li', {}, emLinha(ls[i].replace(lista, '').replace(/^\[ \]/, '☐').replace(/^\[x\]/i, '☑'), aoLigar)));
      doc.append(u);
    } else {
      const p = [];
      for (; i < ls.length && ls[i].trim() && !/^(#{1,6} |\||```)/.test(ls[i]) && !lista.test(ls[i]); i++) p.push(ls[i]);
      if (!p.length) { p.push(ls[i]); i++; }
      doc.append(h('p', {}, emLinha(p.join(' '), aoLigar)));
    }
  }
  return doc;
}

/* navegação */
const AREAS = [['inicio', 'Início'], ['perguntar', 'Buscar'], ['projetos', 'Projetos'], ['quadro', 'Quadro'], ['specs', 'Specs'], ['biblioteca', 'Soluções'], ['regras', 'Regras'],
  ['notas', 'Notas'], ['grafo', 'Grafo'], ['insights', 'Insights'], ['saude', 'Saúde'], ['ajustes', 'Ajustes']];
const nomeTela = (t) => AREAS.find((a) => a[0] === t)?.[1] || 'Boas-vindas';
async function podeSair() {
  if (!S.sujo || !S.sujo()) return true;
  return confirmar('Descartar alterações?', meta('Há texto não salvo nesta nota.'), 'Descartar', 'perigo');
}
async function ir(tela, params, voltando) {
  if (!(await podeSair())) return false;
  S.sujo = null;
  if (!voltando && (tela !== S.tela || params)) S.volta.push([S.tela, S.params]);
  if (S.volta.length > 30) S.volta.shift();
  S.tela = tela; S.params = params || {};
  await desenhar();
  return true;
}
async function voltar() {
  const a = S.volta[S.volta.length - 1];
  if (a && await ir(a[0], a[1], true)) { S.volta.pop(); desenharTopo(); }
}
async function desenhar() {
  const vez = ++S.vez, main = document.getElementById('principal'), t = TELAS[S.tela];
  document.getElementById('camadas').replaceChildren();
  for (const b of document.querySelectorAll('#nav button')) b.setAttribute('aria-current', b.dataset.tela === S.tela ? 'page' : 'false');
  document.title = `CEMV · ${nomeTela(S.tela)} · ${S.projeto || ''}`;
  desenharTopo();
  G.margem(S.tela === 'grafo' && innerWidth > 1100 ? 320 : 0);
  if (S.tela !== 'grafo' && G.mapa) grafoFundo(); // fora do Grafo, o fundo volta a ser o das notas
  document.getElementById('veu').style.opacity = t.veu === undefined ? '.75' : t.veu;
  main.className = t.vazado ? 'vazado' : '';
  main.setAttribute('aria-busy', 'true');
  const espera = setTimeout(() => { if (vez === S.vez) main.replaceChildren(h('div', { class: 'pilha', 'aria-label': 'Carregando' }, h('div', { class: 'esqueleto' }), h('div', { class: 'esqueleto' }))); }, 150);
  try {
    const corpo = S.projeto || S.tela === 'boasvindas' ? await t(S.params) : painel('Nenhum projeto encontrado', 'O CEMV procura pastas *SecondBrain com manifesto dentro da sua pasta pessoal.', meta('Crie um com: cemv perfil NomeSecondBrain --definir essencial --sim'));
    if (vez !== S.vez) return;
    main.replaceChildren(corpo);
    main.scrollTop = 0;
    if (t.depois) t.depois();
  } catch (e) {
    if (e === VELHA || vez !== S.vez) return;
    main.replaceChildren(painel('Não consegui abrir esta tela', null, card(h('p', {}, String(e && e.message ? e.message : e))), acoes(botao('Tentar de novo', () => desenhar(), 'primario'))));
  } finally {
    clearTimeout(espera);
    if (vez === S.vez) main.removeAttribute('aria-busy');
  }
}
function desenharTopo() {
  const p = S.projetos.find((x) => x.nome === S.projeto);
  const sel = h('select', { 'aria-label': 'Projeto ativo', onchange: async () => { const alvo = sel.value; sel.value = S.projeto; await trocarProjeto(alvo, 'inicio'); } },
    S.projetos.map((x) => h('option', { value: x.nome, selected: x.nome === S.projeto }, x.nome)));
  document.getElementById('topo').replaceChildren(
    S.volta.length ? h('button', { type: 'button', class: 'isl atalho', onclick: voltar, 'aria-label': 'Voltar (Alt + seta para a esquerda)' }, icone('voltar')) : '',
    h('div', { class: 'isl seletor' }, h('span', { class: 'dot accent' }), h('div', { class: 'grow' }, sel,
      meta(`${nomeTela(S.tela)}${p ? ` · ${p.perfil} · outros veem ${{ completo: 'tudo', titulos: 'só títulos', nenhum: 'nada' }[p.politica]}` : ''}`))),
    h('span', { class: 'vao' }),
    h('button', { type: 'button', class: 'isl atalho', onclick: paleta }, icone('perguntar'), 'Comandos', h('span', { class: 'cap meta' }, 'Ctrl K')));
}
async function trocarProjeto(nome, tela, params) {
  if (!(await podeSair())) return;
  S.sujo = null;
  S.projeto = nome; S.volta = [];
  localStorage.setItem('projeto', nome);
  S.tela = tela || S.tela; S.params = params || {};
  grafoFundo();
  await desenhar();
}
async function carregarProjetos() {
  S.projetos = await api('projetos');
  if (!S.projetos.some((p) => p.nome === S.projeto)) {
    const salvo = localStorage.getItem('projeto');
    const recente = [...S.projetos].sort((a, b) => String(b.atualizado || '').localeCompare(String(a.atualizado || '')))[0];
    S.projeto = S.projetos.some((p) => p.nome === salvo) ? salvo : recente ? recente.nome : null;
  }
}

/* paleta de comandos */
function paleta() {
  if (document.querySelector('#camadas .fundo')) return;
  const origem = document.activeElement;
  const fechar = () => { fundo.remove(); if (origem?.isConnected) origem.focus(); };
  const itens = [
    ...AREAS.map(([t, n], i) => ({ n: 'Ir para ' + n, s: i < 9 ? 'Alt ' + (i + 1) : '', f: () => ir(t) })),
    { n: 'Retomar no terminal', s: S.projeto, f: () => retomar(S.projeto) },
    { n: 'Refazer as boas-vindas', s: 'configuração inicial', f: () => ir('boasvindas') },
    { n: 'Perguntar à memória', s: 'trechos com fonte', f: () => ir('perguntar') },
    { n: 'Nova nota', s: S.projeto, f: () => ir('notas', { nova: true }) },
    { n: 'Verificar riscos antes de começar', s: 'precedentes e alertas', f: () => preventiva() },
    { n: 'Reindexar a memória', s: 'reconstrói a partir das notas', f: async () => { await api('reindexar', { completo: true }); await carregarProjetos(); avisar('Índice reconstruído.', 'ok'); if (!(S.sujo && S.sujo())) desenhar(); } },
    ...S.projetos.filter((p) => p.nome !== S.projeto).map((p) => ({ n: 'Trocar para ' + p.nome, s: p.perfil, f: () => trocarProjeto(p.nome, 'inicio') })),
  ];
  let filtrados = itens, i = 0;
  const lista = h('div', { class: 'pilha', id: 'comandos', role: 'listbox', 'aria-label': 'Comandos', style: { gap: '0', maxHeight: '50vh', overflow: 'auto' } });
  const usar = (x) => { fechar(); Promise.resolve(x.f()).catch(falhou); };
  const pintar = () => {
    lista.replaceChildren(...filtrados.map((x, n) => h('button', { type: 'button', class: 'row', id: 'comando-' + n, tabindex: '-1', role: 'option', 'aria-selected': n === i ? 'true' : 'false', onclick: () => usar(x) },
      h('span', { class: 'grow forte' }, x.n), x.s ? h('span', { class: 'meta' }, x.s) : null)));
    if (filtrados.length) campo.setAttribute('aria-activedescendant', 'comando-' + i);
    else campo.removeAttribute('aria-activedescendant');
    if (!filtrados.length) lista.append(vazio('Nenhum comando com esse nome.'));
    else lista.children[i].scrollIntoView({ block: 'nearest' });
  };
  const sem = (t) => t.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();
  const campo = h('input', { type: 'search', role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'comandos', 'aria-autocomplete': 'list', placeholder: 'Ir para ou fazer…', 'aria-label': 'Buscar comando', oninput: () => { filtrados = itens.filter((x) => sem(x.n).includes(sem(campo.value))); i = 0; pintar(); } });
  const fundo = h('div', { class: 'fundo', onclick: (e) => { if (e.target === fundo) fechar(); }, onkeydown: (e) => {
    if (e.key === 'Escape') fechar();
    else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); i = (i + (e.key === 'ArrowDown' ? 1 : -1) + filtrados.length) % (filtrados.length || 1); pintar(); }
    else if (e.key === 'Enter' && filtrados[i]) { e.preventDefault(); usar(filtrados[i]); }
    else if (e.key === 'Tab') { e.preventDefault(); campo.focus(); }
  } }, h('div', { class: 'isl painel dialogo', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Paleta de comandos' }, campo, lista));
  document.getElementById('camadas').append(fundo);
  pintar(); campo.focus();
}

document.addEventListener('keydown', (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); paleta(); return; }
  if (document.querySelector('#camadas .fundo') || !e.altKey) return;
  if (e.key === 'ArrowLeft') { e.preventDefault(); voltar(); }
  else if (/^[1-9]$/.test(e.key)) { e.preventDefault(); ir(AREAS[Number(e.key) - 1][0]); }
});
window.addEventListener('beforeunload', (e) => { if (S.sujo && S.sujo()) e.preventDefault(); });

window.addEventListener('DOMContentLoaded', async () => {
  // na janela nativa o beforeunload não segura o fechamento: quem segura é o evento da própria janela
  if (window.__TAURI__) window.__TAURI__.window.getCurrentWindow().onCloseRequested(async (e) => { if (!(await podeSair())) e.preventDefault(); });
  document.getElementById('nav').append(...AREAS.map(([t, n]) => h('button', { type: 'button', 'data-tela': t, onclick: () => ir(t) }, icone(t), h('span', { class: 'cap' }, n))));
  try {
    await carregarProjetos();
    if (!(await api('boas_vindas', {})).feito) S.tela = 'boasvindas';
    grafoFundo();
    await desenhar();
  } catch (e) {
    document.getElementById('principal').replaceChildren(painel('O motor não respondeu', null, card(h('p', {}, String(e)))));
  }
});
