'use strict';
/* Grafo do fundo. Física reescrita para o CEMV (repulsão Barnes-Hut, mola por ligação, puxão ao centro),
   com as mesmas constantes que o dono já aprovou no grafo atual. Cor só diz estado. */
const G = (() => {
  const REPEL = 10 * 42.03, DIST = 250, MOLA = 0.5, CENTRO = 0.5187 * 0.0771, DECAI = 0.028, ATRITO = 0.7;
  let nos = [], arestas = [], alpha = 0, alvo = 0, arrastado = null, sobre = null, escolhido = null, fixo = [0, 0];
  let vista = { z: 1, x: 0, y: 0 }, mapa = false, par = null, manual = false, pan = null, sujo = true, ouvinte = null, ocultos = new Set(), sugeridas = true;
  let cv, ctx, tam = '', margem = 0;

  function arvore(lista) {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const n of lista) { x0 = Math.min(x0, n.x); y0 = Math.min(y0, n.y); x1 = Math.max(x1, n.x); y1 = Math.max(y1, n.y); }
    const lado = Math.max(x1 - x0, y1 - y0, 1) + 1;
    const celula = (x, y, s) => ({ x, y, s, m: 0, cx: 0, cy: 0, no: null, f: null });
    const raiz = celula(x0, y0, lado);
    const inserir = (c, n, nivel) => {
      c.cx = (c.cx * c.m + n.x) / (c.m + 1); c.cy = (c.cy * c.m + n.y) / (c.m + 1); c.m++;
      if (c.m === 1) { c.no = n; return; }
      if (nivel > 10) return;
      const desce = (q) => {
        const s = c.s / 2, i = (q.x >= c.x + s) + 2 * (q.y >= c.y + s);
        c.f = c.f || [];
        c.f[i] = c.f[i] || celula(c.x + (i & 1) * s, c.y + (i >> 1) * s, s);
        inserir(c.f[i], q, nivel + 1);
      };
      if (c.no) { desce(c.no); c.no = null; }
      desce(n);
    };
    for (const n of lista) inserir(raiz, n, 0);
    return raiz;
  }
  function repelir(n, c, a) {
    if (c.no === n && c.m === 1) return;
    const dx = n.x - c.cx, dy = n.y - c.cy, d2 = dx * dx + dy * dy;
    if (!c.f || c.s * c.s < 0.64 * d2) { const k = (a * REPEL * c.m) / (d2 + 1); n.vx += dx * k; n.vy += dy * k; return; }
    for (const f of c.f) if (f) repelir(n, f, a);
  }
  function passo() {
    alpha += (alvo - alpha) * DECAI;
    if (!nos.length) return;
    const raiz = arvore(nos);
    for (const n of nos) repelir(n, raiz, alpha);
    for (const e of arestas) {
      const a = e.a, b = e.b;
      let dx = b.x + b.vx - a.x - a.vx, dy = b.y + b.vy - a.y - a.vy;
      const d = Math.hypot(dx, dy) || 1e-6, k = ((d - DIST) / d) * alpha * MOLA / Math.min(a.g, b.g), vies = a.g / (a.g + b.g);
      dx *= k; dy *= k; b.vx -= dx * vies; b.vy -= dy * vies; a.vx += dx * (1 - vies); a.vy += dy * (1 - vies);
    }
    let sx = 0, sy = 0;
    for (const n of nos) { sx += n.x; sy += n.y; }
    sx /= nos.length; sy /= nos.length;
    for (const n of nos) {
      n.x -= sx; n.y -= sy;
      n.vx = (n.vx - n.x * CENTRO * alpha) * ATRITO; n.vy = (n.vy - n.y * CENTRO * alpha) * ATRITO;
      if (n === arrastado) { n.x = fixo[0]; n.y = fixo[1]; n.vx = n.vy = 0; } else { n.x += n.vx; n.y += n.vy; }
    }
  }
  const visivel = (n) => !ocultos.has(n.tipo);
  const tela = (n) => [vista.x + n.x * vista.z, vista.y + n.y * vista.z];
  const mundo = (e) => [(e.clientX - vista.x) / vista.z, (e.clientY - vista.y) / vista.z];
  function enquadrar() {
    let mx = 1, my = 1;
    for (const n of nos) { mx = Math.max(mx, Math.abs(n.x)); my = Math.max(my, Math.abs(n.y)); }
    vista = { z: Math.min((innerWidth - margem - 260) / (2 * mx), (innerHeight - 220) / (2 * my), 1.2), x: (innerWidth + margem) / 2 + 44, y: innerHeight / 2 + 30 };
  }
  function desenhar() {
    const W = innerWidth, H = innerHeight, r = devicePixelRatio || 1;
    if (cv.width !== Math.round(W * r)) cv.width = Math.round(W * r);
    if (cv.height !== Math.round(H * r)) cv.height = Math.round(H * r);
    ctx.setTransform(r, 0, 0, r, 0, 0); ctx.clearRect(0, 0, W, H);
    if (!manual && !arrastado) enquadrar();
    const foco = sobre || escolhido, viz = new Set([foco]);
    if (foco) for (const e of arestas) { if (e.a === foco) viz.add(e.b); if (e.b === foco) viz.add(e.a); }
    for (const e of arestas) {
      if (!visivel(e.a) || !visivel(e.b) || (e.sugerida && !sugeridas)) continue;
      const aceso = foco && (e.a === foco || e.b === foco);
      ctx.setLineDash(e.sugerida ? [3, 4] : []);
      ctx.lineWidth = e.largura || 1;
      ctx.strokeStyle = aceso || (e.par && e.par === par) ? 'rgba(138,173,244,.85)' : mapa ? 'rgba(202,211,245,.3)' : 'rgba(202,211,245,.14)';
      ctx.beginPath(); ctx.moveTo(...tela(e.a)); ctx.lineTo(...tela(e.b)); ctx.stroke();
    }
    ctx.setLineDash([]);
    ctx.font = '700 10px "JetBrains Mono", monospace'; ctx.textAlign = 'center';
    const rotulos = mapa || (nos.length <= 40 && vista.z > 0.45);
    for (const n of nos) {
      if (!visivel(n)) continue;
      const [x, y] = tela(n), raio = Math.max(2.5, (n.raio || 3.5 + Math.min(n.g, 8) * 0.8) * Math.min(1, vista.z + 0.4));
      if (x < -20 || y < -20 || x > W + 20 || y > H + 20) continue;
      ctx.globalAlpha = foco && !viz.has(n) ? 0.25 : n.inativa ? 0.45 : 1;
      ctx.fillStyle = n === foco ? '#8aadf4' : n.restrito ? '#5b6078' : n.outro ? '#a5adcb' : '#cad3f5';
      ctx.beginPath();
      if (n.tipo === 'decisao') { ctx.moveTo(x, y - raio - 1); ctx.lineTo(x + raio + 1, y); ctx.lineTo(x, y + raio + 1); ctx.lineTo(x - raio - 1, y); }
      else if (n.tipo === 'feature') ctx.rect(x - raio, y - raio, raio * 2, raio * 2);
      else ctx.arc(x, y, raio, 0, 6.2832);
      ctx.fill();
      if (rotulos || (foco && viz.has(n))) { ctx.fillStyle = '#cad3f5'; const t = n.titulo; ctx.fillText(t.length > 34 ? t.slice(0, 33) + '…' : t, x, y + raio + 14); }
      ctx.globalAlpha = 1;
    }
  }
  function acha(e) {
    const [x, y] = mundo(e);
    let melhor = null, d = (14 / vista.z) ** 2;
    for (const n of nos) { const q = (n.x - x) ** 2 + (n.y - y) ** 2; if (q < Math.max(d, ((n.raio || 0) / Math.min(vista.z, 1)) ** 2) && visivel(n)) { d = q; melhor = n; } }
    return melhor;
  }
  function escolher(n) { escolhido = n; par = null; sujo = true; if (ouvinte) ouvinte(n); }
  function linhaEm(e) {
    const [x, y] = mundo(e);
    let melhor = null, d = 8 / vista.z;
    for (const l of arestas) {
      if (!l.par) continue;
      const dx = l.b.x - l.a.x, dy = l.b.y - l.a.y, t = Math.max(0, Math.min(1, ((x - l.a.x) * dx + (y - l.a.y) * dy) / (dx * dx + dy * dy || 1)));
      const q = Math.hypot(x - l.a.x - t * dx, y - l.a.y - t * dy);
      if (q < d) { d = q; melhor = l.par; }
    }
    return melhor;
  }
  function escolherPar(p) { escolhido = null; par = p; sujo = true; if (ouvinte) ouvinte(null, p); }
  function iniciar() {
    cv = document.getElementById('fundo'); ctx = cv.getContext('2d');
    const calmo = matchMedia('(prefers-reduced-motion: reduce)');
    cv.addEventListener('pointerdown', (e) => {
      const n = acha(e);
      cv.setPointerCapture(e.pointerId);
      if (n) { arrastado = n; fixo = mundo(e); alvo = 0.3; alpha = Math.max(alpha, 0.1); manual = true; escolher(n); } else if (linhaEm(e)) escolherPar(linhaEm(e)); else pan = [e.clientX - vista.x, e.clientY - vista.y];
    });
    cv.addEventListener('pointermove', (e) => {
      if (arrastado) { fixo = mundo(e); return; }
      if (pan) { manual = true; vista.x = e.clientX - pan[0]; vista.y = e.clientY - pan[1]; sujo = true; return; }
      const n = acha(e);
      if (n !== sobre) { sobre = n; sujo = true; cv.style.cursor = n ? 'grab' : 'default'; }
    });
    const solta = () => { arrastado = null; pan = null; alvo = 0; sujo = true; };
    cv.addEventListener('pointerup', solta); cv.addEventListener('pointercancel', solta);
    cv.addEventListener('wheel', (e) => { e.preventDefault(); zoom(e.deltaY < 0 ? 1.15 : 1 / 1.15, e.clientX, e.clientY); }, { passive: false });
    const laco = () => {
      const vivo = alpha > 0.002 || arrastado, agora = innerWidth + 'x' + innerHeight;
      if (vivo && !calmo.matches) passo();
      if (vivo || sujo || agora !== tam) { tam = agora; sujo = false; desenhar(); }
      requestAnimationFrame(laco);
    };
    laco();
  }
  function zoom(f, x, y) {
    x = x === undefined ? innerWidth / 2 : x; y = y === undefined ? innerHeight / 2 : y;
    const z = Math.min(4, Math.max(0.05, vista.z * f)), k = z / vista.z;
    manual = true; vista = { z, x: x - (x - vista.x) * k, y: y - (y - vista.y) * k }; sujo = true;
  }
  function carregar(dados, projeto) {
    const velhos = new Map(nos.map((n) => [n.id, n]));
    let s = 7;
    const rnd = () => (s = (s * 16807) % 2147483647) / 2147483647;
    nos = dados.nos.map((d) => {
      const v = velhos.get(d.id), a = rnd() * 6.2832, r = 40 + Math.sqrt(rnd()) * 40 * Math.sqrt(dados.nos.length);
      return Object.assign({}, d, { x: v ? v.x : Math.cos(a) * r, y: v ? v.y : Math.sin(a) * r, vx: 0, vy: 0, g: 0, outro: d.projeto !== projeto });
    });
    const porId = new Map(nos.map((n) => [n.id, n]));
    arestas = dados.arestas.map((e) => ({ a: porId.get(e.a), b: porId.get(e.b), tipo: e.tipo, sugerida: e.sugerida, largura: e.largura, par: e.par })).filter((e) => e.a && e.b);
    mapa = !!dados.mapa; par = null;
    for (const e of arestas) { e.a.g++; e.b.g++; }
    for (const n of nos) n.g = n.g || 1;
    sobre = escolhido = arrastado = null; manual = false; alpha = 1; alvo = 0;
    for (let i = 0; i < (nos.length > 1500 ? 20 : matchMedia('(prefers-reduced-motion: reduce)').matches ? 300 : 60); i++) passo();
    sujo = true;
  }
  return {
    iniciar, carregar, zoom, escolher, escolherPar,
    get mapa() { return mapa; },
    enquadrar() { manual = false; sujo = true; },
    limpar() { nos = []; arestas = []; sobre = escolhido = par = null; mapa = false; sujo = true; },
    filtrar(tipos, comSugeridas) { ocultos = tipos; sugeridas = comSugeridas; sujo = true; },
    ouvir(f) { ouvinte = f; },
    margem(px) { if (px !== margem) { margem = px; manual = false; sujo = true; } },
    get nos() { return nos; },
    vizinhos(n) { return arestas.filter((e) => e.a === n || e.b === n).map((e) => ({ no: e.a === n ? e.b : e.a, tipo: e.tipo, sugerida: e.sugerida })); },
  };
})();

let grafoVez = 0;
async function grafoFundo(todos) {
  const vez = ++grafoVez, projeto = S.projeto;
  G.limpar(); // o que era de outro projeto some antes de o novo chegar
  if (!projeto) return;
  try {
    const d = await api('grafo', { projeto, todos: !!todos });
    if (vez === grafoVez && projeto === S.projeto) G.carregar(d, projeto);
    return d;
  } catch (e) { falhou(e); }
}
window.addEventListener('DOMContentLoaded', () => G.iniciar());
