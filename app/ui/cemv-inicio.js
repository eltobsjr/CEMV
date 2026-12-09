// SPDX-License-Identifier: GPL-3.0-or-later
(() => {
  const C = window.CEMV;
  if (!C) return;
  C.registrar("Início", {
    precisaProjeto: true,
    async mostrar(raiz, projeto, vivo) {
      const d = await C.invoke("cemv_projeto", { projeto });
      if (vivo()) raiz.append(C.el("pre", "", d.inicio));
    },
  });
})();
