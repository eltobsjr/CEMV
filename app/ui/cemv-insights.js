// SPDX-License-Identifier: GPL-3.0-or-later
// Aba Insights: retrato do que está vivo e do que está parado (só leitura).
(() => {
  const C = window.CEMV;
  if (!C) return;
  const { el } = C;
  const KC = { decisao: "var(--ac)", devtrack: "var(--mut)", feature: "var(--ok)", rfc: "var(--kind)", postmortem: "var(--err)", analise: "var(--warn)", release: "var(--chip-fg)" };
  const KL = { decisao: "decisões", devtrack: "devtracks", feature: "features", rfc: "RFCs", postmortem: "postmortems", analise: "análises", release: "releases" };

  C.registrar("Insights", {
    async mostrar(raiz, projeto, vivo) {
      const D = await C.invoke("cemv_insights", { projeto });
      if (!vivo()) return;
      raiz.append(el("h2", "", "Insights"), el("p", "cemv-mut", "Desde " + D.desde + " · itens parados = em aberto há mais de " + D.dias_parado + " dias"));
      const grade = el("div");
      grade.style.cssText = "display:grid;grid-template-columns:repeat(auto-fit,minmax(420px,1fr));gap:14px";
      raiz.append(grade);
      const cartao = (titulo, porque) => {
        const c = el("div");
        c.style.cssText = "background:var(--panel);border-radius:14px;padding:18px 20px";
        const h = el("h3", "", titulo); h.style.margin = "0 0 4px";
        const p = el("p", "cemv-mut", porque); p.style.cssText = "margin:0 0 12px;font-size:13px";
        c.append(h, p);
        grade.append(c);
        return c;
      };
      const ok = (t) => { const d = el("div", "", t); d.style.color = "var(--ok)"; return d; };
      const aviso = (t, cls) => { const d = el("div", "", t); d.style.cssText = "padding:6px 0;border-bottom:1px solid var(--bd);font-size:13px"; if (cls) d.style.color = cls; return d; };
      const barra = (partes, maxLargura) => {
        const b = el("div");
        b.style.cssText = "display:flex;height:10px;border-radius:5px;overflow:hidden;background:var(--bg);flex:1;max-width:" + maxLargura + "%";
        for (const [n, cor] of partes) { const s = el("span"); s.style.cssText = "display:block;height:100%;flex:" + n + ";background:" + cor; b.append(s); }
        return b;
      };
      const linhaBarra = (nome, partes, total, max) => {
        const r = el("div");
        r.style.cssText = "display:flex;align-items:center;gap:12px;padding:6px 0;border-bottom:1px solid var(--bd)";
        const n = el("span", "", nome); n.style.cssText = "width:150px;flex:none;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-weight:500";
        const v = el("span", "cemv-mut", String(total)); v.style.cssText = "width:44px;text-align:right;flex:none";
        const area = el("div"); area.style.flex = "1"; area.append(barra(partes, total / max * 100));
        r.append(n, area, v);
        return r;
      };

      { // atividade
        const c = cartao("Atividade por projeto", "Notas de trabalho criadas no período: onde o esforço está indo.");
        const max = Math.max(1, ...D.atividade.map((r) => r.total));
        const usados = [...new Set(D.atividade.flatMap((r) => Object.keys(r.tipos)))];
        const leg = el("div"); leg.style.cssText = "display:flex;gap:14px;flex-wrap:wrap;margin-bottom:10px;font-size:12px";
        for (const k of usados) {
          const s = el("span"); const i = el("i");
          i.style.cssText = "display:inline-block;width:10px;height:10px;border-radius:3px;margin-right:6px;background:" + (KC[k] || "var(--mut)");
          s.append(i, document.createTextNode(KL[k] || k)); leg.append(s);
        }
        c.append(leg);
        if (!D.atividade.length) c.append(ok("Nenhuma atividade no período."));
        for (const r of D.atividade.slice(0, 12)) c.append(linhaBarra(r.projeto, Object.entries(r.tipos).map(([k, n]) => [n, KC[k] || "var(--mut)"]), r.total, max));
      }
      { // prazos
        const P = D.prazos || { atrasados: 0, hoje: 0, chegando: 0, sem_prazo: 0, lista: [] };
        const c = cartao("Prazos", 'Só tarefa com prazo atrasa. Dentro do prazo não é atrasada; "chegando" usa a janela de alerta do projeto (3 dias por padrão).');
        const l = el("div"); l.style.cssText = "display:flex;gap:14px;flex-wrap:wrap;margin-bottom:10px;font-size:13px";
        for (const [k, rot, cor] of [["atrasados", "atrasados", "var(--err)"], ["hoje", "vencem hoje", "var(--warn)"], ["chegando", "chegando", "var(--warn)"], ["sem_prazo", "sem prazo", "var(--mut)"]]) {
          const s = el("span", "", P[k] + " " + rot); s.style.color = cor; l.append(s);
        }
        c.append(l);
        if (!P.lista.length) c.append(ok("Nada atrasado, vencendo hoje ou chegando."));
        for (const r of P.lista) c.append(aviso(r.projeto + " · " + r.titulo + " · " + r.texto + (r.prazo ? " (" + r.prazo + ")" : "")));
      }
      { // parados
        const c = cartao("Itens em aberto parados", 'Caixas "- [ ]" abertas há muito tempo, já sem pergunta, frase de estado, repetido e sem-sinal (ocultos: ' + (D.total_ocultos || 0) + "). O que tem prazo não entra: quem avisa é a flag.");
        const n = el("div", "", String(D.total_parados)); n.style.cssText = "font-size:30px;font-weight:700;color:var(--warn)";
        c.append(n);
        const ent = Object.entries(D.parados_por_projeto);
        const max = Math.max(1, ...ent.map((e) => e[1]));
        if (!ent.length) c.append(ok("Nada parado. Tudo em dia."));
        for (const [p, q] of ent.slice(0, 10)) c.append(linhaBarra(p, [[1, C.cor(p)]], q, max));
      }
      { // quietos
        const c = cartao("Projetos sem devtrack há mais de 30 dias", "Candidatos a um /cemv-devtrack ou a ficarem de fora do dia a dia.");
        if (!D.projetos_sem_devtrack.length) c.append(ok("Todos os projetos têm devtrack recente."));
        for (const r of D.projetos_sem_devtrack) c.append(aviso(r.projeto + " · último devtrack em " + r.ultimo));
      }
      { // quadro
        const q = D.quadro;
        const c = cartao("Saúde do quadro", "Cartões órfãos (origem sumiu) e cartões em Fazendo ou Bloqueado há tempo demais.");
        if (!q.orfaos.length && !q.parados.length) c.append(ok("Nenhum cartão órfão ou esquecido em andamento."));
        for (const [k, rot, cor] of [["orfaos", "Órfãos", "var(--err)"], ["parados", "Em andamento há muito tempo", "var(--warn)"]]) {
          if (!q[k].length) continue;
          const h = el("div", "", rot + " (" + q[k].length + ")"); h.style.cssText = "margin:8px 0 4px;font-size:12px;color:" + cor; c.append(h);
          for (const x of q[k].slice(0, 8)) c.append(aviso(x.projeto + " · " + x.status + " · " + x.titulo));
        }
      }
      { // recall
        const R = D.recall;
        const c = cartao("Recall: o que a busca devolve", "Vem do log local de uso, que nunca guarda o texto das buscas. Voltar numa busca não prova que a nota serviu; buscas vazias são o piso do que falha.");
        if (!R) c.append(ok("Ainda sem log de uso: ele nasce na primeira busca ou abertura de sessão."));
        else {
          const l = el("div"); l.style.cssText = "display:flex;gap:14px;flex-wrap:wrap;margin-bottom:10px;font-size:13px";
          const itens = [[R.registros + " consultas desde " + (R.desde || "?"), ""],
            [R.buscas ? R.buscas_vazias + " de " + R.buscas + " buscas vazias (" + R.pct_vazias + "%)" : "nenhuma busca ainda", R.pct_vazias > 20 ? "var(--err)" : ""],
            [R.nunca_voltaram + " de " + R.ativas + " notas com mais de " + R.carencia_dias + " dias nunca voltaram (" + R.pct_nunca + "%)", R.pct_nunca > 50 ? "var(--warn)" : ""]];
          for (const [t, cor] of itens) { const s = el("span", "", t); if (cor) s.style.color = cor; l.append(s); }
          c.append(l);
          const ent = Object.entries(R.por_comando);
          const max = Math.max(1, ...ent.map((e) => e[1]));
          for (const [k, q] of ent.slice(0, 8)) c.append(linhaBarra(k, [[1, "var(--ac)"]], q, max));
          if (R.buscas && R.pct_vazias > 20) c.append(aviso("Mais de 20% das buscas voltaram vazias: vale rever as palavras que você usa e as notas que faltam.", "var(--err)"));
        }
      }
      { // contradições
        const c = cartao("Contradições declaradas", "Notas ativas que se contradizem e ainda não foram resolvidas.");
        if (!D.contradicoes.length) c.append(ok("Nenhuma contradição declarada."));
        for (const r of D.contradicoes.slice(0, 10)) c.append(aviso(r.de + "  contradiz  " + r.para));
      }
    },
  });
})();
