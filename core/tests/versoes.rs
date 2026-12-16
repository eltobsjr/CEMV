//! Vault sintético em HOME temporário.
use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

struct Mundo(PathBuf);
impl Mundo {
    fn novo(n: &str) -> Self {
        let m = Self(std::env::temp_dir().join(format!("cemv-ver-{n}-{}", std::process::id())));
        fs::create_dir_all(m.v().join("decisions")).unwrap();
        fs::write(m.v().join("_secondbrain.md"), "---\nschema: 2\n---\n").unwrap();
        m.nota("001 - Base", "---\nstatus: aceita\ndata: 2026-01-01\n---\n# Base\n\n## Contexto\n\nTexto comum.\n");
        m.nota("002 - Extra", "---\nstatus: aceita\ndata: 2026-02-01\n---\n# Extra\n\n## Contexto\n\nTexto comum.\n\n## Detalhe\n\nSomente na segunda.\n");
        m
    }
    fn v(&self) -> PathBuf {
        self.0.join("dev/app-loja/app-lojaSecondBrain")
    }
    fn nota(&self, n: &str, t: &str) {
        fs::write(self.v().join(format!("decisions/{n}.md")), t).unwrap();
    }
    fn ler(&self, n: &str) -> String {
        fs::read_to_string(self.v().join(format!("decisions/{n}.md"))).unwrap()
    }
    fn cli(&self, args: &[&str]) -> Result<Value, String> {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).arg("--json").current_dir(self.v().parent().unwrap())
            .env_clear().env("HOME", &self.0).env("CEMV_XMEM_DB", self.0.join("x.db")).output().unwrap();
        if o.status.success() {
            Ok(serde_json::from_slice(&o.stdout).unwrap())
        } else {
            Err(String::from_utf8_lossy(&o.stderr).into_owned())
        }
    }
}
impl Drop for Mundo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn rejeitar_a_previa_mantem_tudo_e_aprovar_preserva_o_original() {
    let m = Mundo::novo("consolida");
    let (a, b) = (m.ler("001 - Base"), m.ler("002 - Extra"));
    let p = m.cli(&["consolidar", "001 - Base", "002 - Extra"]).unwrap();
    assert_eq!(p["acrescentado"].to_string(), r####"["### Detalhe","Somente na segunda."]"####);
    assert_eq!((m.ler("001 - Base"), m.ler("002 - Extra")), (a.clone(), b.clone()));
    assert!(!m.v().join(".cemv").exists());
    assert!(m.cli(&["consolidar", "001 - Base", "002 - Extra", "--sim", "--motivo", "mesmo assunto"]).is_err(), "sem a revisão aprovada");
    let rev = p["revisao"].as_str().unwrap();
    let feito = m.cli(&["consolidar", "001 - Base", "002 - Extra", "--sim", "--revisao", rev, "--motivo", "mesmo assunto"]).unwrap();
    assert!(m.ler("001 - Base").contains("## Consolidado de [[002 - Extra]]"));
    let extra = m.ler("002 - Extra");
    assert!(extra.contains("status: substituida") && extra.ends_with("Somente na segunda.\n"), "{extra}");
    let h = m.cli(&["versao", "historico", "001 - Base"]).unwrap();
    assert_eq!(h["cadeia"][0]["nota"], "decisions/002 - Extra.md");
    assert_eq!(h["cadeia"][1]["vigente"], true);
    assert_eq!(h["eventos"][0]["motivo"], "mesmo assunto");
    let id = feito["id"].as_str().unwrap();
    m.cli(&["consolidar", "desfazer", id, "--sim"]).unwrap();
    assert_eq!((m.ler("001 - Base"), m.ler("002 - Extra")), (a, b));
}

#[test]
fn substituir_desfazer_e_esquecer() {
    let m = Mundo::novo("troca");
    let r = m.cli(&["versao", "substituir", "001 - Base", "002 - Extra", "--motivo", "revisão", "--sim"]).unwrap();
    assert!(m.ler("001 - Base").contains("substituida-por: \"[[002 - Extra]]\""));
    assert!(m.cli(&["versao", "substituir", "001 - Base", "002 - Extra", "--motivo", "de novo"]).is_err());
    let editada = m.ler("001 - Base") + "\nEdição manual.\n";
    m.nota("001 - Base", &editada);
    let id = r["id"].as_str().unwrap();
    assert!(m.cli(&["versao", "desfazer", id, "--sim"]).unwrap_err().contains("mudou depois"));
    assert_eq!(m.ler("001 - Base"), editada);
    let copias = || fs::read_dir(m.v().join(".cemv/revisoes")).unwrap().count();
    assert_eq!(copias(), 4);
    assert!(m.cli(&["versao", "esquecer", "001 - Base", "--sim"]).is_err(), "exige --confirmo");
    fs::remove_file(m.v().join("decisions/001 - Base.md")).unwrap();
    let e = m.cli(&["versao", "esquecer", "decisions/001 - Base.md", "--sim", "--confirmo"]).unwrap();
    assert_eq!((e["copias"].as_u64().unwrap(), copias()), (2, 2));
}

#[test]
fn falha_na_segunda_gravacao_restaura_a_primeira() {
    use std::os::unix::fs::PermissionsExt;
    let m = Mundo::novo("falha");
    fs::create_dir(m.v().join("travada")).unwrap();
    fs::write(m.v().join("travada/003.md"), "# Outra\n\nMais.\n").unwrap();
    fs::set_permissions(m.v().join("travada"), fs::Permissions::from_mode(0o500)).unwrap();
    let antes = m.ler("001 - Base");
    let r = m.cli(&["versao", "substituir", "001 - Base", "travada/003.md", "--motivo", "x", "--sim"]);
    fs::set_permissions(m.v().join("travada"), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(r.is_err());
    assert_eq!(m.ler("001 - Base"), antes);
}

#[test]
fn nota_fora_do_vault_e_recusada() {
    let m = Mundo::novo("fora");
    fs::write(m.0.join("fora.md"), "# Fora\n").unwrap();
    assert!(m.cli(&["versao", "registrar", "../../../fora.md", "--motivo", "x", "--sim"]).is_err());
}

#[test]
fn recusa_restaurar_copia_adulterada() {
    let m = Mundo::novo("integridade");
    let p = m.cli(&["consolidar","001 - Base","002 - Extra"]).unwrap();
    let feito=m.cli(&["consolidar","001 - Base","002 - Extra","--sim","--revisao",p["revisao"].as_str().unwrap(),"--motivo","unificar"]).unwrap();
    for f in fs::read_dir(m.v().join(".cemv/revisoes")).unwrap(){
        fs::write(f.unwrap().path(),"adulterado").unwrap();
    }
    assert!(m.cli(&["consolidar","desfazer",feito["id"].as_str().unwrap(),"--sim"]).is_err());
}

#[test]
fn linha_distingue_substituicao_e_data_sem_inventar_prova() {
    let m=Mundo::novo("linha");
    m.cli(&["versao","registrar","001 - Base","--motivo","primeira","--evidencia","prova inicial","--sim"]).unwrap();
    m.cli(&["versao","substituir","001 - Base","002 - Extra","--motivo","atualização","--sim"]).unwrap();
    let diario=m.v().join(".cemv/historico.jsonl");
    let mut linhas=vec![];
    for (i,l) in fs::read_to_string(&diario).unwrap().lines().enumerate(){
        let mut ev:Value=serde_json::from_str(l).unwrap();
        ev["data"]=Value::String(format!("2026-0{}-01T12:00:00Z",i+1));
        linhas.push(ev.to_string());
    }
    fs::write(&diario,linhas.join("\n")+"\n").unwrap();
    let antes=m.cli(&["assistente","codex","linha","001 - Base","--em","2026-01-20"]).unwrap();
    assert_eq!(antes["vigentes"][0],"decisions/001 - Base.md");
    assert_eq!(antes["eventos"][0]["evidencia"],"prova inicial");
    assert!(!antes.to_string().contains("Extra"));
    let atual=m.cli(&["assistente","claude","linha","001 - Base"]).unwrap();
    assert_eq!(atual["vigentes"][0],"decisions/002 - Extra.md");
    let vazio=m.cli(&["assistente","claude","linha","001 - Base","--em","2025-01-01"]).unwrap();
    assert_eq!(vazio["evidencia"],"insuficiente");
    let h=antes["eventos"][0]["revisao"].as_str().unwrap();
    fs::rename(m.v().join(format!(".cemv/revisoes/{h}.md")),m.v().join("copia.bak")).unwrap();
    let sem=m.cli(&["assistente","neutro","linha","001 - Base","--em","2026-01-20"]).unwrap();
    assert_eq!(sem["evidencia"],"insuficiente");
    assert_eq!(sem["incompleto"],true);
    assert!(m.cli(&["assistente","claude","linha","001 - Base","--em","2026-02-31"]).is_err());
}
