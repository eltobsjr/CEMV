// SPDX-License-Identifier: GPL-3.0-or-later
// Aba Notas: busca em todos os projetos (ou num só) e leitura da nota. Só lê; nada é gravado no vault.
// O markdown é desenhado por nós, nó a nó (sem innerHTML): o texto da nota nunca vira HTML.
(() => {
  const C = window.CEMV;
  if (!C) return;
  const { el, invoke } = C;
  const ESTADO = { q: "", escopo: "todos", inativas: false, atual: null };

  function inline(texto, links, abrir) {
    const frag = document.createDocumentFragment();
    const re = /(`[^`]+`)|(\*\*[^*]+\*\*)|(\[\[[^\]]+\]\])|(\[[^\]]+\]\([^)]+\))|(\*[^*\s][^*]*\*)/g;
    let i = 0, m;
    while ((m = re.exec(texto))) {
      if (m.index > i) frag.append(texto.slice(i, m.index));
      const t = m[0];
      if (m[1]) frag.append(el("code", "", t.slice(1, -1)));
      else if (m[2]) frag.append(el("b", "", t.slice(2, -2)));
      else if (m[5]) frag.append(el("i", "", t.slice(1, -1)));
      else if (m[3]) {
        const [alvo, rotulo] = t.slice(2, -2).split("|");
        const chave = alvo.split("#")[0].trim().split("/").pop().replace(/\.md$/, "").toLowerCase();
        const id = links[chave];
        const a = el("a", "", (rotulo || alvo).trim());
        a.style.cssText = "color:var(--ac);cursor:" + (id ? "pointer" : "default") + ";text-decoration:" + (id ? "underline" : "none");
        if (id) { a.tabIndex = 0; a.onclick = () => abrir(id); a.onkeydown = (e) => { if (e.key === "Enter") abrir(id); }; }
        else a.title = "nota não encontrada neste vault";
        frag.append(a);
      } else if (m[4]) {
        const [, rotulo, url] = /\[([^\]]+)\]\(([^)]+)\)/.exec(t);
        const s = el("span", "", rotulo); s.title = url; s.style.textDecoration = "underline dotted"; frag.append(s);
      }
      i = m.index + t.length;
    }
    if (i < texto.length) frag.append(texto.slice(i));
    return frag;
  }

  function markdown(texto, links, abrir) {
    const raiz = el("div", "nota-corpo");
    raiz.style.cssText = "max-width:68ch;line-height:1.6;font-size:15px";
    const ls = texto.replace(/\r\n?/g, "\n").split("\n");
    let i = 0, lista = null;
    const fechaLista = () => { lista = null; };
    while (i < ls.length) {
      const l = ls[i];
      if (/^```/.test(l)) {
        fechaLista();
        const cod = [];
        i++;
        while (i < ls.length && !/^```/.test(ls[i])) cod.push(ls[i++]);
        i++;
        const pre = el("pre", "", cod.join("\n"));
        pre.style.cssText = "background:var(--chip);padding:10px 12px;border-radius:8px;overflow:auto;font:13px/1.45 ui-monospace,monospace";
        raiz.append(pre);
        continue;
      }
      let m;
      if ((m = /^(#{1,6})\s+(.*)$/.exec(l))) {
        fechaLista();
        const h = el("h" + Math.min(m[1].length + 1, 6));
        h.append(inline(m[2], links, abrir));
        h.style.margin = "18px 0 6px";
        raiz.append(h);
      } else if ((m = /^\s*([-*+]|\d+\.)\s+(?:\[( |x|X)\]\s+)?(.*)$/.exec(l))) {
        const ordenada = /\d/.test(m[1]);
        if (!lista) { lista = el(ordenada ? "ol" : "ul"); lista.style.cssText = "margin:6px 0;padding-left:22px"; raiz.append(lista); }
        const li = el("li");
        if (m[2] !== undefined) li.append(m[2] === " " ? "☐ " : "☑ ");
        li.append(inline(m[3], links, abrir));
        lista.append(li);
      } else if (/^>\s?/.test(l)) {
        fechaLista();
        const q = el("blockquote");
        q.style.cssText = "margin:8px 0;padding:2px 12px;border-left:3px solid var(--bd);color:var(--mut)";
        q.append(inline(l.replace(/^>\s?/, ""), links, abrir));
        raiz.append(q);
      } else if (/^\s*\|/.test(l)) {
        fechaLista();
        const linhas = [];
        while (i < ls.length && /^\s*\|/.test(ls[i])) linhas.push(ls[i++]);
        i--;
        const t = el("table", "cemv-tabela");
        linhas.filter((x) => !/^\s*\|[\s:|-]+\|?\s*$/.test(x)).forEach((x, n) => {
          const tr = el("tr");
          for (const cel of x.trim().replace(/^\||\|$/g, "").split("|")) { const c = el(n === 0 ? "th" : "td"); c.append(inline(cel.trim(), links, abrir)); tr.append(c); }
          t.append(tr);
        });
        raiz.append(t);
      } else if (/^\s*(-{3,}|\*{3,})\s*$/.test(l)) {
        fechaLista();
        raiz.append(el("hr"));
      } else if (l.trim() === "") {
        fechaLista();
      } else {
        fechaLista();
        const p = el("p");
        p.style.margin = "6px 0";
        p.append(inline(l, links, abrir));
        raiz.append(p);
      }
      i++;
    }
    return raiz;
  }

  C.registrar("Notas", {
    async mostrar(raiz, projeto, vivo) {
      raiz.style.cssText += ";padding:0;flex-direction:row;overflow:hidden";
      if (C.arg) { ESTADO.atual = C.arg; C.arg = null; }
      const esq = el("div");
      esq.style.cssText = "width:340px;flex:none;display:flex;flex-direction:column;gap:8px;padding:12px;border-right:1px solid var(--bd);min-height:0";
      const dir = el("div");
      dir.style.cssText = "flex:1;min-width:0;overflow:auto;padding:16px 24px";
      raiz.append(esq, dir);

      const busca = el("input"); busca.type = "text"; busca.placeholder = "Buscar nas notas"; busca.value = ESTADO.q; busca.spellcheck = false;
      const escopo = el("select");
      const opcoes = projeto ? [["projeto", "em " + projeto], ["outros", "fora de " + projeto], ["todos", "em todos os projetos"]] : [["todos", "em todos os projetos"]];
      for (const [v, t] of opcoes) { const o = el("option", "", t); o.value = v; escopo.append(o); }
      escopo.value = opcoes.some((o) => o[0] === ESTADO.escopo) ? ESTADO.escopo : opcoes[0][0];
      const rotInativas = el("label"); rotInativas.style.cssText = "font-size:13px;display:flex;gap:6px;align-items:center";
      const cx = el("input"); cx.type = "checkbox"; cx.checked = ESTADO.inativas; cx.style.height = "auto";
      rotInativas.append(cx, document.createTextNode("incluir notas inativas"));
      const contagem = el("div", "cemv-mut"); contagem.style.fontSize = "13px";
      const lista = el("div"); lista.style.cssText = "flex:1;overflow:auto;display:flex;flex-direction:column;gap:6px";
      esq.append(busca, escopo, rotInativas, contagem, lista);

      let pedido = 0;
      async function procurar() {
        const meu = ++pedido;
        ESTADO.q = busca.value; ESTADO.escopo = escopo.value; ESTADO.inativas = cx.checked;
        try {
          const r = await invoke("cemv_notas_buscar", { consulta: busca.value, escopo: escopo.value, projeto, inativas: cx.checked });
          if (meu !== pedido || !vivo()) return;
          const onde = escopo.selectedOptions[0].textContent;
          contagem.textContent = busca.value.trim()
            ? (r.total ? r.total + " resultado(s) " + onde : "Nada encontrado para “" + busca.value.trim() + "” " + onde)
            : r.total + " nota(s) recentes " + onde;
          lista.replaceChildren();
          for (const n of r.notas) {
            const b = el("button");
            b.style.cssText = "height:auto;flex-direction:column;align-items:flex-start;text-align:left;white-space:normal;padding:8px 10px;gap:4px" + (n.id === ESTADO.atual ? ";outline:2px solid var(--ac)" : "");
            b.append(el("span", "", n.title));
            const meta = el("span", "cemv-mut", [n.project, n.tipo || n.kind, n.data].filter(Boolean).join(" · ") + (n.sens === "alta" ? " · Sensível" : "") + (n.inativa ? " · inativa" : ""));
            meta.style.fontSize = "12px";
            b.append(meta);
            if (n.trecho) { const s = el("span", "cemv-mut", n.trecho); s.style.fontSize = "12px"; b.append(s); }
            b.onclick = () => abrir(n.id);
            lista.append(b);
          }
        } catch (e) { if (meu === pedido) contagem.textContent = String(e); }
      }
      async function abrir(id) {
        ESTADO.atual = id;
        try {
          const n = await invoke("cemv_nota", { id });
          if (!vivo()) return;
          dir.replaceChildren();
          const h = el("h2", "", n.title); h.style.margin = "0 0 4px";
          const m = el("div", "cemv-mut", [n.project, n.rel, n.tipo || n.kind, n.data].filter(Boolean).join(" · ") + (n.sens === "alta" ? " · Sensível" : ""));
          m.style.cssText = "font-size:13px;margin-bottom:14px";
          dir.append(h, m, markdown(n.texto, n.links, abrir));
          dir.scrollTop = 0;
        } catch (e) { dir.replaceChildren(el("p", "cemv-msg", String(e))); }
      }
      let t = 0;
      busca.oninput = () => { clearTimeout(t); t = setTimeout(procurar, 200); };
      escopo.onchange = cx.onchange = procurar;
      dir.append(el("p", "cemv-msg", "Escolha uma nota à esquerda."));
      await procurar();
      if (ESTADO.atual) abrir(ESTADO.atual);
    },
  });
})();
