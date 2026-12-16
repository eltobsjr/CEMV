//! Argumentos do comando `cemv`: posicionais e opções, sem dependência externa.

use indexmap::IndexMap;
use std::str::FromStr;

const SEM_VALOR: &[&str] = &["--markdown", "--full", "--json", "--sim", "--todos", "--todos-projetos", "--all", "--confirmo", "--dry-run", "--sem-politica",
    "--incluir-referencias", "--ocultos", "--aplicar", "--limpar", "--sem-propagar", "--gravar", "--sem-gravar", "--layout", "--recompute", "--tarefas", "--todas", "--write", "--stdout", "--documentos"];

pub struct Args {
    pub pos: Vec<String>,
    op: IndexMap<String, Vec<String>>,
}

impl Args {
    pub fn novo(v: impl Iterator<Item = String>) -> Self {
        let (mut pos, mut op) = (Vec::new(), IndexMap::<String, Vec<String>>::new());
        let mut it = v.peekable();
        while let Some(a) = it.next() {
            // `--aplicar` é uma chave na revisão do quadro e leva o nível na conciliação
            if a == "--aplicar" && it.peek().is_some_and(|x| ["A", "B", "C"].contains(&x.as_str())) {
                op.entry(a).or_default().push(it.next().unwrap_or_default());
            } else if SEM_VALOR.contains(&a.as_str()) {
                op.entry(a).or_default();
            } else if let Some((n, v)) = a.split_once('=').filter(|x| x.0.starts_with("--")) {
                op.entry(n.into()).or_default().push(v.into());
            } else if a.starts_with("--") {
                op.entry(a).or_default().push(it.next().unwrap_or_default());
            } else {
                pos.push(a);
            }
        }
        Args { pos, op }
    }
    pub fn validar_opcoes(&self, aceitas: &[&str]) -> Result<(), String> {
        for (nome, valores) in &self.op {
            if !aceitas.contains(&nome.as_str()) || valores.len() > 1
                || (SEM_VALOR.contains(&nome.as_str()) && !valores.is_empty()) {
                return Err(format!("opção inválida ou repetida: {nome}"));
            }
        }
        Ok(())
    }
    pub fn tem(&self, n: &str) -> bool {
        self.op.contains_key(n)
    }
    pub fn val(&self, n: &str) -> Option<&str> {
        self.op.get(n).and_then(|v| v.last()).map(String::as_str)
    }
    /// Número de uma opção, ou o padrão. Valor que não é número é erro (como no `argparse`).
    pub fn num<T: FromStr>(&self, n: &str, padrao: T) -> Result<T, String> {
        self.val(n).map_or(Ok(padrao), |v| v.parse().map_err(|_| format!("valor inválido para {n}: {v}")))
    }
    /// Opção repetível (`--tambem`, `--etiqueta`).
    pub fn varios(&self, n: &str) -> Vec<String> {
        self.op.get(n).cloned().unwrap_or_default()
    }
    pub fn p(&self, i: usize, nome: &str) -> Result<&str, String> {
        self.pos.get(i).map(String::as_str).ok_or_else(|| format!("falta {nome} (veja `cemv` sem argumentos)"))
    }
}
