//! Projetos que ainda não têm CEMV: achá-los e abrir o assistente escolhido para configurar, fazendo perguntas.
//! A janela não cria nada no projeto; quem grava é o assistente, com o dono respondendo no terminal.
use crate::indice::{self, Ambiente};
use crate::retomar;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

const SINAIS: [&str; 8] = [".git", "package.json", "Cargo.toml", "pubspec.yaml", "pyproject.toml", "go.mod", "pom.xml", "composer.json"];
const PULAR: [&str; 6] = ["node_modules", "target", "vendor", "build", "dist", "venv"];
const LIMITE: usize = 60;

fn tem_vault(p: &Path) -> bool {
    fs::read_dir(p).into_iter().flatten().flatten().any(|e| e.path().is_dir() && e.file_name().to_string_lossy().ends_with("SecondBrain"))
}

/// Desce até achar um projeto; não entra em projeto, em pasta com vault, oculta, de dependências ou excluída pelo dono.
fn andar(dir: &Path, nivel: usize, excluidas: &std::collections::HashSet<String>, achados: &mut Vec<PathBuf>) {
    if nivel > 4 || achados.len() >= LIMITE || (nivel > 0 && tem_vault(dir)) {
        return;
    }
    if nivel > 0 && SINAIS.iter().any(|s| dir.join(s).exists()) {
        achados.push(dir.to_path_buf());
        return;
    }
    let mut filhos: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    filhos.sort();
    for f in filhos {
        let nome = f.file_name().unwrap_or_default().to_string_lossy();
        if !nome.starts_with('.') && !PULAR.contains(&nome.as_ref()) && !excluidas.contains(nome.as_ref()) {
            andar(&f, nivel + 1, excluidas, achados);
        }
    }
}

pub fn sem_cemv(amb: &Ambiente) -> R<Value> {
    let mut achados = Vec::new();
    andar(&amb.home, 0, &indice::ignorar_extra(amb), &mut achados);
    let mut r = retomar::disponiveis(amb);
    r["projetos"] = achados.iter().map(|p| json!({"nome": p.file_name().unwrap_or_default().to_string_lossy(), "pasta": p})).collect();
    Ok(r)
}

fn prompt(perfil: &str) -> String {
    let escolha = if perfil == "recomendado" {
        "recomende o perfil (essencial, estruturado ou completo), explique em uma frase e espere minha escolha".to_string()
    } else {
        format!("use o perfil {perfil}; se achar que não serve, diga por quê e espere")
    };
    format!("Configure o CEMV neste projeto com a skill cemv-setup.\n\
1. Explore o projeto antes de perguntar (stack, estrutura, testes, CI).\n\
2. Pergunte uma coisa de cada vez: objetivo, o que está em andamento, comandos de teste e build, regras deste projeto, dados sensíveis e o que os outros projetos podem ver.\n\
3. Perfil: {escolha}.\n\
4. Antes de gravar, mostre a lista exata do que será criado ou alterado e espere meu sim. Não sobrescreva nada.\n\
5. Crie o vault, as regras no CLAUDE.md do projeto e o ESTADO.md. Se alguma regra valer para todos os projetos, proponha pela skill cemv-regras.\n\
6. No fim, rode cemv check e cemv index.")
}

/// Sem `sim`, devolve o que será aberto. Com `sim`, abre o terminal com o prompt confirmado.
pub fn preparar(amb: &Ambiente, p: &Value) -> R<Value> {
    let pedida = p["pasta"].as_str().map(str::trim).filter(|x| !x.is_empty()).ok_or("informe a pasta do projeto")?;
    let pedida = pedida.strip_prefix("~/").map(|r| amb.home.join(r)).unwrap_or_else(|| PathBuf::from(pedida));
    let pasta = pedida.canonicalize().map_err(|_| "essa pasta não existe")?;
    let casa = amb.home.canonicalize().map_err(|e| e.to_string())?;
    if !pasta.is_dir() || pasta == casa || !pasta.starts_with(&casa) {
        return Err("escolha a pasta de um projeto dentro da sua pasta pessoal".into());
    }
    if tem_vault(&pasta) {
        return Err("esse projeto já tem vault; veja em Projetos".into());
    }
    let perfil = p["perfil"].as_str().unwrap_or("recomendado");
    if !["recomendado", "essencial", "estruturado", "completo"].contains(&perfil) {
        return Err("perfil desconhecido".into());
    }
    if p["sim"] != true {
        let mut r = retomar::disponiveis(amb);
        r["pasta"] = json!(pasta);
        r["prompt"] = json!(prompt(perfil));
        return Ok(r);
    }
    retomar::abrir(amb, &pasta, p)
}
