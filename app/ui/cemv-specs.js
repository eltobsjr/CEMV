// SPDX-License-Identifier: GPL-3.0-or-later
(() => {
  const C = window.CEMV;
  if (!C) return;
  C.registrar("Specs", {
    precisaProjeto: true,
    async mostrar(raiz, projeto, vivo) {
      const d = await C.invoke("cemv_projeto", { projeto });
      if (!vivo()) return;
      if (!d.specs.length) raiz.append(C.el("p", "cemv-msg", "Nenhuma spec neste projeto."));
      for (const s of d.specs) {
        raiz.append(C.el("h3", "", s.titulo));
        for (const c of s.criterios) raiz.append(C.el("div", "cemv-cartao", `${c.ca} · ${c.situacao} · ${c.criterio}`));
      }
    },
  });
})();
