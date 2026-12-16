//! Decisões contraditórias dentro de um vault. Local, determinístico e somente leitura: não consulta o índice
//! global e nunca escolhe a decisão vencedora. Três níveis: `declarada` (`contradiz:`), `divergente`
//! (`escolhas:` com a mesma chave e valores diferentes) e `possivel` (texto da decisão, a confirmar).
use crate::{args::Args, indice, nota, sessao, texto, vault};
use chrono::{Local, NaiveDate};
use nota::{Frontmatter, Valor};
use regex::Regex;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::LazyLock,
};

/// Grupos em que um mesmo componente costuma ter uma escolha só.
const EXCLUSIVOS: &[(&str, &[&str])] = &[
    ("banco de dados", &["postgresql", "mysql", "mariadb", "sqlite", "mongodb", "oracle", "sql server", "firestore", "dynamodb"]),
    ("gerenciador de pacotes", &["npm", "yarn", "pnpm", "bun"]),
];
/// Só a versão é comparada: conviver com outras tecnologias é normal.
const VERSIONADOS: &[&str] = &["node", "python", "rust", "java", "php", "ruby", "react", "angular", "vue", "django", "laravel", "flutter", "dart", "typescript"];
const INATIVAS: &[&str] = &["substitu", "obsolet", "rejeitad", "arquivad", "descartad", "superseded", "deprecated", "cancelad", "encerrad"];

struct Decisao {
    rel: String,
    titulo: String,
    fm: Frontmatter,
    data: String,
    componente: String,
    tema: String,
    /// Motivo para não entrar na comparação.
    fora: Option<&'static str>,
    escolhas: BTreeMap<String, String>,
    frase: String,
    /// tecnologia -> versão citada (vazia quando não há)
    citadas: BTreeMap<&'static str, String>,
}

fn campo(fm: &Frontmatter, k: &str) -> String {
    fm.get(k).map(Valor::plano).unwrap_or_default().trim().to_string()
}

fn normal(s: &str) -> String {
    texto::sem_acento(&s.to_lowercase()).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A frase que diz o que foi escolhido: o negrito da seção "Decisão", o primeiro parágrafo dela ou o `resumo`.
/// Contexto e alternativas ficam de fora, porque citam justamente o que foi descartado.
fn frase_da_decisao(fm: &Frontmatter, corpo: &str) -> String {
    static NEGRITO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\*\*(.+?)\*\*").unwrap());
    let secao = texto::linhas(corpo)
        .into_iter()
        .skip_while(|l| !(l.starts_with("## ") && ["decisao", "decision"].contains(&normal(&l[3..]).as_str())))
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let secao = secao.trim();
    if let Some(c) = NEGRITO.captures(secao) {
        c[1].to_string()
    } else if !secao.is_empty() {
        secao.split("\n\n").next().unwrap_or(secao).to_string()
    } else {
        campo(fm, "resumo")
    }
}

/// Tecnologias afirmadas na frase. O que vem depois de uma negação, até o fim do trecho, é descartado.
fn citadas(frase: &str) -> BTreeMap<&'static str, String> {
    static NEGA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(nao|sem|em vez d[eoa]|ao inves d[eoa]|no lugar d[eoa]|descart\w+|abandon\w+|sair d[eoa]|saindo d[eoa]|migr\w+ d[eoa]|troc\w+|substitu\w+|rejeit\w+|deix\w+ d[eoa])\b").unwrap()
    });
    static FIM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[,;:()]|\.\s| para | por | mas | e usar | e adotar ").unwrap());
    static APELIDO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bpostgres\b").unwrap());
    let t = APELIDO.replace_all(&normal(frase), "postgresql").into_owned();
    let mut afirmado = String::new();
    let mut resto = t.as_str();
    while let Some(m) = NEGA.find(resto) {
        afirmado.push_str(&resto[..m.start()]);
        afirmado.push(' ');
        let depois = &resto[m.end()..];
        resto = FIM.find(depois).map_or("", |f| &depois[f.start()..]);
    }
    afirmado.push_str(resto);
    let mut out = BTreeMap::new();
    for nome in EXCLUSIVOS.iter().flat_map(|g| g.1).chain(VERSIONADOS) {
        let re = Regex::new(&format!(r"(?:^|[^a-z0-9_-]){nome}(?:\.js)?(?:\s+v?(\d+(?:\.\d+)*))?(?:$|[^a-z0-9_-])")).unwrap();
        if let Some(c) = re.captures(&afirmado) {
            out.insert(*nome, c.get(1).map(|x| x.as_str().to_string()).unwrap_or_default());
        }
    }
    out
}

/// `18` e `18.2` são compatíveis; `18` e `20` não. Sem versão não há conflito.
pub(crate) fn versoes_compativeis(a: &str, b: &str) -> bool {
    a.is_empty() || b.is_empty() || a.split('.').zip(b.split('.')).all(|(x, y)| x == y)
}

/// Separa `nome 1.2` em nome e versão, para comparar valores de `escolhas`.
fn valores_compativeis(a: &str, b: &str) -> bool {
    static V: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*?)\s*\bv?(\d+(?:\.\d+)*)$").unwrap());
    let partes = |s: &str| V.captures(s).map_or((s.to_string(), String::new()), |c| (c[1].to_string(), c[2].to_string()));
    let ((na, va), (nb, vb)) = (partes(a), partes(b));
    na == nb && versoes_compativeis(&va, &vb)
}

/// A nota `valor` (wikilinks, caminhos ou números) aponta para `alvo`?
fn aponta(valor: &str, alvo: &Decisao) -> bool {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)[^\]]*\]\]").unwrap());
    let sem_md = |s: &str| normal(s.strip_suffix(".md").unwrap_or(s));
    let caminho = sem_md(&alvo.rel);
    let nome = caminho.rsplit('/').next().unwrap_or("").to_string();
    LINK.captures_iter(valor).any(|c| {
        let l = sem_md(c[1].trim());
        l == caminho || l == nome
    }) || nota::numero_da_nota(&alvo.rel).is_some_and(|n| nota::numeros_citados(valor).contains(&n))
}

fn carregar(v: &Path, hoje: NaiveDate) -> Result<Vec<Decisao>, String> {
    let pasta = indice::papeis(v).get("decisoes").map(|p| format!("{}/", p.trim_end_matches('/')));
    let mut out = Vec::new();
    for p in vault::arquivos_md(v) {
        if p.is_symlink() || !p.is_file() {
            continue;
        }
        let rel = p.strip_prefix(v).unwrap().to_string_lossy().into_owned();
        let raw = nota::ler_arquivo(&p).map_err(|e| format!("{rel}: {e}"))?;
        let (fm, corpo) = nota::ler(&raw);
        let tipo = campo(&fm, "tipo");
        let na_pasta = pasta.as_deref().is_some_and(|d| rel.starts_with(d));
        if tipo != "decisao" && !(tipo.is_empty() && na_pasta) {
            continue;
        }
        let status = normal(&campo(&fm, "status"));
        let dia = |k: &str| crate::semana::parse_data(&campo(&fm, k));
        let fora = if INATIVAS.iter().any(|x| status.starts_with(x)) || !campo(&fm, "substituida-por").is_empty() {
            Some("decisão substituída ou inativa")
        } else if status.starts_with("proposta") {
            Some("alternativa em avaliação")
        } else if dia("valido-ate").is_some_and(|d| d < hoje) {
            Some("validade encerrada")
        } else {
            None
        };
        let escolhas = match fm.get("escolhas") {
            Some(Valor::Mapa(m)) => m.iter().map(|(k, x)| (normal(k), normal(&x.plano()))).filter(|x| !x.1.is_empty()).collect(),
            _ => BTreeMap::new(),
        };
        let frase = frase_da_decisao(&fm, corpo);
        out.push(Decisao {
            titulo: nota::primeiro_h1(corpo).unwrap_or_else(|| rel.clone()),
            data: campo(&fm, "data"),
            componente: normal(&campo(&fm, "componente")),
            tema: normal(&campo(&fm, "tema")),
            citadas: citadas(&frase),
            frase,
            escolhas,
            fora,
            rel,
            fm,
        });
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    // Só uma decisão aceita substitui outra: proposta não derruba a vigente.
    let substituidas: BTreeSet<usize> = (0..out.len())
        .filter(|&i| {
            out.iter().any(|n| n.rel != out[i].rel && n.fora.is_none() && aponta(&campo(&n.fm, "substitui"), &out[i]))
        })
        .collect();
    for i in substituidas {
        out[i].fora = Some("decisão substituída ou inativa");
    }
    Ok(out)
}

/// Diferenças de escolha entre duas decisões, sem olhar se o contexto permite compará-las.
fn diferencas(a: &Decisao, b: &Decisao) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if aponta(&campo(&a.fm, "contradiz"), b) || aponta(&campo(&b.fm, "contradiz"), a) {
        out.push(("declarada", "uma declara `contradiz:` sobre a outra".to_string()));
    }
    for (k, x) in &a.escolhas {
        if let Some(y) = b.escolhas.get(k).filter(|y| !valores_compativeis(x, y)) {
            let faixa = [x, y].iter().any(|v| v.contains(['<', '>', '^', '~', '*']));
            let (nivel, obs) = if faixa { ("possivel", " (faixa de versões, conferir)") } else { ("divergente", "") };
            out.push((nivel, format!("escolhas.{k}: `{x}` e `{y}`{obs}")));
        }
    }
    // Texto livre só vale quando a chave estruturada não cobre o par.
    if !a.escolhas.is_empty() && !b.escolhas.is_empty() {
        return out;
    }
    for (grupo, nomes) in EXCLUSIVOS {
        let de = |d: &Decisao| nomes.iter().copied().filter(|n| d.citadas.contains_key(n)).collect::<Vec<_>>();
        // Duas tecnologias na mesma frase indicam convivência (produção e testes, por exemplo).
        if let ([x], [y]) = (de(a).as_slice(), de(b).as_slice()) {
            if x != y {
                out.push(("possivel", format!("{grupo}: `{x}` e `{y}`")));
            }
        }
    }
    for (nome, x) in &a.citadas {
        if let Some(y) = b.citadas.get(nome).filter(|y| !versoes_compativeis(x, y)) {
            out.push(("possivel", format!("versão de {nome}: `{x}` e `{y}`")));
        }
    }
    out
}

/// Por que uma diferença de escolha não é contradição.
fn legitima(a: &Decisao, b: &Decisao, declarada: bool) -> Option<&'static str> {
    if let Some(m) = a.fora.or(b.fora) {
        return Some(m);
    }
    if declarada {
        return None;
    }
    if aponta(&campo(&a.fm, "excecao-de"), b) || aponta(&campo(&b.fm, "excecao-de"), a) {
        return Some("exceção declarada");
    }
    let outro = |x: &str, y: &str| !x.is_empty() && !y.is_empty() && x != y;
    if outro(&a.componente, &b.componente) {
        return Some("componentes diferentes");
    }
    if outro(&a.tema, &b.tema) {
        return Some("temas diferentes");
    }
    let dia = |d: &Decisao, k: &str| crate::semana::parse_data(&campo(&d.fm, k));
    let antes = |x: &Decisao, y: &Decisao| matches!((dia(x, "valido-ate"), dia(y, "valido-desde")), (Some(f), Some(i)) if f < i);
    (antes(a, b) || antes(b, a)).then_some("períodos de validade separados")
}

fn lado(d: &Decisao) -> Value {
    json!({"nota": d.rel, "titulo": d.titulo, "data": d.data, "status": campo(&d.fm, "status"),
           "componente": d.componente, "trecho": texto::trecho(&d.frase, "", 200)})
}

pub(crate) fn analisar(v: &Path, hoje: NaiveDate) -> Result<Value, String> {
    let ds = carregar(v, hoje)?;
    let (mut conflitos, mut descartados) = (Vec::new(), Vec::new());
    for (i, a) in ds.iter().enumerate() {
        for b in &ds[i + 1..] {
            let dif = diferencas(a, b);
            if dif.is_empty() {
                continue;
            }
            let declarada = dif.iter().any(|d| d.0 == "declarada");
            if let Some(motivo) = legitima(a, b, declarada) {
                descartados.push(json!({"a": a.rel, "b": b.rel, "motivo": motivo}));
                continue;
            }
            let ordem = |n: &str| ["declarada", "divergente", "possivel"].iter().position(|x| *x == n).unwrap_or(9);
            let nivel = dif.iter().map(|d| d.0).min_by_key(|n| ordem(n)).unwrap();
            let mut motivos: Vec<String> = dif.into_iter().map(|d| d.1).collect();
            if a.componente.is_empty() != b.componente.is_empty() {
                motivos.push("só uma declara `componente`: confirme se é o mesmo".into());
            }
            conflitos.push((ordem(nivel), json!({"nivel": nivel, "motivos": motivos, "a": lado(a), "b": lado(b)})));
        }
    }
    conflitos.sort_by_key(|c| c.0);
    Ok(json!({"decisoes": ds.len(), "conflitos": conflitos.into_iter().map(|c| c.1).collect::<Vec<_>>(), "descartados": descartados}))
}

pub fn rodar(home: &Path, cwd: &Path, a: &Args) -> Result<(), String> {
    a.validar_opcoes(&["--json"])?;
    if a.pos.len() != 1 {
        return Err("execute contradicoes na pasta do projeto".into());
    }
    let v = sessao::achar_vault(home, cwd).ok_or("projeto sem manifesto")?;
    let r = analisar(&v, Local::now().date_naive())?;
    if a.tem("--json") {
        println!("{r}");
        return Ok(());
    }
    let t = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let conflitos = r["conflitos"].as_array().unwrap();
    for c in conflitos {
        let motivos: Vec<String> = c["motivos"].as_array().unwrap().iter().map(t).collect();
        println!("[{}] {}", t(&c["nivel"]), motivos.join("; "));
        for l in [&c["a"], &c["b"]] {
            println!("  - {} ({})\n    {}", t(&l["nota"]), Some(t(&l["data"])).filter(|d| !d.is_empty()).unwrap_or_else(|| "sem data".into()), t(&l["trecho"]));
        }
    }
    if conflitos.is_empty() {
        println!("Nenhuma contradição encontrada em {} decisões.", r["decisoes"]);
    } else {
        println!("Data não decide sozinha. Se uma superou a outra, registre `substitui:`; se convivem, `componente:` ou `excecao-de:`.");
    }
    let fora = r["descartados"].as_array().unwrap().len();
    if fora > 0 {
        println!("{fora} par(es) com escolhas diferentes e explicação legítima (detalhes em --json).");
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn negacoes_nao_contam_como_escolha() {
        for (frase, esperado) in [
            ("Usar SQLite em vez de PostgreSQL.", "sqlite"),
            ("Não usar Postgres, usar SQLite", "sqlite"),
            ("Migrar de MySQL para Postgres", "postgresql"),
            ("Substituir o MongoDB por SQLite", "sqlite"),
            ("SQLite, sem servidor PostgreSQL", "sqlite"),
        ] {
            assert_eq!(citadas(frase).keys().copied().collect::<Vec<_>>(), [esperado], "{frase}");
        }
        assert_eq!(citadas("Adotar Node.js 20")["node"], "20");
        assert!(citadas("o sqlite-vec fica para depois").is_empty());
    }

    #[test]
    fn versao_mais_precisa_e_compativel() {
        assert!(versoes_compativeis("18", "18.2"));
        assert!(!versoes_compativeis("18.1", "18.2"));
        assert!(valores_compativeis("sqlite", "sqlite 3.45"));
        assert!(!valores_compativeis("sqlite 3.40", "sqlite 3.45"));
    }
}
