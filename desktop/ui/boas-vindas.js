'use strict';
/* Primeira abertura: um passo por vez, sem gravar nada que o dono não confirme. Sair pelo menu deixa para a próxima. */
const BV = { passo: 0, marcadas: new Set(), propria: '' };
const VE = { completo: 'o conteúdo', titulos: 'só os títulos', nenhum: 'nada' };

/* Projetos sem CEMV: o assistente escolhido configura no terminal, perguntando; a janela não grava nada no projeto */
async function prepararProjeto(pasta) {
  try {
    const e = await formulario('Preparar o projeto', [{ id: 'perfil', rotulo: 'Perfil', tipo: 'escolha', valor: 'recomendado',
      opcoes: [['recomendado', 'O assistente recomenda e eu escolho'], ['essencial', 'Essencial: dois arquivos'], ['estruturado', 'Estruturado: pastas quando precisar'], ['completo', 'Completo: contratos, incidentes e provas']] }],
      'Continuar', pasta);
    if (!e) return;
    const r = await api('preparar', { pasta, perfil: e.perfil });
    if (!r.agentes.length || !r.terminal) return void (await dialogo('Preparar o projeto', [meta(r.terminal ? 'Não achei Claude Code, Codex nem OpenCode nesta máquina.' : 'Não achei um terminal conhecido.'), h('pre', {}, r.prompt)], [{ t: 'Fechar', v: true }]));
    const salvo = localStorage.getItem('agente');
    const agente = h('select', { class: 'sel', 'aria-label': 'Agente' }, r.agentes.map(([id, n]) => h('option', { value: id, selected: id === salvo }, n)));
    const texto = h('textarea', { class: 'editor', rows: 9, 'aria-label': 'Roteiro para o assistente', style: { minHeight: '180px', flex: 'none' } });
    texto.value = r.prompt;
    const ok = await dialogo('Preparar o projeto', [meta('O assistente vai perguntar e só grava com o seu sim. Ajuste o roteiro se quiser.'),
      h('label', { class: 'campo' }, h('span', { class: 'sec' }, 'Agente'), agente), texto, meta(`Abre no ${r.terminal}, na pasta ${r.pasta}`)],
      [{ t: 'Cancelar', v: false }, { t: 'Abrir terminal', v: true, cls: 'primario' }], { largo: true });
    if (!ok) return;
    await api('preparar', { pasta, perfil: e.perfil, agente: agente.value, prompt: texto.value, sim: true });
    localStorage.setItem('agente', agente.value);
    avisar('Terminal aberto. Quando terminar lá, atualize a lista.', 'ok');
  } catch (e) { falhou(e); }
}

async function projetosSemCemv() {
  const d = await api('sem_cemv', {});
  const caminho = h('input', { type: 'text', class: 'grow', 'aria-label': 'Caminho de um projeto', placeholder: '~/dev/meu-projeto' });
  const usar = () => (caminho.value.trim() ? prepararProjeto(caminho.value.trim()) : caminho.focus());
  caminho.addEventListener('keydown', (e) => { if (e.key === 'Enter') usar(); });
  return card(sec('Projetos sem CEMV', String(d.projetos.length)),
    h('div', { class: 'row' }, caminho, botao('Preparar', usar)),
    d.projetos.map((p) => h('div', { class: 'row' }, h('span', { class: 'grow' }, p.nome, h('span', { class: 'meta', style: { display: 'block' } }, p.pasta)),
      botao('Preparar', () => prepararProjeto(p.pasta), '', { 'aria-label': 'Preparar ' + p.nome }))),
    acoes(botao('Atualizar lista', async () => { await carregarProjetos(); grafoFundo(); await desenhar(); })));
}

TELAS.boasvindas = async () => {
  const d = await api('boas_vindas', {});
  const projetos = S.projetos, legados = BV.passo === 1 ? await api('legados', {}) : [];
  const semCemv = BV.passo === 2 ? await projetosSemCemv() : null;
  const ir_ = async (n) => { BV.passo = n; await desenhar(); };
  const terminar = async () => { await api('boas_vindas_concluir', {}); BV.passo = 0; BV.marcadas.clear(); await ir('inicio'); };
  const comando = (t) => h('pre', {}, t);
  const info = (titulo, sub, cor) => linha({ titulo, sub, cor: cor || false });
  const marcar = (texto, extra) => h('label', { class: 'row' }, h('input', { type: 'checkbox', checked: BV.marcadas.has(texto), onchange: (e) => { e.target.checked ? BV.marcadas.add(texto) : BV.marcadas.delete(texto); } }),
    h('span', { class: 'grow' }, texto, extra ? h('span', { class: 'meta', style: { display: 'block' } }, extra) : null));
  const gravarRegras = async () => {
    const novas = [...BV.marcadas, BV.propria.replace(/\s+/g, ' ').trim()].filter((t) => t && !d.regras.includes(t));
    if (!novas.length) return ir_(5);
    const onde = [d.claude.instalado && 'Claude Code', d.codex.instalado && 'Codex'].filter(Boolean).join(' e ') || 'a sua lista (nenhum assistente foi encontrado)';
    if (!(await confirmar('Gravar estas regras para todos os projetos?', h('div', { class: 'pilha' }, novas.map((t) => h('p', {}, t)), meta('Grava em: ' + onde + '.')), 'Gravar'))) return;
    try {
      for (const texto of novas) await api('regras_acao', { acao: 'adicionar', texto, sim: true });
    } catch (e) { return falhou(e); }
    BV.marcadas.clear(); BV.propria = '';
    avisar('Regras gravadas.', 'ok');
    await ir_(5);
  };

  const passos = [
    ['Bem-vindo ao CEMV', () => [
      h('p', {}, 'O CEMV guarda, em arquivos Markdown no seu computador, onde cada projeto parou, o que foi decidido e o que já deu errado. O assistente lê isso em vez de você explicar de novo.'),
      card(info('Contexto', 'retomar um projeto de onde parou'), info('Especificação', 'critérios que se provam com um comando seu'),
        info('Memória', 'decisões, aprendizados e soluções que um projeto empresta a outro'), info('Verificação', 'o que está desatualizado, contraditório ou sem prova')),
      meta('Nada é enviado para fora da máquina. A configuração leva poucos minutos e pode ser refeita em Ajustes.')]],
    ['Seus projetos', () => [
      projetos.length ? h('p', {}, `Encontrei ${projetos.length} ${projetos.length === 1 ? 'projeto' : 'projetos'} com memória do CEMV.`)
        : h('p', {}, 'Ainda não há projeto com memória. Abra o Claude Code na pasta de um projeto e rode:'),
      projetos.length ? card(projetos.map((p) => info(p.nome, `perfil ${p.perfil} · ${p.notas} notas`))) : comando('/cemv-setup'),
      legados.length ? card(sec('Vaults antigos sem manifesto', String(legados.length)), meta('Ficam fora do índice até você migrar, em Projetos. Nada é movido nem apagado.')) : null,
      meta('Projetos novos entram sozinhos quando ganham uma pasta NomeSecondBrain.')]],
    ['Projetos que ainda não usam o CEMV', () => [
      h('p', {}, 'Escolha um da lista ou informe o caminho. O assistente abre no terminal, faz perguntas e monta o vault e as regras no perfil que você quiser. Pode deixar para depois, em Projetos.'),
      semCemv]],
    ['O que cada projeto mostra aos outros', () => [
      h('p', {}, 'É isso que permite a um projeto aprender com outro. Confira os que têm dado de cliente ou de terceiros.'),
      projetos.length ? card(projetos.map((p) => h('div', { class: 'row' }, h('span', { class: 'grow' }, p.nome, h('span', { class: 'meta', style: { display: 'block' } }, 'os outros veem ' + VE[p.politica])),
        botao('Mudar', () => mudarPolitica(p.nome), '', { 'aria-label': 'Mudar a privacidade de ' + p.nome })))) : vazio('Sem projetos por enquanto.')]],
    ['Regras para todos os projetos', () => {
      const campo = h('textarea', { rows: 2, maxlength: 500, 'aria-label': 'Sua própria regra', placeholder: 'Sua própria regra (opcional)', oninput: (e) => { BV.propria = e.target.value; } });
      campo.value = BV.propria;
      return [h('p', {}, 'Valem em qualquer projeto, atual ou futuro. Marque só o que você quer; você confere o texto antes de gravar.'),
        d.regras.length ? card(sec('Já ativas', String(d.regras.length)), d.regras.map((r) => h('p', {}, r))) : null,
        d.sugeridas.length ? card(sec('Sugestões'), d.sugeridas.map((t) => marcar(t))) : null,
        d.candidatas.length ? card(sec('Já escritas nos seus projetos'), d.candidatas.map((c) => marcar(c.texto, c.projetos.join(', ')))) : null,
        card(campo)];
    }],
    ['Assistentes e busca', () => [
      card(sec('Claude Code'), info(d.claude.plugin ? `Plugin CEMV ${d.claude.plugin} instalado` : d.claude.instalado ? 'Claude Code sem o plugin CEMV' : 'Claude Code não encontrado', d.claude.plugin === d.versao ? 'mesma versão desta janela' : `esta janela é a ${d.versao}`, d.claude.plugin === d.versao ? 'ok' : 'warn'),
        d.claude.plugin === d.versao ? null : comando('/plugin marketplace add eltobsjr/cemv\n/plugin install cemv@cemv\n/plugin update cemv@cemv')),
      card(sec('Codex'), info(!d.codex.instalado ? 'Codex não encontrado' : d.codex.skills ? 'Skills do CEMV ligadas' : 'Skills do CEMV não ligadas', d.codex.instalado ? 'as regras para todos os projetos já valem nele' : 'opcional')),
      card(sec('Busca por significado'), info(d.modelo && d.vetores_compilado ? 'Ligada' : 'Desligada: a busca é só por palavras', 'acha o mesmo problema descrito com outras palavras', d.modelo && d.vetores_compilado ? 'ok' : ''),
        d.modelo && d.vetores_compilado ? null : meta('Instale o pacote cemv-vetores e rode scripts/install-modelo.sh (cerca de 160 MB), depois cemv index --full.')),
      card(sec('Backup'), meta('Os vaults são só arquivos: inclua-os no seu backup, ou use scripts/backup.sh com um HD externo.'))]],
    ['Tudo pronto', () => [
      card(info(`${projetos.length} ${projetos.length === 1 ? 'projeto' : 'projetos'}`, 'veja o mapa entre eles em Grafo'), info(`${d.regras.length} ${d.regras.length === 1 ? 'regra' : 'regras'} para todos`, 'edite em Regras'),
        info('Ctrl K', 'abre todos os comandos'), info('Retomar no terminal', 'no Início, abre o assistente com o próximo passo')),
      meta('No Claude Code, comece uma sessão com /cemv-context e termine com /cemv-devtrack.')]],
  ];

  const [titulo, corpo] = passos[BV.passo], ultimo = BV.passo === passos.length - 1;
  const tela = painel(titulo, `Passo ${BV.passo + 1} de ${passos.length}`, ...corpo().filter(Boolean),
    acoes(BV.passo ? botao('Voltar', () => ir_(BV.passo - 1)) : null,
      botao(ultimo ? 'Começar a usar' : 'Continuar', () => (ultimo ? terminar() : BV.passo === 4 ? gravarRegras() : ir_(BV.passo + 1)).catch?.(falhou), 'primario'),
      ultimo ? null : botao('Pular configuração', () => terminar().catch(falhou))));
  Object.assign(tela.style, { width: 'min(720px, 100%)', margin: '0 auto' });
  return tela;
};
