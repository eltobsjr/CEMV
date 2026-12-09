// SPDX-License-Identifier: GPL-3.0-or-later
// Aba Início: "onde estou e o que faço agora" do projeto escolhido.
(() => {
  const C = window.CEMV;
  if (!C) return;
  const { el } = C;
  C.registrar("Início", {
    precisaProjeto: true,
    async mostrar(raiz, projeto, vivo) {
      const d = await C.invoke("cemv_inicio", { projeto });
      if (!vivo()) return;
      const caixa = el("div");
      caixa.style.cssText = "max-width:820px;margin:0 auto;width:100%";
      const cartao = (titulo) => {
        const c = el("div", "cemv-cartao");
        c.style.cssText = "padding:18px 20px;margin-bottom:14px;border-radius:14px;background:var(--panel)";
        const h = el("div", "cemv-mut", titulo);
        h.style.cssText = "font-size:12px;font-weight:600;text-transform:uppercase;letter-spacing:.04em;margin-bottom:8px";
        c.append(h);
        return c;
      };
      const t = el("h2", "", d.projeto);
      t.style.margin = "0 0 14px";
      caixa.append(t);
      const agora = cartao("O que faço agora");
      const txt = el("div", "", d.agora.texto);
      txt.style.cssText = "font-size:18px;font-weight:600";
      agora.append(txt);
      if (d.agora.pagina) {
        const b = el("button", "pri", "Ir para " + d.agora.pagina);
        b.style.marginTop = "12px";
        b.onclick = () => C.ir(d.agora.pagina);
        agora.append(b);
      }
      caixa.append(agora);
      if (d.onde.length) {
        const o = cartao("Onde estou");
        const ul = el("ul");
        ul.style.cssText = "margin:0;padding-left:18px";
        for (const l of d.onde) ul.append(el("li", "", l));
        o.append(ul);
        caixa.append(o);
      }
      raiz.append(caixa);
    },
  });
})();
