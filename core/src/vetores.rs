//! Busca por significado, opcional e local. Só existe com a feature `vetores` e com um modelo instalado
//! (`CEMV_MODELO` ou `~/.local/share/cemv/modelo/`); sem isso a busca é a lexical de sempre.
//! A pasta tem `model.onnx`, `tokenizer.json`, `modelo.json` e o ONNX Runtime (ou `CEMV_ONNXRUNTIME`).
//! Vetores ficam na tabela `vetores` do índice e saem junto com os trechos.
use rusqlite::Connection;
use serde::Deserialize;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub nome: String,
    pub revisao: String,
    #[serde(default)]
    pub prefixo_consulta: String,
    #[serde(default)]
    pub prefixo_trecho: String,
    /// Similaridade mínima para um trecho entrar no resultado.
    pub limiar: f32,
    /// Similaridade a partir da qual o trecho conta como evidência suficiente.
    pub evidencia: f32,
}

impl Config {
    pub fn id(&self) -> String {
        format!("{}@{}", self.nome, self.revisao)
    }
}

fn pasta() -> Option<std::path::PathBuf> {
    let p = crate::indice::env("MODELO").map(std::path::PathBuf::from).or_else(|| {
        let home = std::path::PathBuf::from(std::env::var("HOME").ok()?);
        Some(crate::indice::dado(&home, "modelo"))
    })?;
    p.join("modelo.json").is_file().then_some(p)
}

/// O `modelo.json` instalado, sem carregar o modelo.
pub fn config() -> Option<Config> {
    cfg!(feature = "vetores").then(pasta)??.join("modelo.json").to_str()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
}

#[cfg(feature = "vetores")]
mod motor {
    use super::{pasta, Config};
    use ort::{session::Session, value::Tensor};
    use std::{
        path::PathBuf,
        sync::{Mutex, OnceLock},
    };
    use tokenizers::Tokenizer;

    pub struct Modelo {
        pub config: Config,
        sessao: Mutex<Session>,
        tokens: Tokenizer,
    }

    fn carregar(p: PathBuf) -> Result<Modelo, String> {
        let e = |x: &dyn std::fmt::Display| x.to_string();
        let config: Config = serde_json::from_str(&std::fs::read_to_string(p.join("modelo.json")).map_err(|x| e(&x))?).map_err(|x| e(&x))?;
        let runtime = crate::indice::env("ONNXRUNTIME").map(PathBuf::from).unwrap_or_else(|| p.join("libonnxruntime.so"));
        let ambiente = ort::init_from(runtime).map_err(|x| e(&x))?.with_telemetry(false).build().map_err(|x| e(&x))?;
        let nucleos = std::thread::available_parallelism().map_or(2, |n| n.get().min(4));
        let sessao = Session::builder(&ambiente).map_err(|x| e(&x))?
            .with_intra_threads(nucleos).map_err(|x| e(&x))?
            .commit_from_file(p.join("model.onnx")).map_err(|x| e(&x))?;
        let mut tokens = Tokenizer::from_file(p.join("tokenizer.json")).map_err(|x| e(&x))?;
        tokens.with_truncation(Some(tokenizers::TruncationParams { max_length: 512, ..Default::default() })).map_err(|x| e(&x))?;
        tokens.with_padding(None);
        Ok(Modelo { config, sessao: Mutex::new(sessao), tokens })
    }

    /// Carregado uma vez por processo. Falha vira aviso e a busca segue lexical.
    pub fn modelo() -> Option<&'static Modelo> {
        static M: OnceLock<Option<Modelo>> = OnceLock::new();
        M.get_or_init(|| {
            carregar(pasta()?).map_err(|e| eprintln!("cemv: busca por significado indisponível ({e}); usando só a busca por palavras")).ok()
        })
        .as_ref()
    }

    impl Modelo {
        /// Vetor unitário: média dos tokens do último estado.
        pub fn vetor(&self, texto: &str) -> Result<Vec<f32>, String> {
            let e = |x: &dyn std::fmt::Display| x.to_string();
            let enc = self.tokens.encode(texto, true).map_err(|x| e(&x))?;
            let n = enc.get_ids().len();
            let tensor = |v: Vec<i64>| Tensor::from_array(([1usize, n], v)).map_err(|x| e(&x));
            let mut sessao = self.sessao.lock().map_err(|x| e(&x))?;
            let mut entradas = Vec::new();
            for nome in sessao.inputs().iter().map(|i| i.name().to_string()).collect::<Vec<_>>() {
                let dados = match nome.as_str() {
                    "input_ids" => enc.get_ids().iter().map(|&x| x as i64).collect(),
                    "attention_mask" => vec![1i64; n],
                    "token_type_ids" => vec![0i64; n],
                    outro => return Err(format!("entrada de modelo não suportada: {outro}")),
                };
                entradas.push((nome, tensor(dados)?));
            }
            let saida = sessao.run(entradas).map_err(|x| e(&x))?;
            let (forma, dados) = saida[0].try_extract_tensor::<f32>().map_err(|x| e(&x))?;
            let dim = *forma.last().ok_or("saída vazia")? as usize;
            let mut v = vec![0f32; dim];
            for token in dados.chunks_exact(dim) {
                v.iter_mut().zip(token).for_each(|(a, b)| *a += b);
            }
            let norma = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::EPSILON);
            v.iter_mut().for_each(|x| *x /= norma);
            Ok(v)
        }
    }
}

#[cfg(not(feature = "vetores"))]
mod motor {
    pub struct Modelo {
        pub config: super::Config,
    }
    pub fn modelo() -> Option<&'static Modelo> {
        None
    }
    impl Modelo {
        pub fn vetor(&self, _: &str) -> Result<Vec<f32>, String> {
            Err("compilado sem a feature `vetores`".into())
        }
    }
}

pub use motor::{modelo, Modelo};

fn blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Gera o que falta: trechos novos (os antigos saem com os trechos) ou feitos por outro modelo.
/// Sem nada a gerar, o modelo nem é carregado.
pub fn sincronizar(c: &Connection) -> Result<usize, String> {
    let e = |x: rusqlite::Error| x.to_string();
    let Some(id) = config().map(|x| x.id()) else { return Ok(0) };
    let faltam: Vec<(i64, String, String, String)> = c.prepare(
        "select ch.id, coalesce(n.title,''), coalesce(ch.heading,''), coalesce(ch.text,'') from chunks ch join notes n on n.id=ch.note_id \
         left join vetores v on v.chunk_id=ch.id and v.modelo=?1 where v.chunk_id is null order by ch.id").map_err(e)?
        .query_map([&id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(e)?.collect::<Result<_, _>>().map_err(e)?;
    if faltam.is_empty() {
        return Ok(0);
    }
    let Some(m) = modelo() else { return Ok(0) };
    // em lotes: interromper no meio não perde o que já foi feito
    for lote in faltam.chunks(64) {
        let mut prontos = Vec::new();
        for (chunk, titulo, secao, texto) in lote {
            let secao = if secao == "Introdução" || secao == titulo { "" } else { secao };
            prontos.push((chunk, m.vetor(&format!("{}{titulo}\n{secao}\n{texto}", m.config.prefixo_trecho))?));
        }
        c.execute_batch("begin immediate").map_err(e)?;
        for (chunk, v) in prontos {
            // outro processo pode ter removido o trecho enquanto o vetor era calculado
            c.execute("insert or replace into vetores(chunk_id,modelo,dim,v) select id,?2,?3,?4 from chunks where id=?1",
                rusqlite::params![chunk, id, v.len() as i64, blob(&v)]).map_err(e)?;
        }
        c.execute_batch("commit").map_err(e)?;
    }
    Ok(faltam.len())
}

/// Os `limite` trechos mais próximos entre os que o leitor pode ver (`aberto` é a mesma regra da busca lexical,
/// com `?1` = sem política e `?2` = leitor). Comparação exata: o filtro vale antes de ordenar.
pub(crate) fn semelhantes(c: &Connection, m: &Modelo, consulta: &str, aberto: &str, sem_politica: bool, leitor: &str, limite: usize) -> Vec<(i64, f32)> {
    let Ok(q) = m.vetor(&format!("{}{consulta}", m.config.prefixo_consulta)) else { return Vec::new() };
    let sql = format!("select v.chunk_id, v.v from vetores v join chunks ch on ch.id=v.chunk_id join notes n on n.id=ch.note_id \
        where {aberto} and v.modelo=?3 and v.dim=?4");
    let mut achados: Vec<(i64, f32)> = c.prepare(&sql).and_then(|mut st| {
        st.query_map(rusqlite::params![sem_politica, leitor, m.config.id(), q.len() as i64], |r| {
            let sim = r.get_ref(1)?.as_blob()?.chunks_exact(4).zip(&q)
                .map(|(b, x)| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * x).sum::<f32>();
            Ok((r.get(0)?, sim))
        })?.collect()
    }).unwrap_or_default();
    achados.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    achados.truncate(limite);
    achados
}
