// SPDX-License-Identifier: GPL-3.0-or-later
// Aba Quadro: calendário, agenda, kanban, lista e visão por projeto, com mover, planejar, prazo, criar e descartar em lote.
// Quem grava é o motor (`cemv_quadro_acao`), com as mesmas travas do `cemv board`.
(() => {
  const C = window.CEMV;
  if (!C) return;
  const { el, invoke } = C;
  const ESTADO = {
    q: "", prio: "", tipo: "", tag: "", sit: "", proj: "", sem: null, pj: null, view: "calendario", sel: null, novo: false,
    rascunho: { t: "", c: "a-fazer", p: "" }, mais: {}, abertas: new Set(["triagem", "a-fazer", "fazendo", "bloqueado", "revisao"]),
  };
  const DICA = {
    triagem: "Antigos ou sem dono. Decida: voltar, descartar ou manter.", "a-fazer": "Decidido que entra, ainda sem começar.",
    fazendo: "No máximo 3 por vez, para não espalhar.", bloqueado: "Depende de alguém ou de outro cartão.",
    revisao: "Pronto, esperando conferência.", feito: "Concluídos (a origem foi marcada).", descartado: "Fora do escopo. A nota de origem fica intacta.",
  };
  const COR = { triagem: "var(--mut)", "a-fazer": "var(--ac)", fazendo: "var(--warn)", bloqueado: "var(--err)", revisao: "var(--kind)", feito: "var(--ok)", descartado: "var(--mut)" };
  const limpar = (t) => String(t || "").replace(/[`*]/g, "");
  const fechado = (k) => k.status === "feito" || k.status === "descartado";
  const porPrazo = (a, b) => {
    const x = a.prazo || "9999", y = b.prazo || "9999";
    return x < y ? -1 : x > y ? 1 : (a.prioridade || "P9").localeCompare(b.prioridade || "P9");
  };
  const opcao = (texto, valor, marcada) => { const o = el("option", "", texto); o.value = valor; if (marcada) o.selected = true; return o; };

  C.registrar("Quadro", {
    async mostrar(raiz, projeto, vivo) {
      raiz.style.padding = "0";
      let DATA = await invoke("cemv_quadro", { projeto });
      if (!vivo()) return;
      if (DATA.desligado) {
        raiz.append(el("p", "cemv-msg", `Sem quadro em ${DATA.project}: o manifesto deste projeto desliga o quadro (quadro: off).`));
        return;
      }
      const ROT = Object.fromEntries(DATA.colunas);
      const unico = !!DATA.project;
      const VISTAS = unico ? ["calendario", "agenda", "quadro", "lista"] : ["calendario", "agenda", "projetos"];

      // ---- esqueleto
      const app = el("div", "qd");
      const main = el("main");
      const lado = el("aside");
      const h1 = el("div", "h1");
      const chip = el("span", "cemv-chip");
      const cnt = el("span", "cnt");
      const vseg = el("div", "vseg");
      const nomes = { calendario: "Calendário", agenda: "Agenda", quadro: "Kanban", lista: "Lista", projetos: "Projetos" };
      const botoesVista = {};
      for (const v of ["calendario", "agenda", "quadro", "lista", "projetos"]) {
        const b = el("button", "", nomes[v]);
        b.onclick = () => { ESTADO.view = v; render(); };
        botoesVista[v] = b;
        vseg.append(b);
      }
      const novoBtn = el("button", "pri", "Novo cartão");
      novoBtn.title = "Atalho: n";
      h1.append(el("h1", "", "Quadro"), chip, cnt, vseg, novoBtn);
      const filtros = el("div", "filters");
      const f = el("input"); f.type = "text"; f.placeholder = "Filtrar cartões"; f.spellcheck = false;
      const fp = el("select");
      fp.append(opcao("Prioridade: todas", ""), ...["P0", "P1", "P2", "P3"].map((p) => opcao(p, p)));
      const maisBtn = el("button", "", "Mais filtros");
      const limparBtn = el("button", "", "Limpar filtros");
      const pop = el("div", "pop");
      const fe = el("select"), ft = el("select"), fs = el("select"), fj = el("select");
      ft.append(opcao("Tipo: todos", ""), opcao("todo", "todo"), opcao("manual", "manual"), opcao("critério de feature", "criterio-feature"), opcao("critério de spec", "criterio-spec"));
      fs.append(opcao("Situação: todas", ""), opcao("atrasado", "atrasado"), opcao("vence hoje", "hoje"), opcao("chegando", "chegando"), opcao("no prazo", "no-prazo"), opcao("sem prazo", "sem-prazo"));
      const rot = (t, s) => { const l = el("label", "", t); l.append(s); return l; };
      pop.append(rot("Etiqueta", fe), rot("Tipo", ft), rot("Situação", fs), rot("Projeto", fj));
      filtros.append(f, fp, maisBtn, limparBtn, pop);
      main.append(el("header"), el("div", "weeks"), el("div", "sprint"), el("div", "banner"));
      const [header, semanas, sprint, banner] = main.children;
      header.append(h1, filtros);
      const bt = el("span"); const bdisc = el("button", "", "Descartar em lote…");
      banner.append(bt, bdisc);
      const vistas = {};
      for (const id of ["cal", "agenda", "cols", "list", "overview"]) { vistas[id] = el("div", "view"); vistas[id].id = id; main.append(vistas[id]); }
      app.append(main, lado);
      raiz.append(app);

      // ---- dados e ações
      async function carregar() {
        DATA = await invoke("cemv_quadro", { projeto });
        if (vivo()) render();
      }
      async function enviar(o, confirmo = false) {
        try {
          const r = await invoke("cemv_quadro_acao", { msg: o, confirmo });
          if (r.confirmar) { if (await C.confirmar(r.confirmar, "Gravar")) return enviar(o, true); return; }
          await carregar();
          C.aviso(r.mensagem);
        } catch (e) { C.aviso(String(e), true); }
      }
      async function abrirNota(k) {
        const rel = k.origem && k.origem.nota;
        try {
          const path = await invoke("cemv_vault", { projeto: k.projeto });
          await invoke("open_vault_window", { path, replace: false });
        } catch (e) { C.aviso(`${rel || "Nota de origem"}: ${String(e)}`, true); }
      }
      const visivel = (k) => {
        if (ESTADO.prio && k.prioridade !== ESTADO.prio) return false;
        if (ESTADO.tipo && k.tipo !== ESTADO.tipo) return false;
        if (ESTADO.tag && !(k.etiquetas || []).includes(ESTADO.tag)) return false;
        if (ESTADO.sit && k.flag !== ESTADO.sit) return false;
        if (ESTADO.proj && k.projeto !== ESTADO.proj) return false;
        if (ESTADO.q && !(k.titulo + " " + k.projeto + " " + (k.etiquetas || []).join(" ")).toLowerCase().includes(ESTADO.q)) return false;
        return true;
      };
      const cartao = (id) => (DATA.cartoes || []).find((x) => x.id === id);
      function garantirSemana() {
        if (ESTADO.pj !== (DATA.project || "")) { ESTADO.pj = DATA.project || ""; ESTADO.sem = null; ESTADO.proj = ""; fj.value = ""; }
        const ws = DATA.semanas || [];
        if (!ESTADO.sem || (ESTADO.sem !== "backlog" && !ws.includes(ESTADO.sem))) ESTADO.sem = DATA.ultima_semana || DATA.semana_hoje;
      }
      function soltarPlano(ev, w) {
        const k = cartao(ev.dataTransfer.getData("text/plain"));
        if (k && !fechado(k)) enviar({ op: "plan", project: k.projeto, id: k.id, semana: w });
      }
      const alvoSolto = (e, aoSoltar) => {
        e.addEventListener("dragover", (ev) => { ev.preventDefault(); e.classList.add("over"); });
        e.addEventListener("dragleave", () => e.classList.remove("over"));
        e.addEventListener("drop", (ev) => { ev.preventDefault(); e.classList.remove("over"); aoSoltar(ev); });
      };

      // ---- peças
      function cartaoEl(k) {
        const c = el("div", "card" + (k.id === ESTADO.sel ? " on" : ""));
        c.draggable = true; c.dataset.id = k.id; c.tabIndex = 0; c.setAttribute("role", "button");
        c.setAttribute("aria-label", limpar(k.titulo) + ". Enter abre o detalhe, onde dá para mover.");
        c.append(el("div", "t", limpar(k.titulo)));
        const m = el("div", "m");
        if (!DATA.project) m.append(el("span", "", k.projeto));
        if (k.prioridade) m.append(el("span", "pr " + k.prioridade, k.prioridade));
        if (k.flag && k.flag !== "sem-prazo" && !fechado(k)) m.append(el("span", "fl " + k.flag, k.flag_texto));
        if (k.status === "feito" && k.feito_em) m.append(el("span", "", "feito em " + k.feito_em.slice(5).split("-").reverse().join("/")));
        if (k.parado) m.append(el("span", "warn", "parado há " + k.idade_dias + " d"));
        else if (k.idade_dias > 0 && k.status !== "feito") m.append(el("span", "", k.idade_dias + " d"));
        if (k.modo === "manual") m.append(el("span", "", "manual"));
        if (k.orfao) m.append(el("span", "warn", "órfão"));
        if (k.bloqueado_por && k.bloqueado_por.length) m.append(el("span", "warn", "bloqueado: " + k.bloqueado_por[0]));
        (k.etiquetas || []).slice(0, 2).forEach((t) => m.append(el("span", "", "#" + t)));
        c.append(m);
        c.onclick = () => abrirCartao(k.id);
        c.addEventListener("keydown", (ev) => {
          if (ev.target !== c) return;
          if (ev.key === "Enter" || ev.key === " " || ev.key === "m") { ev.preventDefault(); abrirCartao(k.id, true); }
        });
        c.addEventListener("dragstart", (ev) => { ev.dataTransfer.setData("text/plain", k.id); ev.dataTransfer.effectAllowed = "move"; c.classList.add("drag"); });
        c.addEventListener("dragend", () => c.classList.remove("drag"));
        return c;
      }
      function colunaEl(rotulo, lista, dica, colDestino, cor) {
        const col = el("section", "col");
        const hd = el("div", "hd");
        const sw = el("i"); sw.style.background = cor;
        hd.append(sw, el("b", "", rotulo), el("span", "", String(lista.length)));
        col.append(hd, el("div", "hint", dica || ""));
        const body = el("div", "body");
        if (!lista.length) body.append(el("div", "none", "Nada aqui"));
        const teto = ESTADO.mais[rotulo] || 40;
        for (const k of lista.slice(0, teto)) body.append(cartaoEl(k));
        if (lista.length > teto) {
          const m = el("button", "more", "Mostrar mais " + Math.min(40, lista.length - teto) + " de " + (lista.length - teto));
          m.onclick = () => { ESTADO.mais[rotulo] = teto + 40; render(); };
          body.append(m);
        }
        col.append(body);
        if (colDestino) {
          alvoSolto(col, (ev) => {
            const k = cartao(ev.dataTransfer.getData("text/plain"));
            if (k && k.status !== colDestino) enviar({ op: "move", project: k.projeto, id: k.id, col: colDestino });
          });
        }
        return col;
      }
      function chipSemana(w, todos) {
        const ab = todos.filter((k) => !fechado(k) && k.semana_ef === w && visivel(k)).length;
        const fe2 = todos.filter((k) => k.status === "feito" && k.feito_semana === w && visivel(k)).length;
        const b = el("button", "wk" + (w === ESTADO.sem ? " on" : "") + (w === DATA.semana_hoje ? " now" : ""));
        b.append(el("b", "", w.slice(5)), el("span", "", (DATA.rotulos || {})[w] || ""), el("span", "", ab + " abertas · " + fe2 + " feitas"));
        b.onclick = () => { ESTADO.sem = w; render(); };
        alvoSolto(b, (ev) => soltarPlano(ev, w));
        return b;
      }

      // ---- vistas
      function desenharSemanas(todos) {
        semanas.replaceChildren();
        const ws = DATA.semanas || [];
        const i = Math.max(0, ws.indexOf(ESTADO.sem));
        const prev = el("button", "", "‹"); prev.title = "Semana anterior";
        prev.onclick = () => { const j = ESTADO.sem === "backlog" ? ws.length - 1 : i - 1; if (j >= 0) { ESTADO.sem = ws[j]; render(); } };
        const next = el("button", "", "›"); next.title = "Próxima semana";
        next.onclick = () => { if (ESTADO.sem !== "backlog" && i < ws.length - 1) { ESTADO.sem = ws[i + 1]; render(); } };
        const bl = el("button", "wk" + (ESTADO.sem === "backlog" ? " on" : ""));
        bl.append(el("b", "", "Backlog"), el("span", "", "sem semana"), el("span", "", todos.filter((k) => !fechado(k) && k.backlog && visivel(k)).length + " abertas"));
        bl.onclick = () => { ESTADO.sem = "backlog"; render(); };
        alvoSolto(bl, (ev) => soltarPlano(ev, "backlog"));
        semanas.append(bl, prev);
        const lo = Math.max(0, Math.min(i - 3, ws.length - 7)), hi = Math.min(ws.length, lo + 7);
        for (const w of ws.slice(lo, hi)) semanas.append(chipSemana(w, todos));
        semanas.append(next);
        const hoje = el("button", "", "Hoje"); hoje.onclick = () => { ESTADO.sem = DATA.semana_hoje; render(); };
        const ult = el("button", "", "Última com registro"); ult.onclick = () => { ESTADO.sem = DATA.ultima_semana || DATA.semana_hoje; render(); };
        const sel = el("select");
        for (const w of [...ws].reverse()) sel.append(opcao(w + " · " + ((DATA.rotulos || {})[w] || ""), w));
        if (ESTADO.sem !== "backlog") sel.value = ESTADO.sem;
        sel.onchange = () => { ESTADO.sem = sel.value; render(); };
        semanas.append(hoje, ult, sel);
      }
      function desenharSprint(todos) {
        const w = ESTADO.sem;
        sprint.replaceChildren();
        const faixa = (t, c) => sprint.append(el("span", "fl" + (c ? " " + c : ""), t));
        if (w === "backlog") { faixa("Backlog: itens sem semana (documento vivo ou movidos para cá)"); return; }
        const ab = todos.filter((k) => !fechado(k) && k.semana_ef === w);
        const fe2 = todos.filter((k) => k.status === "feito" && k.feito_semana === w);
        const plan = ab.filter((k) => k.planejado).length, cap = DATA.capacidade || 0;
        faixa("Semana " + w + " · " + ((DATA.rotulos || {})[w] || "") + (w === DATA.ultima_semana ? " · última com registro" : ""));
        faixa("Planejados " + plan + (cap ? "/" + cap : "") + (cap && plan > cap ? " · semana cheia" : ""), cap && plan > cap ? "cheia" : "");
        faixa("Surgiram " + todos.filter((k) => k.surgiu === w).length);
        faixa("Feitos " + fe2.length);
        const at = ab.filter((k) => k.flag === "atrasado").length, ch = ab.filter((k) => k.flag === "hoje" || k.flag === "chegando").length;
        if (at) faixa("Atrasados " + at, "atrasado");
        if (ch) faixa("Chegando " + ch, "chegando");
      }
      function desenharCalendario(vis) {
        const w = ESTADO.sem, raizV = vistas.cal;
        raizV.replaceChildren();
        const abertos = vis.filter((k) => !fechado(k) && (w === "backlog" ? k.backlog : k.semana_ef === w));
        const feitos = w === "backlog" ? [] : vis.filter((k) => k.status === "feito" && k.feito_semana === w);
        const pegar = (sts) => abertos.filter((k) => sts.includes(k.status)).sort(porPrazo);
        raizV.append(
          colunaEl("Abertas", pegar(["triagem", "a-fazer"]), "Ainda não começaram. Arraste um cartão para outra semana acima para planejá-lo.", "a-fazer", "var(--ac)"),
          colunaEl("Em andamento", pegar(["fazendo", "revisao", "bloqueado"]), "Fazendo, em revisão ou bloqueadas.", "fazendo", "var(--warn)"),
          colunaEl("Feitas nesta semana", feitos.sort(porPrazo), "A semana vem da data de conclusão, não de quando surgiu.", "feito", "var(--ok)"));
      }
      function desenharAgenda(vis) {
        vistas.agenda.replaceChildren();
        const abertos = vis.filter((k) => !fechado(k));
        const cor = { atrasadas: "var(--err)", hoje: "var(--warn)", "esta-semana": "var(--ac)", "proxima-semana": "var(--kind)", adiante: "var(--mut)", "sem-prazo": "var(--mut)" };
        const dica = { atrasadas: "Prazo vencido e ainda aberto.", hoje: "Vencem hoje.", "esta-semana": "Prazo até o domingo.", "proxima-semana": "Prazo na semana que vem.", adiante: "Depois da semana que vem.", "sem-prazo": "Defina um prazo no detalhe do cartão." };
        for (const [j, rotulo] of DATA.janelas || []) vistas.agenda.append(colunaEl(rotulo, abertos.filter((k) => k.janela === j).sort(porPrazo), dica[j], null, cor[j]));
      }
      function desenharKanban(vis, todos) {
        vistas.cols.replaceChildren();
        for (const [chave, rotulo] of DATA.colunas) {
          const lista = vis.filter((k) => k.status === chave);
          const total = todos.filter((k) => k.status === chave).length;
          const col = el("section", "col" + (ESTADO.abertas.has(chave) ? "" : " rail"));
          const hd = el("div", "hd");
          const sw = el("i"); sw.style.background = COR[chave];
          hd.append(sw, el("b", "", rotulo), el("span", "", String(total)));
          const alternar = () => {
            if (!ESTADO.abertas.has(chave)) ESTADO.abertas.add(chave);
            else if (chave === "feito" || chave === "descartado") ESTADO.abertas.delete(chave);
            render();
          };
          hd.onclick = alternar; hd.tabIndex = 0; hd.setAttribute("role", "button");
          hd.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); alternar(); } });
          col.append(hd, el("div", "hint", DICA[chave] || ""));
          const body = el("div", "body");
          const teto = ESTADO.mais[chave] || 40;
          if (!lista.length) body.append(el("div", "none", total ? "Nenhum cartão neste filtro" : "Nenhum cartão"));
          for (const k of lista.slice(0, teto)) body.append(cartaoEl(k));
          if (lista.length > teto) {
            const m = el("button", "more", "Mostrar mais " + Math.min(40, lista.length - teto) + " de " + (lista.length - teto));
            m.onclick = () => { ESTADO.mais[chave] = teto + 40; render(); };
            body.append(m);
          }
          col.append(body);
          alvoSolto(col, (ev) => {
            const id = ev.dataTransfer.getData("text/plain");
            const k = cartao(id);
            if (!k) return;
            const sobre = ev.target.closest ? ev.target.closest(".card") : null;
            const ids = [...col.querySelectorAll(".card")].map((c) => c.dataset.id).filter((x) => x !== id);
            const pos = sobre && sobre.dataset.id !== id ? ids.indexOf(sobre.dataset.id) : ids.length;
            ids.splice(pos < 0 ? ids.length : pos, 0, id);
            if (k.status === chave && ids.join() === [...col.querySelectorAll(".card")].map((c) => c.dataset.id).join()) return;
            ESTADO.abertas.add(chave);
            enviar({ op: "move", project: k.projeto, id: k.id, col: chave, order: ids });
          });
          vistas.cols.append(col);
        }
      }
      function desenharLista(vis) {
        const r = vistas.list;
        r.replaceChildren();
        if (!vis.length) { r.append(el("div", "none", "Nenhum cartão neste filtro")); return; }
        const t = el("table", "cemv-tabela"), hd = el("tr");
        for (const h of ["Prio", "Cartão", "Status", "Parado há"]) hd.append(el("th", "", h));
        t.append(hd);
        const filtrando = ESTADO.q || ESTADO.prio || ESTADO.tag || ESTADO.tipo;
        for (const k of vis.filter((x) => filtrando || (x.status !== "feito" && x.status !== "descartado"))) {
          const tr = el("tr", "row");
          tr.append(el("td", "", k.prioridade || "—"), el("td", "", limpar(k.titulo)), el("td", "", ROT[k.status]), el("td", "", k.parado ? k.idade_dias + " d" : ""));
          tr.tabIndex = 0; tr.dataset.id = k.id; tr.onclick = () => abrirCartao(k.id);
          tr.addEventListener("keydown", (ev) => { if (ev.key === "Enter" || ev.key === " ") { ev.preventDefault(); abrirCartao(k.id, true); } });
          t.append(tr);
        }
        r.append(t);
      }
      function desenharProjetos() {
        const r = vistas.overview;
        r.replaceChildren();
        for (const p of Object.keys(DATA.resumo || {})) {
          const v = DATA.resumo[p];
          const total = DATA.colunas.reduce((s, [k]) => s + (k === "feito" || k === "descartado" ? 0 : v[k]), 0);
          const c = el("button", "proj");
          const n = el("div", "n"), i = el("i");
          i.style.background = C.cor(p);
          n.append(i, el("span", "", p));
          const barra = el("div", "bar");
          for (const [k] of DATA.colunas) {
            if (k === "feito" || k === "descartado" || !v[k]) continue;
            const s = el("span"); s.style.flex = String(v[k]); s.style.background = COR[k]; barra.append(s);
          }
          const nums = el("div", "nums");
          for (const [k, l] of DATA.colunas) {
            if (!v[k]) continue;
            const b = el("span", "", l + " "); b.append(el("b", "", String(v[k]))); nums.append(b);
          }
          c.append(n, barra, nums); c.title = total + " abertos";
          c.onclick = () => C.selecionar(p);
          r.append(c);
        }
      }
      function desenharGaveta() {
        lado.replaceChildren();
        if (ESTADO.novo) {
          lado.append(el("h3", "", "Novo cartão"));
          const form = el("div", "form");
          const ti = el("input"); ti.placeholder = "O que precisa ser feito?";
          const sc = el("select");
          for (const [k, l] of DATA.colunas) if (k !== "descartado") sc.append(opcao(l, k, k === "a-fazer"));
          const sp = el("select");
          for (const p of ["", "P0", "P1", "P2", "P3"]) sp.append(opcao(p || "sem prioridade", p));
          const rotulo = (t, x) => form.append(el("label", "", t), x);
          rotulo("Título", ti); rotulo("Coluna", sc); rotulo("Prioridade", sp);
          lado.append(form);
          ti.value = ESTADO.rascunho.t; sc.value = ESTADO.rascunho.c; sp.value = ESTADO.rascunho.p;
          ti.oninput = sc.onchange = sp.onchange = () => { ESTADO.rascunho = { t: ti.value, c: sc.value, p: sp.value }; };
          const fechar = () => { ESTADO.rascunho = { t: "", c: "a-fazer", p: "" }; ESTADO.novo = false; ESTADO.sel = null; app.classList.remove("sel"); lado.replaceChildren(); };
          const criar = () => {
            const t = ti.value.trim();
            if (!t) { ti.focus(); return; }
            enviar({ op: "add", project: DATA.project, titulo: t, col: sc.value, prioridade: sp.value || null });
            fechar();
          };
          ti.onkeydown = (e) => { if (e.key === "Enter") criar(); };
          const acts = el("div", "acts");
          const ok = el("button", "pri", "Criar"); ok.onclick = criar;
          const no = el("button", "", "Cancelar"); no.onclick = fechar;
          acts.append(ok, no); lado.append(acts);
          setTimeout(() => ti.focus(), 30);
          return;
        }
        const k = cartao(ESTADO.sel);
        if (!k) { app.classList.remove("sel"); return; }
        const tags = el("div", "tags");
        tags.append(el("span", "cemv-chip", ROT[k.status]), el("span", "cemv-chip", k.tipo));
        if (k.orfao) tags.append(el("span", "cemv-chip warn", "órfão"));
        lado.append(tags, el("h3", "", limpar(k.titulo)));
        const linha = (a, b) => {
          const r = el("div", "fld");
          r.append(el("span", "", a));
          r.append(typeof b === "string" || b == null ? el("span", "", b || "—") : b);
          lado.append(r);
        };
        const sc = el("select");
        for (const [key, l] of DATA.colunas) sc.append(opcao(l, key, key === k.status));
        sc.onchange = () => enviar({ op: "move", project: k.projeto, id: k.id, col: sc.value });
        linha("Status", sc);
        const sp = el("select");
        for (const p of ["", "P0", "P1", "P2", "P3"]) sp.append(opcao(p || "sem prioridade", p, p === k.prioridade));
        sp.onchange = () => enviar({ op: "move", project: k.projeto, id: k.id, col: k.status, prioridade: sp.value });
        linha("Prioridade", sp);
        linha("Projeto", k.projeto);
        linha("Origem", k.origem && k.origem.nota ? k.origem.nota.replace(/\.md$/, "") + (k.origem.linha ? ", linha " + k.origem.linha : "") : "cartão manual");
        linha("Criado", k.criado); linha("Atualizado", k.atualizado);
        linha("Parado há", k.parado ? k.idade_dias + " dias" : k.status === "feito" ? "concluído" : "não está parado");
        const bi = el("input"); bi.value = (k.bloqueado_por || []).join(", "); bi.placeholder = "quem ou o quê";
        bi.onchange = () => enviar({ op: "move", project: k.projeto, id: k.id, col: k.status, bloqueado_por: bi.value });
        linha("Bloqueado por", bi);
        linha("Relacionadas", (k.relacionadas || []).join(", "));
        linha("Etiquetas", (k.etiquetas || []).map((t) => "#" + t).join(" "));
        linha("Modo", k.modo === "manual" ? "manual" : "derivado do checkbox");
        linha("Fonte do status", k.status_origem === "quadro" ? "decisão registrada" : "automático");
        linha("Situação", k.flag_texto || "—");
        const pz = el("input"); pz.type = "date"; pz.value = k.prazo || "";
        pz.onchange = () => enviar({ op: "prazo", project: k.projeto, id: k.id, prazo: pz.value });
        linha("Prazo", pz);
        const ss = el("select");
        for (const w of ["backlog", ...(DATA.semanas || [])]) ss.append(opcao(w === "backlog" ? "Backlog" : w + " (" + ((DATA.rotulos || {})[w] || "") + ")", w, w === (k.backlog ? "backlog" : k.semana_ef)));
        ss.disabled = fechado(k);
        ss.onchange = () => enviar({ op: "plan", project: k.projeto, id: k.id, semana: ss.value });
        linha("Semana", ss);
        linha("Surgiu em", k.surgiu || "documento vivo (sem semana)"); linha("Concluído em", k.feito_em || "—");
        linha("Responsável", k.responsavel);
        const acts = el("div", "acts");
        const abrir = el("button", "pri", "Abrir nota"); abrir.onclick = () => abrirNota(k);
        if (!(k.origem && k.origem.nota)) abrir.disabled = true;
        const grafoB = el("button", "", "Ver no grafo"); grafoB.onclick = () => C.grafo();
        if (!(k.origem && k.origem.nota)) grafoB.disabled = true;
        const desc = el("button", "", k.status === "descartado" ? "Restaurar" : "Descartar");
        desc.onclick = () => enviar({ op: "move", project: k.projeto, id: k.id, col: k.status === "descartado" ? "a-fazer" : "descartado" });
        acts.append(abrir, grafoB, desc); lado.append(acts);
        const fechar = el("button", "", "Fechar"); fechar.style.cssText = "margin-top:10px;width:100%";
        fechar.onclick = () => { ESTADO.sel = null; render(); };
        lado.append(fechar);
      }
      function abrirCartao(id, foco) {
        ESTADO.sel = id; ESTADO.novo = false; app.classList.add("sel"); render();
        if (foco) lado.querySelector("select")?.focus();
      }

      // ---- orquestração
      function render() {
        const todos = DATA.cartoes || [];
        if (!VISTAS.includes(ESTADO.view)) ESTADO.view = "calendario";
        garantirSemana();
        const v = ESTADO.view;
        chip.replaceChildren();
        if (unico) { const i = el("i"); i.style.background = C.cor(DATA.project); chip.append(i, document.createTextNode(DATA.project)); }
        else chip.textContent = "Todos os projetos";
        vistas.cols.style.display = v === "quadro" ? "flex" : "none";
        vistas.list.style.display = v === "lista" ? "block" : "none";
        vistas.overview.style.display = v === "projetos" ? "grid" : "none";
        vistas.cal.style.display = v === "calendario" ? "flex" : "none";
        vistas.agenda.style.display = v === "agenda" ? "flex" : "none";
        semanas.style.display = sprint.style.display = v === "calendario" ? "flex" : "none";
        novoBtn.style.display = unico ? "inline-flex" : "none";
        for (const n of Object.keys(botoesVista)) { botoesVista[n].style.display = VISTAS.includes(n) ? "" : "none"; botoesVista[n].classList.toggle("on", v === n); }
        filtros.style.display = v === "projetos" ? "none" : "flex";
        fj.parentElement.style.display = unico ? "none" : "";
        const pjs = DATA.projetos || [];
        if (fj.options.length !== pjs.length + 1) { fj.replaceChildren(opcao("Projeto: todos", ""), ...pjs.map((p) => opcao(p, p))); fj.value = ESTADO.proj; }
        const tags = [...new Set(todos.flatMap((k) => k.etiquetas || []))].sort();
        if (fe.options.length !== tags.length + 1) { fe.replaceChildren(opcao("Etiqueta: todas", ""), ...tags.map((t) => opcao("#" + t, t))); fe.value = ESTADO.tag; }
        const vis = todos.filter(visivel);
        const abertos = todos.filter((k) => !fechado(k)).length;
        const filtrando = ESTADO.q || ESTADO.prio || ESTADO.tipo || ESTADO.tag || ESTADO.sit || ESTADO.proj;
        cnt.textContent = abertos + " abertos" + (filtrando ? " · " + vis.length + " no filtro" : "");
        const nAv = [ESTADO.tipo, ESTADO.tag, ESTADO.sit, ESTADO.proj].filter(Boolean).length;
        maisBtn.textContent = nAv ? "Mais filtros · " + nAv : "Mais filtros";
        maisBtn.classList.toggle("pri", nAv > 0);
        limparBtn.style.display = filtrando ? "inline-flex" : "none";
        const velhos = unico && v === "quadro" ? todos.filter((k) => k.status === "triagem" && k.idade_dias >= DATA.triagem_dias) : [];
        banner.classList.toggle("show", velhos.length > 0);
        if (velhos.length) {
          bt.replaceChildren(el("b", "", String(velhos.length)), document.createTextNode(" " + (velhos.length === 1 ? "cartão em Triagem tem" : "cartões em Triagem têm") + " mais de " + DATA.triagem_dias + " dias. A maioria costuma ser caixa esquecida em devtrack antigo."));
          bdisc.onclick = async () => {
            if (await C.confirmar(`Descartar ${velhos.length} cartões de ${DATA.project}? Eles vão para a coluna Descartado do quadro (reversível). As notas de origem ficam intactas e o quadro.md anterior ganha backup.`, "Descartar")) {
              enviar({ op: "discard-old", project: DATA.project, days: DATA.triagem_dias, n: velhos.length });
            }
          };
        }
        if (v === "projetos") { desenharProjetos(); cnt.textContent = Object.keys(DATA.resumo || {}).length + " projetos"; }
        else if (v === "calendario") { desenharSemanas(todos); desenharSprint(todos); desenharCalendario(vis); }
        else if (v === "agenda") desenharAgenda(vis);
        else if (v === "lista") desenharLista(vis);
        else desenharKanban(vis, todos);
        desenharGaveta();
      }

      // ---- eventos
      maisBtn.onclick = () => { pop.classList.toggle("show"); };
      f.oninput = (e) => { ESTADO.q = e.target.value.trim().toLowerCase(); render(); };
      fp.onchange = (e) => { ESTADO.prio = e.target.value; render(); };
      ft.onchange = (e) => { ESTADO.tipo = e.target.value; render(); };
      fe.onchange = (e) => { ESTADO.tag = e.target.value; render(); };
      fs.onchange = (e) => { ESTADO.sit = e.target.value; render(); };
      fj.onchange = (e) => { ESTADO.proj = e.target.value; render(); };
      limparBtn.onclick = () => { ESTADO.q = ESTADO.prio = ESTADO.tipo = ESTADO.tag = ESTADO.sit = ESTADO.proj = ""; f.value = ""; for (const s of [fp, ft, fe, fs, fj]) s.value = ""; render(); };
      novoBtn.onclick = () => { ESTADO.novo = true; ESTADO.sel = null; app.classList.add("sel"); desenharGaveta(); };
      const fora = (e) => { if (!pop.contains(e.target) && e.target !== maisBtn) pop.classList.remove("show"); };
      document.addEventListener("mousedown", fora);
      const teclas = (ev) => {
        if (!app.isConnected) { window.removeEventListener("keydown", teclas); document.removeEventListener("mousedown", fora); return; }
        const digitando = /^(INPUT|SELECT|TEXTAREA)$/.test((ev.target || {}).tagName || "");
        if (ev.key === "Escape") {
          if (pop.classList.contains("show")) { pop.classList.remove("show"); return; }
          if (digitando) { ev.target.blur(); return; }
          if (ESTADO.sel || ESTADO.novo) { ESTADO.sel = null; ESTADO.novo = false; app.classList.remove("sel"); render(); }
          return;
        }
        if (digitando || ev.ctrlKey || ev.metaKey || ev.altKey) return;
        if (ev.key === "n" && unico) { ev.preventDefault(); novoBtn.click(); }
        else if (ev.key === "/") { ev.preventDefault(); f.focus(); }
        else if (ev.key === "l" && unico) { ESTADO.view = ESTADO.view === "quadro" ? "lista" : "quadro"; render(); }
        else if (ev.key === "c") { ESTADO.view = "calendario"; render(); }
        else if (ev.key === "a") { ESTADO.view = "agenda"; render(); }
      };
      window.addEventListener("keydown", teclas);
      if (ESTADO.sel && !cartao(ESTADO.sel)) ESTADO.sel = null;
      if (ESTADO.sel) app.classList.add("sel");
      render();
    },
  });
})();
