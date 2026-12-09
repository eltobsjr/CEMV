// SPDX-License-Identifier: GPL-3.0-or-later
// Aba Specs: critérios, situação, última prova, fila "reconferir" e Verificar. Só roda o comando que o dono aprovou
// (texto exato no diálogo); passo manual nunca roda. A saída chega ao vivo pelo evento `cemv-spec-linha`.
(() => {
  const C = window.CEMV;
  if (!C) return;
  const { el, invoke } = C;
  const ROT = { pendente: "pendente", "em-progresso": "em progresso", provado: "provado", reconferir: "reconferir", "sem-prova": "sem prova", manual: "manual", descartado: "descartado" };
  let saida = "", ouvinte = null;

  C.registrar("Specs", {
    async mostrar(raiz, projeto, vivo) {
      const D = await invoke("cemv_specs", { projeto });
      if (!vivo()) return;
      raiz.append(el("h2", "", "Specs"), el("p", "cemv-mut", "Critérios, situação e última prova. Verificar roda só o comando que você aprovar; passo manual nunca roda."));
      const out = el("pre", "specs-saida");
      out.style.cssText = "font:12px/1.45 ui-monospace,monospace;background:var(--chip);border-radius:10px;padding:12px;max-height:260px;overflow:auto;margin:8px 0;display:none";
      const mostrarSaida = () => { out.style.display = "block"; out.textContent = saida; out.scrollTop = out.scrollHeight; };
      if (saida) mostrarSaida();
      raiz.append(out);
      const linha = (ca, ln) => { saida += (ca ? ca + "  " : "") + ln + "\n"; if (out.isConnected) mostrarSaida(); };

      if (!ouvinte && window.__TAURI__?.event?.listen) {
        ouvinte = window.__TAURI__.event.listen("cemv-spec-linha", (e) => window.CEMV_SPECS_LINHA && window.CEMV_SPECS_LINHA(e.payload.ca, e.payload.linha));
      }
      window.CEMV_SPECS_LINHA = linha;

      let rodando = false;
      async function verificar(proj, rel, ca) {
        if (rodando) { C.aviso("Já há uma verificação rodando.", true); return; }
        saida = ""; mostrarSaida();
        try {
          const p = await invoke("cemv_specs_pendencias", { projeto: proj, rel, ca: ca || null });
          let modo = "normal";
          if (p.pendencias.length) {
            const opcoes = [{ valor: "uma", rotulo: "Rodar só desta vez" }];
            if (p.pode_guardar) opcoes.push({ valor: "aprovar", rotulo: "Aprovar e rodar", pri: true });
            modo = await C.escolher("Aprovar o comando exato?\n\n" + p.texto, opcoes);
            if (!modo) { linha("", "Nada foi rodado."); return; }
          }
          rodando = true;
          linha("", "Verificando " + rel.split("/").pop() + (ca ? " (" + ca + ")" : "") + "…");
          const res = await invoke("cemv_specs_verificar", { projeto: proj, rel, ca: ca || null, modo });
          const cont = {};
          for (const r of res) {
            cont[r.resultado] = (cont[r.resultado] || 0) + 1;
            if (["falhou", "tempo-esgotado", "erro"].includes(r.resultado)) linha(r.ca || "", r.resultado + ": " + (r.trecho || r.motivo || "") + "  (log: " + (r.log || "—") + ")");
            else if (r.resultado === "aviso") linha("", r.motivo || "");
          }
          linha("", "Fim: " + Object.entries(cont).map(([k, v]) => v + " " + k).join(", "));
          rodando = false;
          if (vivo()) { const guardada = saida; C.recarregar().then(() => { saida = guardada; }); }
        } catch (e) { rodando = false; linha("", "Recusado: " + String(e)); }
      }
      async function abrir(proj) {
        try { await invoke("open_vault_window", { path: await invoke("cemv_vault", { projeto: proj }), replace: false }); }
        catch (e) { C.aviso(String(e), true); }
      }

      if (D.reconferir.length) {
        const f = el("div", "cemv-cartao");
        f.append(el("h3", "", "Reconferir (" + D.reconferir.length + ")"));
        for (const r of D.reconferir) {
          const it = el("div");
          it.append(el("b", "", r.ca + " "), el("span", "", r.criterio + " · " + r.spec + (r.mudaram.length ? " · mudou: " + r.mudaram.join(", ") : r.motivo ? " · " + r.motivo : "")), document.createTextNode(" "));
          const b = el("button", "pri", "Verificar"); b.onclick = () => verificar(r.projeto, r.rel, r.ca);
          it.append(b); f.append(it);
        }
        raiz.append(f);
      }
      if (!D.specs.length) { raiz.append(el("p", "cemv-msg", "Nenhuma spec com tabela de critérios (Critério | Verificação | Status) neste projeto.")); return; }
      for (const s of D.specs) {
        const card = el("div", "cemv-cartao");
        const h = el("h3", "", s.titulo + " ");
        h.append(el("span", "cemv-mut", s.projeto + " · " + s.rel + " "));
        const vb = el("button", "pri", "Verificar"); vb.onclick = () => verificar(s.projeto, s.rel, null);
        const ab = el("button", "", "Abrir"); ab.onclick = () => abrir(s.projeto);
        h.append(vb, document.createTextNode(" "), ab);
        card.append(h);
        const t = el("table", "cemv-tabela"), hr = el("tr");
        for (const x of ["CA", "Critério", "Verificação", "Situação", "Última prova"]) hr.append(el("th", "", x));
        t.append(hr);
        for (const cr of s.criterios) {
          const tr = el("tr");
          tr.append(el("td", "", cr.ca), el("td", "", cr.criterio));
          const tv = el("td");
          if (cr.comando) tv.append(el("code", "", cr.comando)); else tv.append(el("span", "cemv-mut", cr.verificacao || "—"));
          if (cr.aprovacao && cr.comando) tv.append(el("div", "cemv-mut", cr.aprovacao));
          tr.append(tv);
          tr.append(el("td", "", (ROT[cr.situacao] || cr.situacao) + (cr.motivo ? " (" + cr.motivo + ")" : "")));
          const p = cr.prova;
          tr.append(el("td", "cemv-mut", p ? p.resultado + " em " + (p.data || "").slice(0, 16).replace("T", " ") + (p.commit ? " · " + p.commit : "") : "—"));
          t.append(tr);
        }
        card.append(t);
        raiz.append(card);
      }
    },
  });
})();
