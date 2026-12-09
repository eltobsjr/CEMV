// SPDX-License-Identifier: GPL-3.0-or-later
// CEMV no app: a moldura (botão, projeto, abas, aviso, confirmação). Cada aba se registra em `CEMV.registrar` (cemv-*.js).
// Tudo que vem do motor entra por textContent; nenhum script inline (o CSP do app proíbe).
(() => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) return;
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text !== undefined && text !== null) e.textContent = text;
    return e;
  };
  const CORES = ["#8aadf4", "#a6da95", "#eed49f", "#f5a97f", "#ed8796", "#c6a0f6", "#8bd5ca", "#f5bde6", "#91d7e3", "#b7bdf8"];
  const abas = [];
  let nomes = [], atual = null, seq = 0;

  const botao = el("button", "", "CEMV");
  botao.id = "cemv-botao";
  const tela = el("div");
  tela.id = "cemv-tela";
  tela.hidden = true;
  const barra = el("div", "cemv-barra");
  const projeto = el("select");
  projeto.setAttribute("aria-label", "Projeto");
  const grupoAbas = el("span");
  grupoAbas.style.display = "contents";
  const grafo = el("button", "", "Grafo dos projetos");
  grafo.title = "Filtros na busca do grafo: tag:#tipo-devtrack (tipo), path:\"projeto/\" (projeto), tag:#entre-projetos (só ligações entre projetos). Órfãs e vizinhança: opções do grafo e grafo local.";
  const fechar = el("button", "", "Fechar");
  barra.append(projeto, grupoAbas, el("span", "esp"), grafo, fechar);
  const corpo = el("div", "cemv-corpo");
  const avisoEl = el("div");
  avisoEl.id = "cemv-aviso";
  avisoEl.setAttribute("role", "status");
  const modal = el("div");
  modal.id = "cemv-modal";
  corpo.append(avisoEl, modal);
  tela.append(barra, corpo);
  document.body.append(botao, tela);

  let timer = 0;
  function aviso(msg, erro) {
    clearTimeout(timer);
    avisoEl.textContent = msg;
    avisoEl.style.display = "block";
    avisoEl.className = erro ? "erro" : "";
    avisoEl.setAttribute("role", erro ? "alert" : "status");
    // o erro fica até ser fechado: sumir em 3 s faria o dono perder o motivo
    if (!erro) timer = setTimeout(() => { avisoEl.style.display = "none"; }, 3200);
  }
  avisoEl.onclick = () => { if (avisoEl.className === "erro") avisoEl.style.display = "none"; };

  // diálogo próprio (nada de window.confirm, que trava a janela): `opcoes` = [{valor, rotulo, pri}]; Cancelar/Esc devolvem null
  function escolher(texto, opcoes) {
    return new Promise((resolve) => {
      const caixa = el("div", "caixa");
      const corpoTxt = el("div", "", texto);
      corpoTxt.style.whiteSpace = "pre-wrap";
      const fim = (v) => { modal.style.display = "none"; modal.replaceChildren(); resolve(v); };
      const nao = el("button", "", "Cancelar");
      nao.onclick = () => fim(null);
      const acoes = el("div", "acoes");
      acoes.append(nao);
      for (const o of opcoes) {
        const b = el("button", o.pri ? "pri" : "", o.rotulo);
        b.onclick = () => fim(o.valor);
        acoes.append(b);
      }
      caixa.append(corpoTxt, acoes);
      modal.replaceChildren(caixa);
      modal.style.display = "flex";
      nao.focus();
    });
  }
  const confirmar = async (texto, rotuloOk) => (await escolher(texto, [{ valor: true, rotulo: rotuloOk || "Confirmar", pri: true }])) === true;

  const cor = (p) => CORES[Math.max(0, nomes.indexOf(p)) % CORES.length];
  const atualAba = () => abas.find((a) => a.nome === atual);

  async function mostrar() {
    const aba = atualAba();
    grupoAbas.querySelectorAll("button").forEach((b) => b.classList.toggle("ativa", b.textContent === atual));
    corpo.querySelectorAll(".cemv-aba").forEach((x) => x.remove());
    if (!aba) return;
    const raiz = el("div", "cemv-aba");
    corpo.prepend(raiz);
    const minha = ++seq;
    if (aba.precisaProjeto && !projeto.value) {
      raiz.append(el("p", "cemv-msg", `A aba ${aba.nome} mostra um projeto por vez: escolha um no seletor.`));
      return;
    }
    raiz.append(el("p", "cemv-msg", "Carregando…"));
    try {
      raiz.replaceChildren();
      await aba.mostrar(raiz, projeto.value, () => minha === seq);
    } catch (e) {
      if (minha === seq) raiz.replaceChildren(el("p", "cemv-msg", String(e)));
    }
  }

  function selecionar(nome) {
    if (nomes.includes(nome)) { projeto.value = nome; mostrar(); }
  }
  async function abrirGrafo() {
    try {
      const path = await invoke("cemv_mapa");
      await invoke("open_vault_window", { path, replace: false });
    } catch (e) { aviso(String(e), true); }
  }

  window.CEMV = {
    invoke, el, aviso, confirmar, escolher, cor, arg: null,
    ir(nome, arg) { if (abas.some((a) => a.nome === nome)) { atual = nome; window.CEMV.arg = arg ?? null; mostrar(); } }, selecionar, grafo: abrirGrafo, recarregar: mostrar,
    projetos: () => nomes.slice(),
    registrar(nome, mod) {
      abas.push({ nome, ...mod });
      const b = el("button", "", nome);
      b.onclick = () => { atual = nome; mostrar(); };
      grupoAbas.append(b);
      if (!atual) atual = nome;
    },
  };

  botao.onclick = async () => {
    tela.hidden = false;
    corpo.querySelectorAll(".cemv-aba").forEach((x) => x.remove());
    const c = el("div", "cemv-aba");
    c.append(el("p", "cemv-msg", "Indexando…"));
    corpo.prepend(c);
    try {
      nomes = await invoke("cemv_projetos");
      const antes = projeto.value;
      projeto.replaceChildren(el("option", "", "Todos os projetos"), ...nomes.map((n) => el("option", "", n)));
      projeto.firstChild.value = "";
      projeto.value = nomes.includes(antes) ? antes : (nomes.length === 1 ? nomes[0] : "");
      if (!nomes.length) { c.replaceChildren(el("p", "cemv-msg", "Nenhum vault encontrado.")); return; }
      await mostrar();
    } catch (e) { c.replaceChildren(el("p", "cemv-msg", String(e))); }
  };
  grafo.onclick = abrirGrafo;
  fechar.onclick = () => { tela.hidden = true; };
  projeto.onchange = mostrar;
  window.addEventListener("keydown", (ev) => {
    if (tela.hidden || ev.key !== "Escape") return;
    if (modal.style.display === "flex") { modal.querySelector("button")?.click(); return; }
    if (avisoEl.style.display === "block" && avisoEl.className === "erro") { avisoEl.style.display = "none"; ev.stopPropagation(); }
  }, true);
})();
