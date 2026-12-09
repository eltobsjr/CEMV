// SPDX-License-Identifier: GPL-3.0-or-later
// Telas do CEMV: Início, Quadro e Specs, só leitura. Tudo entra por textContent.
(() => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) return;
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined) e.textContent = text;
    return e;
  };
  const botao = el("button", "", "CEMV");
  botao.id = "cemv-botao";
  const tela = el("div");
  tela.id = "cemv-tela";
  tela.hidden = true;
  const barra = el("div", "cemv-barra");
  const projeto = el("select");
  const abas = ["Início", "Quadro", "Specs"].map((n) => el("button", "", n));
  const fechar = el("button", "", "Fechar");
  const grafo = el("button", "", "Grafo dos projetos");
  const corpo = el("div", "cemv-corpo");
  barra.append(projeto, ...abas, grafo, fechar);
  tela.append(barra, corpo);
  document.body.append(botao, tela);

  let dados = null, aba = 0;
  function desenhar() {
    abas.forEach((b, i) => b.classList.toggle("ativa", i === aba));
    corpo.replaceChildren();
    if (!dados) return;
    if (aba === 0) corpo.append(el("pre", "", dados.inicio));
    if (aba === 1) {
      const q = el("div", "cemv-quadro");
      for (const c of dados.colunas) {
        const col = el("div", "cemv-coluna");
        col.append(el("h3", "", `${c.rotulo} (${c.total})`), ...c.cartoes.map((t) => el("div", "cemv-cartao", t)));
        q.append(col);
      }
      corpo.append(q);
    }
    if (aba === 2) {
      if (!dados.specs.length) corpo.append(el("p", "", "Nenhuma spec neste projeto."));
      for (const s of dados.specs) {
        corpo.append(el("h3", "", s.titulo));
        for (const c of s.criterios) corpo.append(el("div", "cemv-cartao", `${c.ca} · ${c.situacao} · ${c.criterio}`));
      }
    }
  }
  const erro = (e) => corpo.replaceChildren(el("p", "", String(e)));
  async function carregar() {
    dados = null;
    corpo.replaceChildren(el("p", "", "Carregando…"));
    const pedido = projeto.value;
    try {
      const d = await invoke("cemv_projeto", { projeto: pedido });
      if (pedido === projeto.value) { dados = d; desenhar(); }
    } catch (e) { erro(e); }
  }
  botao.onclick = async () => {
    tela.hidden = false;
    corpo.replaceChildren(el("p", "", "Indexando…"));
    try {
      const nomes = await invoke("cemv_projetos");
      const antes = projeto.value;
      projeto.replaceChildren(...nomes.map((n) => el("option", "", n)));
      if (nomes.includes(antes)) projeto.value = antes;
      if (nomes.length) await carregar(); else erro("Nenhum vault encontrado.");
    } catch (e) { erro(e); }
  };
  grafo.onclick = async () => {
    try {
      const path = await invoke("cemv_mapa");
      await invoke("open_vault_window", { path, replace: false });
    } catch (e) { erro(e); }
  };
  fechar.onclick = () => { tela.hidden = true; };
  projeto.onchange = carregar;
  abas.forEach((b, i) => { b.onclick = () => { aba = i; desenhar(); }; });
})();
