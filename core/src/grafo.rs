//! Padrões entre projetos, duplicatas e o grafo (dados e layout). Porte das partes correspondentes de `scripts/xmem.py`.
//! Diferença de propósito: de vault restrito, o grafo não leva `status`, etiquetas nem título de cartão para fora dele.

use crate::consultas::Quem;
use crate::indice::{self, Ambiente};
use crate::quadro::{self, s};
use indexmap::{IndexMap, IndexSet};
use rusqlite::Connection;
use serde_json::{json, Map, Value};
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type R<T> = Result<T, String>;

fn e(x: rusqlite::Error) -> String {
    x.to_string()
}

/// Linhas de uma consulta como objetos JSON, na ordem das colunas.
fn linhas(c: &Connection, sql: &str, p: impl rusqlite::Params) -> R<Vec<Map<String, Value>>> {
    let mut st = c.prepare(sql).map_err(e)?;
    let nomes: Vec<String> = st.column_names().into_iter().map(String::from).collect();
    let out = st.query_map(p, |r| {
        let mut m = Map::new();
        for (i, n) in nomes.iter().enumerate() {
            m.insert(n.clone(), match r.get_ref(i)? {
                rusqlite::types::ValueRef::Integer(x) => json!(x),
                rusqlite::types::ValueRef::Real(x) => json!(x),
                rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                _ => Value::Null,
            });
        }
        Ok(m)
    }).map_err(e)?.collect::<rusqlite::Result<_>>().map_err(e)?;
    Ok(out)
}

fn referencia(n: &Map<String, Value>) -> String {
    let rel = s(n, "rel");
    format!("{}:{}", s(n, "project"), rel.strip_suffix(".md").unwrap_or(rel))
}

fn id(n: &Map<String, Value>) -> i64 {
    n["id"].as_i64().unwrap_or(0)
}

type Vetores = IndexMap<i64, IndexMap<String, f64>>;

/// Pares (a < b) com a semelhança acumulada; termo presente em mais de `fracao` das notas não conta.
fn semelhantes(notas: &IndexMap<i64, Map<String, Value>>, nv: &Vetores, fracao: f64, entre_projetos: bool) -> Vec<(f64, i64, i64)> {
    let mut post: HashMap<&str, Vec<(i64, f64)>> = HashMap::new();
    for nid in notas.keys() {
        for (t, w) in nv.get(nid).into_iter().flatten() {
            post.entry(t).or_default().push((*nid, *w));
        }
    }
    let mut out = Vec::new();
    for (nid, n) in notas {
        let mut acc: IndexMap<i64, f64> = IndexMap::new();
        for (t, w) in nv.get(nid).into_iter().flatten() {
            let l = &post[t.as_str()];
            if l.len() as f64 > fracao * notas.len() as f64 {
                continue;
            }
            for (o, ow) in l {
                if o > nid && !(entre_projetos && s(&notas[o], "project") == s(n, "project")) {
                    *acc.entry(*o).or_insert(0.0) += w * ow;
                }
            }
        }
        out.extend(acc.into_iter().map(|(o, v)| (v, *nid, o)));
    }
    out
}

fn raiz(pai: &mut HashMap<i64, i64>, mut x: i64) -> i64 {
    while pai[&x] != x {
        let avo = pai[&pai[&x]];
        pai.insert(x, avo);
        x = avo;
    }
    x
}

fn por_id(v: Vec<Map<String, Value>>) -> IndexMap<i64, Map<String, Value>> {
    v.into_iter().map(|n| (id(&n), n)).collect()
}

/// Grupos de notas de vários projetos que se parecem. "Termos em comum" saem só de notas com política `completo`.
pub fn padroes(c: &Connection, min_projetos: usize, min_score: f64, limite: usize, quem: Quem) -> R<String> {
    let mut notas = linhas(c, "select * from notes where inactive=0 and kind in ('decisao','postmortem','memory','rfc','analise','feature')", [])?;
    notas.retain(|n| legivel(quem, n));
    let notas = por_id(notas);
    let nv = indice::vetores_das_notas(c).map_err(e)?;
    let mut pai: HashMap<i64, i64> = notas.keys().map(|k| (*k, *k)).collect();
    for (v, a, b) in semelhantes(&notas, &nv, 0.25, true) {
        if v >= min_score {
            let (ra, rb) = (raiz(&mut pai, a), raiz(&mut pai, b));
            pai.insert(ra, rb);
        }
    }
    let mut grupos: IndexMap<i64, Vec<i64>> = IndexMap::new();
    for n in notas.keys() {
        grupos.entry(raiz(&mut pai, *n)).or_default().push(*n);
    }
    let projetos = |g: &[i64]| g.iter().map(|i| s(&notas[i], "project").to_string()).collect::<BTreeSet<_>>();
    let mut grupos: Vec<Vec<i64>> = grupos.into_values().filter(|g| projetos(g).len() >= min_projetos).collect();
    grupos.sort_by_key(|g| std::cmp::Reverse((projetos(g).len(), g.len())));
    let mut out = vec![format!("# Padrões candidatos entre projetos (≥{min_projetos} projetos, similaridade ≥{min_score:?})\n")];
    if grupos.is_empty() {
        out.push("Nenhum grupo encontrado. Reduza --min-score.".into());
    }
    for (n, g) in grupos.iter().take(limite).enumerate() {
        let abertas: Vec<i64> = g.iter().copied().filter(|i| matches!(s(&notas[i], "policy"), "" | "completo")).collect();
        let mut comuns: BTreeMap<&str, usize> = BTreeMap::new();
        for i in &abertas {
            for t in nv.get(i).into_iter().flatten().map(|x| x.0).filter(|t| !t.starts_with('~')) {
                *comuns.entry(t).or_default() += 1;
            }
        }
        let mut topo: Vec<(&str, usize)> = comuns.into_iter().collect();
        topo.sort_by(|a, b| b.1.cmp(&a.1));
        let termos: Vec<&str> = if abertas.len() < 2 {
            Vec::new()
        } else {
            topo.into_iter().filter(|x| x.1 >= 2.max(abertas.len() / 2)).take(8).map(|x| x.0).collect()
        };
        out.push(format!("## Candidato {}: {}  ({} notas)\nTermos em comum: {}", n + 1, projetos(g).into_iter().collect::<Vec<_>>().join(", "), g.len(),
            if termos.is_empty() { "—".into() } else { termos.join(", ") }));
        for i in g.iter().take(8) {
            let r = &notas[i];
            let cadeado = if s(r, "sens") == "alta" { " 🔒" } else { "" };
            out.push(format!("- [{}] **{}**{cadeado} `{}` ({})", s(r, "kind"), s(r, "title"), referencia(r), s(r, "data")));
        }
        out.push(String::new());
    }
    out.push("Para consolidar: crie `padroes/<nome>.md` no vault global com problema, solução comum, onde se aplica, exceções e `referencia: [[...]]` para as origens (sem copiar trechos de 🔒).".into());
    Ok(out.join("\n"))
}

/// Comparar por conteúdo revela conteúdo: nota restrita de outro projeto fica fora.
fn legivel(quem: Quem, n: &Map<String, Value>) -> bool {
    let ponta = (s(n, "project"), s(n, "policy"));
    quem.ve_ligacao(ponta, ponta)
}

pub fn duplicatas(c: &Connection, minimo: f64, limite: usize, quem: Quem) -> R<String> {
    let mut notas = linhas(c, "select * from notes where inactive=0 and kind not in ('estado','commit','claude-md')", [])?;
    notas.retain(|n| legivel(quem, n));
    let notas = por_id(notas);
    let nv = indice::vetores_das_notas(c).map_err(e)?;
    let mut pares: Vec<(f64, i64, i64)> = semelhantes(&notas, &nv, 0.3, false).into_iter().filter(|x| x.0 >= minimo).collect();
    pares.sort_by(|a, b| b.0.total_cmp(&a.0).then((b.1, b.2).cmp(&(a.1, a.2))));
    let mut out = vec![format!("# Duplicatas prováveis (cos ≥ {minimo:?})\n")];
    for (v, x, y) in pares.iter().take(limite) {
        let (a, b) = (&notas[x], &notas[y]);
        let entre = if s(a, "project") != s(b, "project") { "  [entre projetos]" } else { "" };
        out.push(format!("- {v:.2}  `{}`  ≈  `{}`{entre}", referencia(a), referencia(b)));
    }
    if pares.is_empty() {
        out.push("Nenhuma.".into());
    }
    Ok(out.join("\n"))
}

pub struct Opcoes<'a> {
    pub projeto: Option<&'a str>,
    pub min_score: f64,
    pub layout: bool,
    pub recalcular: bool,
    pub tarefas: bool,
    /// Projeto da pasta atual; `None` com `sem_politica` libera tudo.
    pub atual: Option<&'a str>,
    pub sem_politica: bool,
}

/// `{nodes, edges, schema_version[, layout][, tarefas]}`.
pub fn grafo(a: &Ambiente, c: &Connection, o: &Opcoes) -> R<Value> {
    let sql = format!("select id,project,rel,kind,title,tipo,data,status,tags,sens,inactive,policy from notes where {} and kind not in ('commit')",
        if o.projeto.is_some() { "project=?1" } else { "1=1" });
    let mut nos = linhas(c, &sql, rusqlite::params_from_iter(o.projeto))?;
    let proj: HashMap<i64, String> = nos.iter().map(|n| (id(n), s(n, "project").to_string())).collect();
    let pol: HashMap<i64, String> = nos.iter().map(|n| (id(n), s(n, "policy").to_string())).collect();
    let quem = Quem { atual: o.atual, sem_politica: o.sem_politica };
    let mut grau: HashMap<i64, u64> = HashMap::new();
    let mut arestas = Vec::new();
    for mut x in linhas(c, "select src,dst,type,score,origin from edges where origin!='auto' or score>=?1", [o.min_score])? {
        let (src, dst) = (x["src"].as_i64().unwrap_or(0), x["dst"].as_i64().unwrap_or(0));
        if let (Some(ps), Some(pd)) = (proj.get(&src), proj.get(&dst)) {
            if !quem.ve_ligacao((ps, &pol[&src]), (pd, &pol[&dst])) {
                continue;
            }
            x.insert("cross".into(), json!(ps != pd));
            arestas.push(x);
            *grau.entry(src).or_default() += 1;
            *grau.entry(dst).or_default() += 1;
        }
    }
    for n in &mut nos {
        if !o.sem_politica && o.atual != Some(s(n, "project")) && s(n, "policy") != "completo" {
            n.insert("status".into(), json!(""));
            n.insert("tags".into(), json!(""));
        }
        let etiquetas: BTreeSet<String> = s(n, "tags").chars().filter(|c| !"[]#\"'".contains(*c)).collect::<String>()
            .split(|c: char| c == ',' || c.is_whitespace()).filter(|t| !t.is_empty()).map(str::to_lowercase).collect();
        n.insert("grau".into(), json!(grau.get(&id(n)).copied().unwrap_or(0)));
        n.insert("etiquetas".into(), json!(etiquetas));
    }
    if nos.is_empty() {
        arestas.clear();
    }
    let mut g = json!({"nodes": nos, "edges": arestas, "schema_version": 1});
    if o.layout {
        g["layout"] = layout_em_cache(a, &nos, &arestas, o.recalcular);
    }
    if o.tarefas {
        let ids: HashMap<(String, String), i64> = linhas(c, "select id,project,rel from notes", [])?.iter()
            .map(|n| ((s(n, "project").to_string(), s(n, "rel").to_string()), id(n))).collect();
        let atual = (!o.sem_politica).then(|| o.atual.unwrap_or("\0sem-projeto"));
        g["tarefas"] = quadro::montar(a, c, o.projeto, atual, false)?.iter()
            .filter(|k| ["fazendo", "bloqueado", "revisao"].contains(&s(k, "status")))
            .map(|k| {
                let nota = k.get("origem").and_then(|x| x["nota"].as_str()).unwrap_or("");
                json!({"id": s(k, "id"), "titulo": s(k, "titulo"), "status": s(k, "status"), "prioridade": s(k, "prioridade"), "projeto": s(k, "projeto"),
                       "nota": nota, "nota_id": ids.get(&(s(k, "projeto").to_string(), nota.to_string()))})
            }).collect();
    }
    Ok(g)
}

/// Posições por id, guardadas em disco e atreladas ao conteúdo do grafo.
fn layout_em_cache(a: &Ambiente, nos: &[Map<String, Value>], arestas: &[Map<String, Value>], recalcular: bool) -> Value {
    if nos.is_empty() {
        return json!({});
    }
    let resumo = json!([nos.iter().map(|n| json!([n["id"], n["project"], n["kind"], n["inactive"]])).collect::<Vec<_>>(),
                        arestas.iter().map(|x| json!([x["src"], x["dst"], x["type"], x["score"]])).collect::<Vec<_>>()]);
    let sig: String = Sha1::digest(resumo.to_string().as_bytes()).iter().map(|x| format!("{x:02x}")).collect();
    let caminho = indice::env("GRAPH_LAYOUT").map(Into::into).unwrap_or_else(|| a.dado("graph_layout.json"));
    if !recalcular {
        let cache: Option<Value> = std::fs::read_to_string(&caminho).ok().and_then(|t| serde_json::from_str(&t).ok());
        if let Some(c) = cache.filter(|c| c["sig"] == sig.as_str() && c["pos"].as_object().is_some_and(|p| p.len() == nos.len())) {
            return c["pos"].clone();
        }
    }
    let pos: Map<String, Value> = layout(nos, arestas).into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect();
    if let Some(pai) = caminho.parent() {
        let _ = crate::disco::criar_pasta(pai);
    }
    let _ = crate::disco::gravar_atomico(&caminho, &json!({"sig": sig, "pos": pos}).to_string(), 0o600);
    Value::Object(pos)
}

type Ponto = [f64; 2];
type Mola = (i64, i64, String, f64);

/// Layout determinístico dentro de um projeto: repulsão em grade, mola nas arestas, gravidade no centro.
fn ilha(membros: &[i64], molas: &[&Mola]) -> Vec<Ponto> {
    const ITERACOES: usize = 140;
    const CELULA: f64 = 30.0;
    const ALCANCE: i64 = 2;
    let n = membros.len();
    let indice_de: HashMap<i64, usize> = membros.iter().enumerate().map(|(i, m)| (*m, i)).collect();
    let rmax = 24.0 + 9.0 * (n as f64).sqrt();
    let mut pos: Vec<Ponto> = (0..n).map(|k| {
        let r = rmax * 0.55 * ((k as f64 + 0.5) / n as f64).sqrt();
        let a = k as f64 * 2.399963229728653;
        [r * a.cos(), r * a.sin()]
    }).collect();
    let molas: Vec<(usize, usize, f64)> = molas.iter().map(|m| {
        (indice_de[&m.0], indice_de[&m.1], if m.2 != "related_to" { 1.0 } else { 0.30 + 0.9 * m.3.min(1.0) })
    }).collect();
    let mut vel = vec![[0.0f64; 2]; n];
    for it in 0..ITERACOES {
        let frio = 0.5 * (1.0 - it as f64 / ITERACOES as f64) + 0.05;
        let celula = |p: &Ponto| ((p[0] / CELULA).floor() as i64, (p[1] / CELULA).floor() as i64);
        let mut grade: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (i, p) in pos.iter().enumerate() {
            grade.entry(celula(p)).or_default().push(i);
        }
        let mut f = vec![[0.0f64; 2]; n];
        for i in 0..n {
            let [x, y] = pos[i];
            let (gx, gy) = celula(&pos[i]);
            for dx_ in -ALCANCE..=ALCANCE {
                for dy_ in -ALCANCE..=ALCANCE {
                    for &j in grade.get(&(gx + dx_, gy + dy_)).into_iter().flatten() {
                        if j <= i {
                            continue;
                        }
                        let (dx, dy) = (x - pos[j][0], y - pos[j][1]);
                        let d2 = dx * dx + dy * dy + 1e-6;
                        if d2 > (CELULA * ALCANCE as f64).powi(2) {
                            continue;
                        }
                        let forca = (620.0 / d2).min(4.0);
                        let d = d2.sqrt();
                        let (ux, uy) = (dx / d * forca, dy / d * forca);
                        f[i][0] += ux;
                        f[i][1] += uy;
                        f[j][0] -= ux;
                        f[j][1] -= uy;
                    }
                }
            }
        }
        for &(i, j, w) in &molas {
            let (dx, dy) = (pos[j][0] - pos[i][0], pos[j][1] - pos[i][1]);
            let d = (dx * dx + dy * dy).sqrt() + 1e-6;
            let forca = 0.020 * w * (d - 26.0);
            let (ux, uy) = (dx / d * forca, dy / d * forca);
            f[i][0] += ux;
            f[i][1] += uy;
            f[j][0] -= ux;
            f[j][1] -= uy;
        }
        let lim = rmax * 1.02;
        for i in 0..n {
            let [x, y] = pos[i];
            f[i][0] -= 0.030 * x;
            f[i][1] -= 0.030 * y;
            vel[i][0] = (vel[i][0] + f[i][0]) * frio;
            vel[i][1] = (vel[i][1] + f[i][1]) * frio;
            let mut nx = x + vel[i][0].clamp(-9.0, 9.0);
            let mut ny = y + vel[i][1].clamp(-9.0, 9.0);
            let d = nx.hypot(ny);
            if d > lim {
                (nx, ny) = (nx * lim / d, ny * lim / d);
            }
            pos[i] = [nx, ny];
        }
    }
    pos
}

/// Empacota as ilhas: espiral inicial, atração entre projetos ligados e folga garantida no fim.
fn empacotar(raios: &IndexMap<String, f64>, pesos: &HashMap<(String, String), f64>) -> HashMap<String, Ponto> {
    let wmax = pesos.values().copied().fold(0.0, f64::max);
    let wmax = if wmax == 0.0 { 1.0 } else { wmax };
    let mut ps: Vec<&String> = raios.keys().collect();
    ps.sort_by(|a, b| raios[*b].total_cmp(&raios[*a]).then(a.cmp(b)));
    let r: Vec<f64> = ps.iter().map(|p| raios[*p]).collect();
    let n = ps.len();
    let mut pos: Vec<Ponto> = (0..n).map(|k| {
        let a = k as f64 * 2.399963229728653;
        let d = 7.5 * (k as f64 + 0.5).sqrt();
        [d * a.cos(), d * a.sin()]
    }).collect();
    for _ in 0..260 {
        let mut f = vec![[0.0f64; 2]; n];
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (pos[i][0] - pos[j][0], pos[i][1] - pos[j][1]);
                let d = dx.hypot(dy) + 1e-6;
                let folga = r[i] + r[j] + 70.0;
                let forca = if d < folga {
                    (folga - d) * 0.5
                } else {
                    let chave = if ps[i] < ps[j] { (ps[i].clone(), ps[j].clone()) } else { (ps[j].clone(), ps[i].clone()) };
                    -0.9 * (pesos.get(&chave).copied().unwrap_or(0.0) / wmax) * (d - folga)
                };
                let (ux, uy) = (dx / d, dy / d);
                f[i][0] += ux * forca;
                f[i][1] += uy * forca;
                f[j][0] -= ux * forca;
                f[j][1] -= uy * forca;
            }
        }
        for i in 0..n {
            pos[i][0] += (f[i][0] * 0.35).clamp(-40.0, 40.0);
            pos[i][1] += (f[i][1] * 0.35).clamp(-40.0, 40.0);
        }
    }
    for _ in 0..400 {
        let mut mexeu = false;
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (pos[i][0] - pos[j][0], pos[i][1] - pos[j][1]);
                let d = dx.hypot(dy) + 1e-6;
                let precisa = r[i] + r[j] + 70.0;
                if d < precisa {
                    let empurra = (precisa - d) / 2.0 + 0.5;
                    let (ux, uy) = (dx / d, dy / d);
                    pos[i][0] += ux * empurra;
                    pos[i][1] += uy * empurra;
                    pos[j][0] -= ux * empurra;
                    pos[j][1] -= uy * empurra;
                    mexeu = true;
                }
            }
        }
        if !mexeu {
            break;
        }
    }
    ps.into_iter().cloned().zip(pos).collect()
}

/// Cada projeto é uma ilha arrumada por dentro; as ilhas são empacotadas e o conjunto cabe em ±1000.
fn layout(nos: &[Map<String, Value>], arestas: &[Map<String, Value>]) -> IndexMap<i64, Ponto> {
    let mut por: IndexMap<String, Vec<i64>> = IndexMap::new();
    let mut proj: HashMap<i64, &str> = HashMap::new();
    for n in nos {
        por.entry(s(n, "project").into()).or_default().push(id(n));
        proj.insert(id(n), s(n, "project"));
    }
    let molas: Vec<Mola> = arestas.iter().map(|x| {
        (x["src"].as_i64().unwrap_or(0), x["dst"].as_i64().unwrap_or(0), s(x, "type").to_string(), x["score"].as_f64().unwrap_or(0.0))
    }).collect();
    let mut local: HashMap<i64, Ponto> = HashMap::new();
    let mut raios: IndexMap<String, f64> = IndexMap::new();
    for (p, membros) in &mut por {
        membros.sort();
        let dentro: HashSet<i64> = membros.iter().copied().collect();
        let suas: Vec<&Mola> = molas.iter().filter(|m| proj[&m.0] == p && dentro.contains(&m.1)).collect();
        local.extend(membros.iter().copied().zip(ilha(membros, &suas)));
        let raio = membros.iter().map(|m| local[m][0].hypot(local[m][1])).fold(0.0, f64::max);
        raios.insert(p.clone(), raio + 30.0);
    }
    let mut pesos: HashMap<(String, String), f64> = HashMap::new();
    for m in &molas {
        let (a, b) = (proj[&m.0], proj[&m.1]);
        if a != b {
            let (a, b) = if a < b { (a, b) } else { (b, a) };
            *pesos.entry((a.into(), b.into())).or_default() += if m.2 == "related_to" { 0.6 } else { 1.0 };
        }
    }
    let centros = empacotar(&raios, &pesos);
    let mut pos: IndexMap<i64, Ponto> = IndexMap::new();
    for (p, membros) in &por {
        let c = centros[p];
        pos.extend(membros.iter().map(|m| (*m, [c[0] + local[m][0], c[1] + local[m][1]])));
    }
    let faixa = |i: usize| pos.values().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[i]), b.max(p[i])));
    let (x, y) = (faixa(0), faixa(1));
    let (cx, cy) = ((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0);
    let escala = 1000.0 / ((x.1 - x.0).max(y.1 - y.0) / 2.0).max(1.0);
    let cem = |v: f64| (v * 100.0).round_ties_even() / 100.0;
    let ids: IndexSet<i64> = pos.keys().copied().collect();
    ids.into_iter().map(|i| (i, [cem((pos[&i][0] - cx) * escala), cem((pos[&i][1] - cy) * escala)])).collect()
}
