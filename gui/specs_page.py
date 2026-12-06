"""Página Specs da interface: critérios de cada spec, situação, última prova, fila "reconferir" e o botão Verificar.

Sem GTK aqui: a janela (secondbrain_gui.py) chama `payload`, `validar_msg`, `pendencias_aprovacao` e `Execucao`. Quem roda
comando é scripts/specs.py, e só o texto exato que o dono aprovou (ou que ele confirmou para esta vez no diálogo)."""
import os
import threading

import specs

OPS = {"verificar": ("project", "rel"), "abrir": ("project", "rel"), "projeto": ("name",)}


def _vault(c, project):
    r = c.execute("select min(vault) v from notes where project=?", (project,)).fetchone()
    return r["v"] if r and r["v"] else None


def payload(c, project=None):
    """{project, specs: [{projeto, rel, titulo, numero, criterios, resumo}], reconferir: [...]} de um projeto ou de todos."""
    projs = [project] if project else [r["project"] for r in c.execute("select distinct project from notes where kind='feature' order by project")]
    out, rec = [], []
    for p in projs:
        v = _vault(c, p)
        if not v:
            continue
        for s in specs.situacao(v):
            s = {k: x for k, x in s.items() if k != "path"}
            s["projeto"] = p
            out.append(s)
            rec += [{"projeto": p, "rel": s["rel"], "spec": s["titulo"], "ca": cr["ca"], "criterio": cr["criterio"], "mudaram": cr["mudaram"], "motivo": cr.get("motivo", "")}
                    for cr in s["criterios"] if cr["situacao"] == "reconferir"]
    return {"project": project, "specs": out, "reconferir": rec}


def caminho_spec(c, project, rel):
    """Caminho absoluto de uma spec do projeto, ou None (protege contra `..` e contra arquivo que não é spec)."""
    v = _vault(c, project)
    if not v or not rel:
        return None, None
    p = os.path.realpath(os.path.join(v, rel))
    if not p.startswith(os.path.realpath(v) + os.sep) or p not in {os.path.realpath(x) for x in specs.listar_specs(v)}:
        return v, None
    return v, p


def validar_msg(c, m):
    """'' se a mensagem da página é válida; senão o motivo."""
    if not isinstance(m, dict) or m.get("op") not in OPS:
        return "ação desconhecida"
    for k in OPS[m["op"]]:
        if not isinstance(m.get(k), str) or not m[k]:
            return f"falta `{k}`"
    if m["op"] in ("verificar", "abrir"):
        v, p = caminho_spec(c, m["project"], m["rel"])
        if not v:
            return "projeto desconhecido"
        if not p:
            return "spec não encontrada neste projeto"
        if m.get("ca") is not None and not isinstance(m.get("ca"), str):
            return "critério inválido"
    return ""


def pendencias_aprovacao(vault, spec_path, ca=None):
    """Comandos que precisam do sim antes de rodar: [{ca, comando, motivo, pode_guardar}]. Passo manual não entra (não roda)."""
    out = []
    for cr in specs.ler_spec(spec_path)["criterios"]:
        if (ca and cr["ca"] != ca) or cr["tipo"] != "comando" or cr["status"] == "descartado":
            continue
        motivo = specs.precisa_aprovacao(vault, cr["comando"])
        if motivo:
            out.append({"ca": cr["ca"], "comando": cr["comando"], "motivo": motivo,
                        "pode_guardar": not specs.altera_estado(cr["comando"]) and not specs.versionado(vault)})
    return out


def texto_dialogo(pend):
    """Corpo do diálogo de aprovação: o texto EXATO de cada comando, sem resumir nem cortar."""
    linhas = ["Estes comandos vêm da coluna Verificação da spec e vão rodar na pasta do projeto, com o seu usuário:", ""]
    for p in pend:
        linhas += [f"{p['ca']}: {p['comando']}", f"   ({p['motivo']})", ""]
    if any(not p["pode_guardar"] for p in pend):
        linhas.append("Comando que altera estado, ou de vault versionado, não fica aprovado: o sim vale só para esta vez.")
    return "\n".join(linhas).rstrip()


class Execucao:
    """Roda `specs.verificar` numa thread. `agendar(f, *args)` leva cada chamada de volta à thread da interface
    (GLib.idle_add na janela; chamada direta nos testes). `confirmar=True` é o sim do dono para esta execução."""

    def __init__(self, vault, spec_path, ca=None, confirmar=False, agendar=None, ao_linha=None, ao_fim=None, timeout=specs.TIMEOUT_PADRAO):
        self.vault, self.spec_path, self.ca, self.confirmar, self.timeout = vault, spec_path, ca, confirmar, timeout
        self.agendar = agendar or (lambda f, *a: f(*a))
        self.ao_linha, self.ao_fim = ao_linha, ao_fim
        self.thread = None

    def _rodar(self):
        try:
            res = specs.verificar(self.vault, self.spec_path, ca=self.ca, confirmar=self.confirmar, timeout=self.timeout,
                                  ao_vivo=(lambda ca, ln: self.agendar(self.ao_linha, ca, ln)) if self.ao_linha else None)
        except Exception as e:  # noqa: BLE001  a interface mostra o erro em vez de travar
            res = [{"ca": "", "resultado": "erro", "motivo": str(e)}]
        if self.ao_fim:
            self.agendar(self.ao_fim, res)

    def iniciar(self):
        self.thread = threading.Thread(target=self._rodar, daemon=True)
        self.thread.start()
        return self.thread


SPECS_HTML = r"""<!doctype html><meta charset="utf-8"><title>Specs</title><style>
{{THEME}}
*{box-sizing:border-box}
html,body{margin:0;height:100%;background:var(--bg);color:var(--fg);font:14px/1.5 Inter,Cantarell,system-ui,sans-serif}
body{overflow:auto;padding:28px}
.wrap{max-width:1080px;margin:0 auto}
h1{margin:0 0 4px;font-size:24px;font-weight:700}
.sub{color:var(--mut);margin:0 0 20px}
.card{background:var(--panel);border-radius:14px;padding:18px 20px;margin-bottom:14px}
.card h2{margin:0 0 10px;font-size:16px;font-weight:600;display:flex;gap:10px;align-items:center}
.card h2 .p{font-size:12px;color:var(--mut);font-weight:500}
table{width:100%;border-collapse:collapse}
td,th{text-align:left;padding:7px 8px;border-bottom:1px solid var(--bd);vertical-align:top;font-size:13px}
th{color:var(--mut);font-weight:600;font-size:12px}
code{font:12px ui-monospace,monospace;background:var(--chip);padding:1px 5px;border-radius:5px;word-break:break-all}
.s{display:inline-block;padding:1px 9px;border-radius:999px;font-size:12px;font-weight:600;background:var(--chip);color:var(--chip-fg)}
.s.provado{background:var(--ok);color:var(--on-ac)}.s.reconferir{background:var(--warn);color:#1b1b1b}
.s.em-progresso{background:var(--ac);color:var(--on-ac)}.s.sem-prova{outline:1px dashed var(--warn)}
.btn{border:0;border-radius:8px;padding:6px 12px;background:var(--chip);color:var(--fg);cursor:pointer;font:inherit}
.btn.pri{background:var(--ac);color:var(--on-ac)}
.btn:focus-visible{outline:2px solid var(--ac);outline-offset:2px}
.prova{font-size:12px;color:var(--mut)}
#fila .item{padding:6px 0;border-bottom:1px solid var(--bd)}
#saida{white-space:pre-wrap;font:12px/1.45 ui-monospace,monospace;background:var(--chip);border-radius:10px;padding:12px;max-height:260px;overflow:auto;display:none}
#saida.on{display:block}
.vazio{color:var(--mut)}
</style><body><div class="wrap" id="root"></div>
<script>
let D={{DATA}};
const el=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const send=o=>{try{window.webkit.messageHandlers.sp.postMessage(JSON.stringify(o))}catch(e){}};
const ROT={pendente:'pendente','em-progresso':'em progresso',provado:'provado',reconferir:'reconferir','sem-prova':'sem prova',manual:'manual',descartado:'descartado'};
function render(){
  const root=document.getElementById('root');root.textContent='';
  root.append(el('h1',null,'Specs'),el('p','sub','Critérios, situação e última prova. Verificar roda só o comando que você aprovar; passo manual nunca roda.'));
  const sai=el('div');sai.id='saida';root.append(sai);
  if(D.reconferir.length){const f=el('div','card');f.id='fila';f.append(el('h2',null,'Reconferir ('+D.reconferir.length+')'));
    for(const r of D.reconferir){const it=el('div','item');it.append(el('b',null,r.ca+' '),el('span',null,r.criterio+' · '+r.spec+(r.mudaram.length?' · mudou: '+r.mudaram.join(', '):(r.motivo?' · '+r.motivo:''))));
      const b=el('button','btn pri','Verificar');b.onclick=()=>verificar(r.projeto,r.rel,r.ca);it.append(' ',b);f.append(it)}
    root.append(f)}
  if(!D.specs.length){root.append(el('p','vazio','Nenhuma spec com tabela de critérios (Critério | Verificação | Status) neste projeto.'));return}
  for(const s of D.specs){const c=el('div','card');const h=el('h2',null,s.titulo);h.append(el('span','p',s.projeto+' · '+s.rel));
    const b=el('button','btn pri','Verificar');b.onclick=()=>verificar(s.projeto,s.rel,null);const ab=el('button','btn','Abrir');ab.onclick=()=>send({op:'abrir',project:s.projeto,rel:s.rel});
    h.append(b,ab);c.append(h);
    const t=el('table');const hr=el('tr');for(const x of ['CA','Critério','Verificação','Situação','Última prova'])hr.append(el('th',null,x));t.append(hr);
    for(const cr of s.criterios){const tr=el('tr');tr.append(el('td',null,cr.ca),el('td',null,cr.criterio));
      const tv=el('td');if(cr.comando)tv.append(el('code',null,cr.comando));else tv.append(el('span','vazio',cr.verificacao||'—'));if(cr.aprovacao&&cr.comando)tv.append(el('div','prova',cr.aprovacao));tr.append(tv);
      const ts=el('td');ts.append(el('span','s '+cr.situacao,(ROT[cr.situacao]||cr.situacao)+(cr.motivo?' ('+cr.motivo+')':'')));tr.append(ts);
      const p=cr.prova;tr.append(el('td','prova',p?(p.resultado+' em '+(p.data||'').slice(0,16).replace('T',' ')+(p.commit?' · '+p.commit:'')):'—'));t.append(tr)}
    c.append(t);root.append(c)}
}
function verificar(projeto,rel,ca){const s=document.getElementById('saida');s.textContent='';s.classList.add('on');send({op:'verificar',project:projeto,rel:rel,ca:ca})}
window.sbSpecsData=d=>{D=d;const old=document.getElementById('saida');const keep=old&&old.classList.contains('on')?old.textContent:null;render();if(keep!==null){const s=document.getElementById('saida');s.textContent=keep;s.classList.add('on')}};
window.sbSpecsLinha=(ca,ln)=>{const s=document.getElementById('saida');s.classList.add('on');s.textContent+=(ca?ca+'  ':'')+ln+'\n';s.scrollTop=s.scrollHeight};
window.sbSetDark=d=>document.body.classList.toggle('dark',d);
render();
</script>"""
