//! Mapa entre projetos: uma pasta derivada, só com TÍTULOS e ligações, que o grafo do app desenha.
//! Nenhum corpo de nota é copiado. Vault com `crossmem: nenhum` nem está no índice. A pasta fica fechada ao dono.

use crate::disco;
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const MARCA: &str = ".cemv-mapa";

/// Tag válida no grafo: minúscula, sem espaço nem acento solto (letras, números, `-`, `_`).
fn slug_tag(t: &str) -> String {
    let s: String = t.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    s.trim_matches('-').to_string()
}

/// Nome de arquivo seguro para um título (sem separador de pasta nem sintaxe de wikilink).
fn nome_seguro(t: &str) -> String {
    let limpo: String = t.chars().map(|c| if "/\\[]#^|:*?\"<>".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let curto: String = limpo.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    let curto = curto.trim_matches(['.', ' ']).to_string();
    if curto.is_empty() { "sem titulo".into() } else { curto }
}

pub struct Resumo {
    pub notas: usize,
    pub projetos: usize,
    pub ligacoes: usize,
    pub entre_projetos: usize,
}

pub fn exportar(c: &Connection, destino: &Path) -> Result<Resumo, String> {
    let io = |e: std::io::Error| e.to_string();
    let sql = |e: rusqlite::Error| e.to_string();
    // só apaga o que ele mesmo gerou: pasta com conteúdo alheio é recusada
    if destino.exists() {
        let vazia = std::fs::read_dir(destino).map_err(io)?.next().is_none();
        if !vazia && !destino.join(MARCA).is_file() {
            return Err(format!("mapa: {} não está vazia e não foi gerada pelo cemv; nada foi alterado", destino.display()));
        }
        for e in std::fs::read_dir(destino).map_err(io)?.flatten() {
            if e.file_type().map_err(io)?.is_dir() && e.path().join(MARCA).is_file() {
                std::fs::remove_dir_all(e.path()).map_err(io)?;
            }
        }
    }
    disco::criar_pasta(destino).map_err(io)?;
    std::fs::set_permissions(destino, std::fs::Permissions::from_mode(0o700)).map_err(io)?;
    std::fs::write(destino.join(MARCA), "gerado por `cemv mapa`; pode ser refeito a qualquer momento\n").map_err(io)?;

    let mut st = c.prepare("select id, project, title, path, sens, kind, tags from notes where kind!='quadro' and inactive=0 order by project, rel").map_err(sql)?;
    let notas: Vec<(i64, String, String, String, String, String, String)> = st
        .query_map([], |r| {
            let g = |i: usize| r.get::<_, Option<String>>(i).map(Option::unwrap_or_default);
            Ok((r.get(0)?, g(1)?, g(2)?, g(3)?, g(4)?, g(5)?, g(6)?))
        }).map_err(sql)?
        .collect::<Result<_, _>>().map_err(sql)?;
    let mut usados = HashSet::new();
    let mut nome: HashMap<i64, (String, String)> = HashMap::new(); // id -> (projeto, arquivo sem .md)
    let projetos: BTreeSet<&str> = notas.iter().map(|n| n.1.as_str()).collect();
    usados.extend(projetos.iter().map(|p| nome_seguro(p).to_lowercase()));
    for (id, proj, titulo, _, _, _, _) in &notas {
        let base = nome_seguro(titulo);
        let mut n = base.clone();
        let mut i = 2;
        // nomes únicos no mapa inteiro: o wikilink resolve pelo nome
        while !usados.insert(n.to_lowercase()) {
            n = format!("{base} ({i})");
            i += 1;
        }
        nome.insert(*id, (nome_seguro(proj), n));
    }
    let mut ligacoes: BTreeMap<i64, BTreeSet<i64>> = BTreeMap::new();
    let mut st = c.prepare("select src, dst from edges").map_err(sql)?;
    let mut rows = st.query([]).map_err(sql)?;
    let mut pares = HashSet::new();
    while let Some(r) = rows.next().map_err(sql)? {
        let (a, b): (i64, i64) = (r.get(0).map_err(sql)?, r.get(1).map_err(sql)?);
        if nome.contains_key(&a) && nome.contains_key(&b) && pares.insert((a.min(b), a.max(b))) {
            ligacoes.entry(a).or_default().insert(b);
        }
    }
    let entre = pares.iter().filter(|(a, b)| nome[a].0 != nome[b].0).count();
    let cruzam: HashSet<i64> = pares.iter().filter(|(a, b)| nome[a].0 != nome[b].0).flat_map(|(a, b)| [*a, *b]).collect();
    for p in &projetos {
        let pasta = destino.join(nome_seguro(p));
        disco::criar_pasta(&pasta).map_err(io)?;
        std::fs::write(pasta.join(MARCA), "").map_err(io)?;
        std::fs::write(pasta.join(format!("{}.md", nome_seguro(p))), format!("# {p}\n")).map_err(io)?;
    }
    for (id, proj, titulo, origem, sens, kind, etiquetas) in &notas {
        let (pasta, arq) = &nome[id];
        let cadeado = if sens == "alta" { " 🔒" } else { "" };
        // tags para a busca e os grupos do grafo: tipo, projeto, "entre-projetos" e, fora de vault sensível, as etiquetas da nota
        let mut tags: Vec<String> = vec![format!("tipo-{}", slug_tag(kind)), format!("projeto-{}", slug_tag(proj))];
        if cruzam.contains(id) {
            tags.push("entre-projetos".into());
        }
        if sens != "alta" {
            tags.extend(etiquetas.split(|c: char| c == ',' || c.is_whitespace()).map(|x| slug_tag(x.trim_matches(['[', ']', '#', '\'', '"']))).filter(|x| !x.is_empty()));
        }
        tags.retain(|x| !x.ends_with('-') && x != "tipo-" && x != "projeto-");
        let mut vistas = HashSet::new();
        tags.retain(|x| vistas.insert(x.clone()));
        let mut t = format!("---\ntags: [{}]\n---\n# {}{cadeado}\n\nProjeto: [[{pasta}]]\nOriginal: `{origem}`\n", tags.join(", "), nome_seguro(titulo));
        for d in ligacoes.get(id).into_iter().flatten() {
            t += &format!("\n- [[{}]]", nome[d].1);
        }
        std::fs::write(destino.join(pasta).join(format!("{arq}.md")), t + "\n").map_err(io)?;
    }
    Ok(Resumo { notas: notas.len(), projetos: projetos.len(), ligacoes: pares.len(), entre_projetos: entre })
}
