//! Biblioteca entre projetos. Cada vault é dono de suas soluções e de suas
//! aplicações. Somente a projeção permitida entra no índice de consulta.
use crate::{
    args::Args,
    busca,
    cli::json_bonito,
    disco,
    indice::{self, Ambiente},
    sessao, vault,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

type R<T> = Result<T, String>;
const NAO_VISIVEL: &str = "solução indisponível neste escopo";
const CAB: &str = "# Biblioteca local de soluções\n\n```json\n";
const FIM: &str = "\n```\n";
fn erro(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn agora() -> String {
    chrono::Utc::now().to_rfc3339()
}
fn hash(dados: &impl Serialize) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(dados).unwrap()))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Caso {
    id: String,
    data: String,
    titulo: String,
    sintoma: String,
    causa: String,
    correcao: String,
    restricoes: String,
    stack: String,
    versao: String,
    condicao: String,
    descartada: Option<String>,
    motivo: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Solucao {
    caso: Caso,
    escopo: String,
    autorizado: Option<String>,
    resumo: Option<String>,
    evidencia: Option<String>,
    validada: Option<String>,
    revisao: Option<String>,
    aprovada: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Aplicacao {
    id: String,
    versao_solucao: String,
    data: String,
    resultado: String,
    evidencia: String,
    motivo: Option<String>,
    compartilhar: bool,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Biblioteca {
    solucoes: Vec<Solucao>,
    aplicacoes: Vec<Aplicacao>,
}

fn arquivo(v: &Path) -> R<PathBuf> {
    let pasta = v.join(".cemv");
    let arq = pasta.join("solucoes.md");
    if v.is_symlink()
        || v.join("_secondbrain.md").is_symlink()
        || pasta.is_symlink()
        || arq.is_symlink()
    {
        return Err("link simbólico não permitido na biblioteca".into());
    }
    Ok(arq)
}
fn ler(v: &Path) -> R<Biblioteca> {
    let arq = arquivo(v)?;
    if !arq.try_exists().map_err(erro)? {
        return Ok(Biblioteca::default());
    }
    let texto = fs::read_to_string(arq).map_err(erro)?;
    let raw = texto
        .strip_prefix(CAB)
        .and_then(|s| s.strip_suffix(FIM))
        .ok_or("formato inválido em .cemv/solucoes.md")?;
    serde_json::from_str(raw).map_err(|_| "biblioteca inválida, confira o JSON local".into())
}
fn salvar(v: &Path, b: &Biblioteca) -> R<()> {
    let arq = arquivo(v)?;
    let pasta = arq.parent().unwrap();
    disco::criar_pasta(pasta).map_err(erro)?;
    // Não incluir a biblioteca privada no próximo git add de um vault versionado.
    let ignorar = pasta.join(".gitignore");
    if !ignorar.try_exists().map_err(erro)? {
        use std::io::Write;
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&ignorar)
            .and_then(|mut f| f.write_all(b"/solucoes.md\n/.cemvtmp-*\n"))
            .map_err(erro)?;
    }
    let conteudo = format!(
        "{CAB}{}{FIM}",
        serde_json::to_string_pretty(b).map_err(erro)?
    );
    disco::gravar_atomico(&arq, &conteudo, 0o600).map_err(erro)
}

fn obrigatorio(a: &Args, k: &str) -> R<String> {
    let v = a
        .val(k)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("informe {k}"))?;
    if v.chars().any(char::is_control) || v.len() > 4096 || !vault::segredos(v, false).is_empty() {
        return Err(format!(
            "revise {k}: conteúdo sensível, extenso ou inválido"
        ));
    }
    Ok(v.into())
}
fn novo(a: &Args) -> R<Solucao> {
    let mut bytes = [0u8; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(erro)?;
    let tentativa = a.tem("--descartada") || a.tem("--motivo");
    let caso = Caso {
        id: format!("S-{:032x}", u128::from_be_bytes(bytes)),
        data: agora(),
        titulo: obrigatorio(a, "--titulo")?,
        sintoma: obrigatorio(a, "--sintoma")?,
        causa: obrigatorio(a, "--causa")?,
        correcao: obrigatorio(a, "--correcao")?,
        restricoes: obrigatorio(a, "--restricoes")?,
        stack: obrigatorio(a, "--stack")?,
        versao: obrigatorio(a, "--versao")?,
        condicao: obrigatorio(a, "--condicao")?,
        descartada: tentativa
            .then(|| obrigatorio(a, "--descartada"))
            .transpose()?,
        motivo: tentativa.then(|| obrigatorio(a, "--motivo")).transpose()?,
    };
    Ok(Solucao {
        caso,
        escopo: "privado".into(),
        autorizado: None,
        resumo: None,
        evidencia: None,
        validada: None,
        revisao: None,
        aprovada: None,
    })
}

// A escolha do registro nunca eleva a política do manifesto.
fn politica(v: &Path) -> &'static str {
    let Ok(t) = fs::read_to_string(v.join("_secondbrain.md")) else {
        return "nenhum";
    };
    let Some(fm) = t
        .strip_prefix("---\n")
        .or_else(|| t.strip_prefix("---\r\n"))
        .and_then(|s| s.split_once("\n---").map(|x| x.0))
    else {
        return "nenhum";
    };
    let Ok(docs) = yaml_rust2::YamlLoader::load_from_str(fm) else {
        return "nenhum";
    };
    let m = vault::manifesto(&t);
    if fm.lines().filter(|l| l.starts_with("crossmem:")).count() != 1 {
        return "nenhum";
    }
    if docs.len() != 1
        || !m.invalidos.is_empty()
        || docs[0]["crossmem"].as_str() != Some(m.crossmem.as_str())
    {
        return "nenhum";
    }
    vault::politica(&m.sens, &m.crossmem)
}
struct Fonte {
    local: bool,
    politica: &'static str,
    dados: Biblioteca,
}
fn fontes(amb: &Ambiente, v: &Path) -> R<Vec<Fonte>> {
    let mut out = vec![Fonte {
        local: true,
        politica: politica(v),
        dados: ler(v)?,
    }];
    for pasta in indice::vaults(amb) {
        if pasta == v || !arquivo(&pasta).is_ok_and(|p| p.is_file()) {
            continue;
        }
        let pol = politica(&pasta);
        if pol == "nenhum" {
            continue;
        }
        if let Ok(dados) = ler(&pasta) {
            out.push(Fonte {
                local: false,
                politica: pol,
                dados,
            })
        }
    }
    Ok(out)
}
fn compativel(c: &Caso, a: &Args) -> &'static str {
    let mut falta = false;
    for (k, esperado) in [
        ("--stack", &c.stack),
        ("--versao", &c.versao),
        ("--condicao", &c.condicao),
    ] {
        match a.val(k).map(str::trim) {
            None | Some("") => falta = true,
            Some(x) if !x.eq_ignore_ascii_case(esperado) => return "incompativel",
            _ => {}
        }
    }
    if falta {
        "pendente"
    } else {
        "compativel"
    }
}
impl Solucao {
    fn validada(&self) -> bool {
        self.evidencia.is_some() && self.validada == Some(hash(&self.caso))
    }
    fn versao(&self) -> String {
        hash(&(&self.caso, &self.resumo, &self.evidencia))
    }
    // O resumo aprovado fica vinculado à revisão exata. A impressão digital
    // detecta mudanças acidentais, não autentica autores no computador local.
    fn autorizacao(&self) -> String {
        hash(&(&self.escopo, self.versao()))
    }
    fn escopo_externo(&self, politica: &str) -> &'static str {
        if self.autorizado.as_ref() != Some(&self.autorizacao()) {
            return "privado";
        }
        match (politica, self.escopo.as_str()) {
            ("completo", "resumo") if self.validada() && self.resumo.is_some() => "resumo",
            ("titulos" | "completo", "titulo" | "resumo") => "titulo",
            _ => "privado",
        }
    }
    fn projetar(&self, origem: &Fonte, fontes: &[Fonte], a: &Args) -> Option<Value> {
        let acesso = if origem.local {
            "local"
        } else {
            self.escopo_externo(origem.politica)
        };
        if acesso == "privado" {
            return None;
        }
        let c = &self.caso;
        let mut r = json!({"id":c.id,"titulo":c.titulo,"acesso":acesso});
        if acesso == "titulo" {
            return Some(r);
        }
        let versao = self.versao();
        let mut locais = Vec::new();
        let mut alertas = false;
        let mut pendente = false;
        let mut reutilizada = false;
        let mut provas = Vec::new();
        for f in fontes {
            if std::ptr::eq(f, origem) {
                continue;
            }
            let mut ultima_falhou = false;
            for ev in &f.dados.aplicacoes {
                if ev.id != c.id || ev.versao_solucao != versao {
                    continue;
                }
                if f.local {
                    locais.push(ev)
                }
                if !(f.local || f.politica == "completo" && ev.compartilhar) {
                    continue;
                }
                ultima_falhou = ev.resultado == "falha";
                if ultima_falhou {
                    alertas = true
                }
                if ev.resultado == "sucesso" && ev.compartilhar && f.politica == "completo" {
                    reutilizada = true
                }
                if ev.compartilhar && f.politica == "completo" {
                    provas.push(hash(ev))
                }
            }
            pendente |= ultima_falhou;
        }
        provas.sort();
        let assinatura = hash(&(&versao, &provas));
        let estado = if !self.validada() {
            "registrada"
        } else if !reutilizada || pendente {
            "validada"
        } else if self.aprovada.as_ref() == Some(&assinatura) && self.revisao.is_some() {
            "padronizada"
        } else {
            "reutilizada"
        };
        let compat = compativel(c, a);
        r["estado"] = json!(estado);
        r["stack"] = json!(c.stack);
        r["versao"] = json!(c.versao);
        r["condicao"] = json!(c.condicao);
        r["compatibilidade"] = json!(compat);
        r["resumo"] = json!(self.resumo);
        r["revisao_id"] = json!(versao);
        r["pode_adaptar"] = json!(self.validada() && compat == "compativel" && !pendente);
        r["falha_pendente"] = json!(pendente);
        if alertas {
            r["alerta"] =
                json!("Falha anterior registrada. Reavaliar as condições antes de reutilizar.")
        }
        if origem.local {
            r.as_object_mut().unwrap().extend(
                serde_json::to_value(c)
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .clone(),
            );
            r["evidencia"] = json!(self.evidencia);
            r["escopo"] = json!(self.escopo);
            r["revisao"] = json!(self.revisao);
            r["assinatura"] = json!(assinatura);
            r["acesso_externo"] = json!(self.escopo_externo(origem.politica));
        } else {
            r["historico_local"] = json!(locais)
        }
        Some(r)
    }
}

fn por_id(fs: &[Fonte], id: &str, a: &Args) -> R<Value> {
    let mut itens = fs.iter().flat_map(|f| {
        f.dados
            .solucoes
            .iter()
            .filter(|s| s.caso.id == id)
            .filter_map(|s| s.projetar(f, fs, a))
    });
    let v = itens.next().ok_or(NAO_VISIVEL)?;
    if itens.next().is_some() {
        return Err("ID ambíguo, confira as cópias da biblioteca".into());
    }
    Ok(v)
}
fn consultar(fs: &[Fonte], a: &Args, qs: &[String], externas: bool, k: usize) -> R<Vec<Value>> {
    let itens: Vec<_> = fs
        .iter()
        .filter(|f| !externas || !f.local)
        .flat_map(|f| f.dados.solucoes.iter().filter_map(|s| s.projetar(f, fs, a)))
        .collect();
    if itens.is_empty() || k == 0 {
        return Ok(vec![]);
    }
    let db = indice::indice_de_solucoes(&itens).map_err(erro)?;
    let hits = busca::hibrida_multi(&db, qs, itens.len(), &busca::Filtro { sem_politica: true, sem_vetores: true, ..Default::default() }).map_err(erro)?;
    let mut resultados: Vec<_> = hits
        .into_iter()
        .map(|h| itens[h.row.id as usize - 1].clone())
        .collect();
    resultados.sort_by_key(|v| match v["compatibilidade"].as_str() {
        Some("compativel") => 0,
        Some("pendente") => 1,
        _ => 2,
    });
    resultados.truncate(k);
    Ok(resultados)
}
pub(crate) fn recall(
    amb: &Ambiente,
    cwd: &Path,
    a: &Args,
    qs: &[String],
    k: usize,
) -> R<Vec<Value>> {
    let Some(v) = sessao::achar_vault(&amb.home, cwd) else {
        return Ok(vec![]);
    };
    let externas = a.pos[0] != "prevenir" && !a.tem("--todos-projetos");
    let mut itens = consultar(&fontes(amb, &v)?, a, qs, externas, k)?;
    for item in &mut itens {
        // Recall não transporta provas locais nem o motivo confidencial de uma falha.
        item.as_object_mut().unwrap().retain(|chave, _| {
            matches!(
                chave.as_str(),
                "id" | "titulo"
                    | "acesso"
                    | "stack"
                    | "versao"
                    | "condicao"
                    | "compatibilidade"
                    | "estado"
                    | "resumo"
                    | "alerta"
                    | "pode_adaptar"
                    | "revisao_id"
            )
        });
        item["tipo"] = json!("solucao");
        item["title"] = item["titulo"].clone();
        item["ref"] = json!(format!("solucao:{}", item["id"].as_str().unwrap()));
        item["restrito"] = json!(item["acesso"] == "titulo");
    }
    Ok(itens)
}

fn alterar(a: &Args, fs: &mut [Fonte], cmd: &str) -> R<Value> {
    if cmd == "registrar" {
        let sol = novo(a)?;
        let c = &sol.caso;
        if let Some(anterior) = fs[0].dados.solucoes.iter().map(|s| &s.caso).find(|x| {
            (
                &x.titulo,
                &x.sintoma,
                &x.causa,
                &x.correcao,
                &x.restricoes,
                &x.stack,
                &x.versao,
                &x.condicao,
                &x.descartada,
                &x.motivo,
            ) == (
                &c.titulo,
                &c.sintoma,
                &c.causa,
                &c.correcao,
                &c.restricoes,
                &c.stack,
                &c.versao,
                &c.condicao,
                &c.descartada,
                &c.motivo,
            )
        }) {
            return Err(format!("solução já registrada como {}", anterior.id));
        }
        let id = sol.caso.id.clone();
        fs[0].dados.solucoes.push(sol);
        return por_id(fs, &id, a);
    }
    let id = a.p(2, "o ID da solução")?;
    let atual = por_id(fs, id, a)?;
    if cmd == "aplicar" {
        if atual["acesso"] != "resumo" || atual["compatibilidade"] != "compativel" {
            return Err("é necessário resumo validado de outro projeto, stack, versão e condição compatíveis".into());
        }
        if a.val("--revisao-id")
            .is_some_and(|rev| atual["revisao_id"] != rev)
        {
            return Err("a revisão mudou, confira o resumo novamente".into());
        }
        let resultado = obrigatorio(a, "--resultado")?;
        if !matches!(resultado.as_str(), "sucesso" | "falha") {
            return Err("resultado deve ser sucesso ou falha".into());
        }
        if resultado == "sucesso" && a.tem("--motivo") {
            return Err("--motivo é exclusivo de falhas".into());
        }
        let motivo = if resultado == "falha" {
            Some(obrigatorio(a, "--motivo")?)
        } else {
            None
        };
        let ev = Aplicacao {
            id: id.into(),
            versao_solucao: atual["revisao_id"].as_str().unwrap().into(),
            data: agora(),
            resultado,
            evidencia: obrigatorio(a, "--evidencia")?,
            motivo,
            compartilhar: a.tem("--confirmo"),
        };
        fs[0].dados.aplicacoes.push(ev);
    } else {
        let s = fs[0]
            .dados
            .solucoes
            .iter_mut()
            .find(|s| s.caso.id == id)
            .ok_or(NAO_VISIVEL)?;
        match cmd {
            "validar" => {
                s.evidencia = Some(obrigatorio(a, "--evidencia")?);
                s.validada = Some(hash(&s.caso));
                s.aprovada = None;
            }
            "compartilhar" => {
                let escopo = obrigatorio(a, "--escopo")?;
                if escopo != "privado" && a.tem("--sim") && !a.tem("--confirmo") {
                    return Err("revise o conteúdo e confirme com --confirmo".into());
                }
                if escopo != "resumo" && a.tem("--resumo") {
                    return Err("resumo incompatível com o escopo".into());
                }
                s.resumo = match escopo.as_str() {
                    "resumo" if s.validada() => Some(obrigatorio(a, "--resumo")?),
                    "privado" | "titulo" => None,
                    _ => return Err("use privado, titulo ou resumo com validação da origem".into()),
                };
                s.escopo = escopo;
                s.autorizado = (s.escopo != "privado").then(|| s.autorizacao());
                s.aprovada = None;
            }
            "padronizar" => {
                if atual["estado"] != "reutilizada" || (a.tem("--sim") && !a.tem("--confirmo")) {
                    return Err(
                        "exige reutilização comprovada e revisão aprovada com --confirmo".into(),
                    );
                }
                s.revisao = Some(obrigatorio(a, "--revisao")?);
                s.aprovada = Some(atual["assinatura"].as_str().unwrap().into());
            }
            _ => return Err("ação desconhecida".into()),
        }
    }
    por_id(fs, id, a)
}

pub fn rodar(amb: &Ambiente, a: &Args, cwd: &Path) -> R<()> {
    let saida = executar(amb, a, cwd)?;
    let leitura = matches!(a.p(1, "a ação de solucao")?, "buscar" | "ver" | "historico");
    if !a.tem("--json") && !leitura && !a.tem("--sim") {
        println!("Prévia. Repita com --sim para gravar.")
    }
    println!("{}", json_bonito(&saida));
    Ok(())
}

pub(crate) fn executar(amb: &Ambiente, a: &Args, cwd: &Path) -> R<Value> {
    let cmd = a.p(1, "a ação de solucao")?;
    let opcoes: &[&str] = match cmd {
        "registrar" => &[
            "--titulo",
            "--sintoma",
            "--causa",
            "--correcao",
            "--restricoes",
            "--descartada",
            "--motivo",
            "--stack",
            "--versao",
            "--condicao",
        ],
        "aplicar" => &[
            "--resultado",
            "--revisao-id",
            "--motivo",
            "--evidencia",
            "--stack",
            "--versao",
            "--condicao",
            "--confirmo",
        ],
        "compartilhar" => &["--escopo", "--resumo", "--confirmo"],
        "validar" => &["--evidencia"],
        "padronizar" => &["--revisao", "--confirmo"],
        "historico" => &[],
        "buscar" | "ver" => &["--stack", "--versao", "--condicao", "--limit"],
        _ => return Err(
            "ações: registrar, validar, compartilhar, buscar, ver, aplicar, historico, padronizar"
                .into(),
        ),
    };
    let leitura = matches!(cmd, "buscar" | "ver" | "historico");
    let mut aceitas = opcoes.to_vec();
    aceitas.push("--json");
    if !leitura {
        aceitas.push("--sim")
    }
    a.validar_opcoes(&aceitas)?;
    if a.pos.len() != if cmd == "registrar" { 2 } else { 3 } {
        return Err("confira os argumentos de cemv solucao --help".into());
    }
    let v = sessao::achar_vault(&amb.home, cwd)
        .ok_or("execute na pasta de um projeto com manifesto")?;
    let sim = a.tem("--sim");
    let _trava = if sim {
        let f = fs::File::open(&v).map_err(erro)?;
        f.lock().map_err(erro)?;
        Some(f)
    } else {
        None
    };
    let mut fs = fontes(amb, &v)?;
    let saida = match cmd {
        "buscar" => Value::Array(consultar(
            &fs,
            a,
            &[a.pos[2].clone()],
            false,
            a.num("--limit", 6usize)?,
        )?),
        "historico" => json!(fs[0]
            .dados
            .aplicacoes
            .iter()
            .filter(|ev| ev.id == a.pos[2])
            .collect::<Vec<_>>()),
        "ver" => por_id(&fs, &a.pos[2], a)?,
        _ => {
            let mut r = alterar(a, &mut fs, cmd)?;
            if sim {
                salvar(&v, &fs[0].dados)?
            }
            r["gravado"] = json!(sim);
            r
        }
    };
    Ok(saida)
}

/// Biblioteca visível de um projeto: as próprias e as que outros autorizaram, pela mesma projeção da busca.
pub(crate) fn listar(amb: &Ambiente, v: &Path) -> R<Vec<Value>> {
    let fs = fontes(amb, v)?;
    let a = Args::novo(std::iter::empty());
    Ok(fs.iter().flat_map(|f| f.dados.solucoes.iter().filter_map(|s| s.projetar(f, &fs, &a))).collect())
}

pub(crate) fn para_comparar(v: &Path) -> R<Vec<(String, String)>> {
    Ok(ler(v)?
        .solucoes
        .into_iter()
        .map(|s| {
            let c = s.caso;
            (
                format!("solucao:{}", c.id),
                format!(
                    "{} {} {} {} {}",
                    c.titulo, c.sintoma, c.causa, c.correcao, c.restricoes
                ),
            )
        })
        .collect())
}

/// (id, stack, versão) das soluções locais, para conferir contra as dependências atuais.
pub(crate) fn versoes(v: &Path) -> R<Vec<(String, String, String)>> {
    Ok(ler(v)?.solucoes.into_iter().map(|s| (s.caso.id, s.caso.stack, s.caso.versao)).collect())
}
