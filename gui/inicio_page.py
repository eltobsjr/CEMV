"""Tela Início da interface: "onde estou e o que faço agora" para o projeto escolhido, a partir do `painel` do motor (só lê)."""
import painel


def proxima_acao(d):
    """Uma ação só, na ordem: critério a reconferir > o que já está em Fazendo > próximo passo do ESTADO > primeiro cartão pronto."""
    rec = (d.get("specs") or {}).get("reconferir_lista") or []
    if rec:
        return {"texto": f"Reconferir {rec[0]}: um arquivo ligado ao critério mudou depois da prova.", "pagina": "specs"}
    q = d.get("quadro") or {}
    if q.get("fazendo"):
        return {"texto": f"Continuar: {q['fazendo'][0]}", "pagina": "quadro"}
    pp = (d.get("estado") or {}).get("proximo_passo")
    if pp:
        return {"texto": pp, "pagina": "notas"}
    if q.get("prontos"):
        return {"texto": q["prontos"][0]["titulo"], "pagina": "quadro"}
    return {"texto": "Nada registrado como próximo: rode /cemv-context no Claude Code ou crie um cartão.", "pagina": "quadro"}


def dados(c, projeto):
    """{projeto, onde: [linhas], agora: {texto, pagina}} ou {projeto: None} sem projeto escolhido."""
    if not projeto:
        return {"projeto": None, "onde": [], "agora": {"texto": "Escolha um projeto na barra lateral.", "pagina": ""}}
    d = painel.painel(c, projeto)
    onde = [ln for ln in painel.texto(d).splitlines()[1:] if ln.strip()]
    return {"projeto": projeto, "onde": onde, "agora": proxima_acao(d)}


INICIO_HTML = r"""<!doctype html><meta charset="utf-8"><title>Início</title><style>
{{THEME}}
*{box-sizing:border-box}
html,body{margin:0;height:100%;background:var(--bg);color:var(--fg);font:15px/1.55 Inter,Cantarell,system-ui,sans-serif}
body{overflow:auto;padding:36px}
.wrap{max-width:820px;margin:0 auto}
h1{margin:0 0 18px;font-size:26px;font-weight:700}
.card{background:var(--panel);border-radius:14px;padding:20px 22px;margin-bottom:16px}
.card h2{margin:0 0 10px;font-size:13px;font-weight:600;color:var(--mut);text-transform:uppercase;letter-spacing:.04em}
.agora{font-size:19px;font-weight:600}
ul{margin:0;padding-left:18px}li{margin:3px 0}
.btn{margin-top:14px;border:0;border-radius:8px;padding:8px 14px;background:var(--ac);color:var(--on-ac);cursor:pointer;font:inherit}
.btn:focus-visible{outline:2px solid var(--fg);outline-offset:2px}
</style><body><div class="wrap" id="root"></div>
<script>
let D={{DATA}};
const el=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
const send=o=>{try{window.webkit.messageHandlers.ini.postMessage(JSON.stringify(o))}catch(e){}};
function render(){const r=document.getElementById('root');r.textContent='';
  r.append(el('h1',null,D.projeto?D.projeto:'Início'));
  const a=el('div','card');a.append(el('h2',null,'O que faço agora'),el('div','agora',D.agora.texto));
  if(D.agora.pagina){const b=el('button','btn','Ir para '+({specs:'Specs',quadro:'Quadro',notas:'Notas'}[D.agora.pagina]||D.agora.pagina));b.onclick=()=>send({op:'ir',pagina:D.agora.pagina});a.append(b)}
  r.append(a);
  if(D.onde.length){const o=el('div','card');o.append(el('h2',null,'Onde estou'));const ul=el('ul');for(const l of D.onde)ul.append(el('li',null,l));o.append(ul);r.append(o)}
}
window.sbInicioData=d=>{D=d;render()};
window.sbSetDark=d=>document.body.classList.toggle('dark',d);
render();
</script>"""
