//! Dois projetos reais da CLI em HOME temporário. Nenhum vault do usuário é lido.
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Mundo(PathBuf);
const AMB: &[&str] = &[
    "--stack",
    "sqlite",
    "--versao",
    "3.45",
    "--condicao",
    "id-estavel",
];
const CAD: &[&str] = &[
    "registrar",
    "--titulo",
    "Duplicar pedidos",
    "--sintoma",
    "sintomaexclusivo",
    "--causa",
    "causaexclusiva",
    "--correcao",
    "codigoexclusivo",
    "--restricoes",
    "limitelocal",
    "--descartada",
    "usar timestamp",
    "--motivo",
    "colisaolocal",
];
impl Mundo {
    fn novo(n: &str) -> Self {
        let m = Self(std::env::temp_dir().join(format!("cemv-sol-{n}-{}", std::process::id())));
        fs::create_dir(&m.0).unwrap();
        for p in ["a", "b", "c"] {
            fs::create_dir_all(m.v(p)).unwrap();
            m.politica(p, "completo");
        }
        m
    }
    fn v(&self, p: &str) -> PathBuf {
        self.0.join("dev").join(p).join(format!("{p}SecondBrain"))
    }
    fn politica(&self, p: &str, n: &str) {
        fs::write(
            self.v(p).join("_secondbrain.md"),
            format!("---\nschema: 2\ncrossmem: {n}\n---\n"),
        )
        .unwrap();
    }
    fn cli(&self, p: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_cemv"))
            .env_clear()
            .env("HOME", &self.0)
            .env("PATH", std::env::var("PATH").unwrap())
            .current_dir(self.v(p).parent().unwrap())
            .args(args)
            .output()
            .unwrap()
    }
    fn sol(&self, p: &str, args: &[&str]) -> Value {
        let o = self.cli(p, &[&["solucao", "--json"][..], args].concat());
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn recusa(&self, p: &str, args: &[&str]) {
        assert!(!self
            .cli(p, &[&["solucao"][..], args].concat())
            .status
            .success())
    }
    fn cadastrar(&self) -> String {
        let r = self.sol("a", &[CAD, AMB, &["--sim"]].concat());
        assert_eq!(r["estado"], "registrada");
        let id = r["id"].as_str().unwrap();
        self.sol("a", &["validar", id, "--evidencia", "provalocal", "--sim"]);
        self.sol(
            "a",
            &[
                "compartilhar",
                id,
                "--escopo",
                "resumo",
                "--resumo",
                "Reprocessamento idempotente por cliente",
                "--confirmo",
                "--sim",
            ],
        );
        id.into()
    }
}
impl Drop for Mundo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn escopo_antes_da_busca_e_revogacao() {
    let m = Mundo::novo("escopo");
    let id = m.cadastrar();
    let r = m.sol("b", &["buscar", "idempotente"]);
    assert_eq!(r[0]["id"], id);
    for t in [
        "sintomaexclusivo",
        "causaexclusiva",
        "codigoexclusivo",
        "limitelocal",
        "colisaolocal",
        "provalocal",
    ] {
        assert!(!r.to_string().contains(t));
        assert_eq!(m.sol("b", &["buscar", t]), serde_json::json!([]));
        let o = m.cli("b", &["search", t, "--json"]);
        assert!(o.status.success());
        assert!(serde_json::from_slice::<Vec<Value>>(&o.stdout)
            .unwrap()
            .is_empty());
    }
    let o = m.cli("b", &["recall", "idempotente"]);
    assert!(String::from_utf8_lossy(&o.stdout).contains(&id));
    m.politica("a", "titulos");
    assert_eq!(
        m.sol("b", &["buscar", "idempotente"]),
        serde_json::json!([])
    );
    let t = m.sol("b", &["ver", &id]);
    assert_eq!(t["titulo"], "Duplicar pedidos");
    assert!(t.get("resumo").is_none());
    m.politica("a", "nenhum");
    m.recusa("b", &["ver", &id]);
    assert_eq!(m.sol("b", &["buscar", "pedidos"]), serde_json::json!([]));
    assert!(m
        .sol("a", &["ver", &id])
        .to_string()
        .contains("colisaolocal"));
}
#[test]
fn compatibilidade_e_aprovacao() {
    let m = Mundo::novo("prova");
    let id = m.cadastrar();
    let tentativa = &[
        "aplicar",
        &id,
        "--resultado",
        "sucesso",
        "--evidencia",
        "testeprivado",
        "--confirmo",
        "--sim",
    ][..];
    for i in [1, 3, 5] {
        let mut outro = AMB.to_vec();
        outro[i] = "diferente";
        m.recusa("b", &[tentativa, &outro].concat());
    }
    m.recusa("b", tentativa);
    m.recusa("a", &[tentativa, AMB].concat());
    let promover = &[
        "padronizar",
        &id,
        "--revisao",
        "Revisado pelo responsavel",
        "--sim",
    ][..];
    m.recusa("a", &[promover, &["--confirmo"]].concat());
    m.sol("b", &[tentativa, AMB].concat());
    let r = m.sol("a", &["ver", &id]);
    assert_eq!(r["estado"], "reutilizada");
    assert!(!r.to_string().contains("testeprivado"));
    m.recusa("a", promover);
    m.sol("a", &[promover, &["--confirmo"]].concat());
    assert_eq!(m.sol("c", &["ver", &id])["estado"], "padronizada");
    let plano = [
        "prevenir",
        "idempotente",
        "--padrao",
        &id,
        "--excecao",
        "contrato legado",
        "--json",
    ];
    for sim in [false, true] {
        let opcoes: &[&str] = if sim { &["--sim"] } else { &[] };
        let out = m.cli("c", &[&plano[..], AMB, opcoes].concat());
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let r: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(r["gravado"], sim);
        assert_eq!(r["padroes"][0]["compatibilidade"], "compativel");
        assert!(!r.to_string().contains("testeprivado"));
    }
    let out = m.cli("c", &["prevenir", "idempotente", "--versao", "outra"]);
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r["alertas"][0]["compatibilidade"], "incompativel");
    assert_eq!(r["historico_local"][0]["motivo"], "contrato legado");
    m.sol(
        "b",
        &[
            &[
                "aplicar",
                &id,
                "--resultado",
                "falha",
                "--evidencia",
                "loglocal",
                "--motivo",
                "colisaodechave",
                "--confirmo",
                "--sim",
            ][..],
            AMB,
        ]
        .concat(),
    );
    let r = m.sol("c", &[&["buscar", "idempotente"][..], AMB].concat());
    assert_ne!(r[0]["estado"], "padronizada");
    assert!(r[0]["alerta"].is_string());
    assert!(!r.to_string().contains("colisaodechave"));
    assert!(m
        .sol("b", &["ver", &id])
        .to_string()
        .contains("colisaodechave"));
}
#[test]
fn privado_por_padrao_e_sem_gravacao_implicita() {
    let m = Mundo::novo("privado");
    m.sol("a", &[CAD, AMB].concat());
    assert_eq!(fs::read_dir(m.v("a")).unwrap().count(), 1);
    let r = m.sol("a", &[CAD, AMB, &["--sim"]].concat());
    let id = r["id"].as_str().unwrap();
    m.recusa("b", &["ver", id]);
    m.recusa("a", &["compartilhar", id, "--escopo", "titulo", "--sim"]);
    m.sol(
        "a",
        &[
            "compartilhar",
            id,
            "--escopo",
            "titulo",
            "--confirmo",
            "--sim",
        ],
    );
    assert_eq!(m.sol("b", &["ver", id])["titulo"], "Duplicar pedidos");
    m.sol("a", &["compartilhar", id, "--escopo", "privado", "--sim"]);
    m.recusa("b", &["ver", id]);
    m.recusa("b", &["validar", id, "--evidencia", "outra", "--sim"]);
}

#[test]
fn falha_privada_e_historico_apos_revogacao() {
    let m = Mundo::novo("historico");
    let id = m.cadastrar();
    m.sol(
        "b",
        &[
            &[
                "aplicar",
                &id,
                "--resultado",
                "falha",
                "--motivo",
                "chave mal formada",
                "--evidencia",
                "ensaio",
                "--sim",
            ][..],
            AMB,
        ]
        .concat(),
    );
    assert!(m.sol("b", &["ver", &id])["alerta"].is_string());
    assert!(m.sol("a", &["ver", &id]).get("alerta").is_none());
    assert!(m.sol("c", &["ver", &id]).get("alerta").is_none());
    m.politica("a", "nenhum");
    m.recusa("b", &["ver", &id]);
    assert_eq!(
        m.sol("b", &["historico", &id])[0]["motivo"],
        "chave mal formada"
    );
    assert_eq!(m.sol("c", &["historico", &id]), serde_json::json!([]));
}

#[test]
fn revisao_obsoleta_e_mudanca_de_politica() {
    let m = Mundo::novo("revisao");
    let id = m.cadastrar();
    let anterior = m.sol("b", &["ver", &id]);
    m.sol(
        "a",
        &[
            "compartilhar",
            &id,
            "--escopo",
            "resumo",
            "--resumo",
            "Nova regra",
            "--confirmo",
            "--sim",
        ],
    );
    m.recusa(
        "b",
        &[
            &[
                "aplicar",
                &id,
                "--resultado",
                "sucesso",
                "--evidencia",
                "teste",
                "--revisao-id",
                anterior["revisao_id"].as_str().unwrap(),
                "--sim",
            ][..],
            AMB,
        ]
        .concat(),
    );
    for x in ["invalido", "nenhum", "completo\ncrossmem: nenhum"] {
        m.politica("a", x);
        m.recusa("b", &["ver", &id]);
    }
}

#[test]
fn arquivo_invalido_e_link_nao_sao_sobrescritos() {
    let m = Mundo::novo("arquivo");
    let _ = m.cadastrar();
    let arq = m.v("a").join(".cemv/solucoes.md");
    fs::write(&arq, "arquivo danificado").unwrap();
    m.recusa("a", &[CAD, AMB, &["--sim"]].concat());
    assert_eq!(fs::read_to_string(&arq).unwrap(), "arquivo danificado");
    std::os::unix::fs::symlink(m.v("a").join(".cemv"), m.v("b").join(".cemv")).unwrap();
    m.recusa("b", &[CAD, AMB, &["--sim"]].concat());
}

#[test]
fn recall_json_e_titulo_sem_pista_do_corpo() {
    let m = Mundo::novo("json");
    let id = m.cadastrar();
    let o = m.cli("b", &["recall", "idempotente", "--json"]);
    let r: Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(r[0]["id"], id);
    assert_eq!(r[0]["tipo"], "solucao");
    m.politica("a", "titulos");
    let o = m.cli("b", &["recall", "idempotente", "--sem-politica", "--json"]);
    assert_eq!(
        serde_json::from_slice::<Value>(&o.stdout).unwrap(),
        serde_json::json!([])
    );
}

#[test]
fn falha_reabre_revisao_e_nova_prova_nao_reaprova() {
    let m = Mundo::novo("falha");
    let id = m.cadastrar();
    let aprovar = [
        "padronizar",
        &id,
        "--revisao",
        "contrato conferido",
        "--confirmo",
        "--sim",
    ];
    let sucesso = [
        &[
            "aplicar",
            &id,
            "--resultado",
            "sucesso",
            "--evidencia",
            "passou",
            "--confirmo",
            "--sim",
        ][..],
        AMB,
    ]
    .concat();
    m.sol("b", &sucesso);
    m.sol("a", &aprovar);
    m.sol(
        "b",
        &[
            &[
                "aplicar",
                &id,
                "--resultado",
                "falha",
                "--motivo",
                "lote repetido",
                "--evidencia",
                "falhou",
                "--confirmo",
                "--sim",
            ][..],
            AMB,
        ]
        .concat(),
    );
    m.recusa("a", &aprovar);
    m.sol("b", &sucesso);
    assert_eq!(m.sol("a", &["ver", &id])["estado"], "reutilizada");
    assert_eq!(m.sol("b", &["historico", &id]).as_array().unwrap().len(), 3);
    m.sol("a", &aprovar);
    m.politica("b", "titulos");
    assert_eq!(m.sol("a", &["ver", &id])["estado"], "validada");
}

#[test]
fn indice_privado_reconstruivel_e_arquivo_fora_do_git() {
    use std::os::unix::fs::PermissionsExt;
    let m = Mundo::novo("indice");
    let o = Command::new("git")
        .args(["init", "-q"])
        .current_dir(m.v("a"))
        .output()
        .unwrap();
    assert!(o.status.success());
    let id = m.cadastrar();
    let arq = m.v("a").join(".cemv/solucoes.md");
    assert_eq!(
        fs::metadata(&arq).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert!(Command::new("git")
        .args(["check-ignore", "-q", ".cemv/solucoes.md"])
        .current_dir(m.v("a"))
        .status()
        .unwrap()
        .success());
    assert!(m.cli("b", &["index", "--full"]).status.success());
    let banco = rusqlite::Connection::open(m.0.join(".local/share/cemv/xmem.db")).unwrap();
    let n: i64 = banco
        .query_row(
            "select count(*) from chunks where text like '%causaexclusiva%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0);
    assert_eq!(m.sol("b", &["buscar", "pedidos"])[0]["id"], id);
}

#[test]
fn editar_resumo_fora_da_cli_nao_publica_a_edicao() {
    let m = Mundo::novo("editar");
    let id = m.cadastrar();
    let arq = m.v("a").join(".cemv/solucoes.md");
    let texto = fs::read_to_string(&arq).unwrap();
    fs::write(
        arq,
        texto.replace("Reprocessamento idempotente por cliente", "mudancaprivada"),
    )
    .unwrap();
    m.recusa("b", &["ver", &id]);
    assert_eq!(
        m.sol("b", &["buscar", "mudancaprivada"]),
        serde_json::json!([])
    );
    assert_eq!(m.sol("a", &["ver", &id])["acesso_externo"], "privado");
}

#[test]
fn duplicatas_locais_sem_consolidar() {
    let m = Mundo::novo("duplicatas");
    let args = [CAD, AMB, &["--sim"]].concat();
    let id = m.sol("a", &args)["id"].as_str().unwrap().to_owned();
    m.recusa("a", &args);
    let mut outra = args.clone();
    outra[2] = "Duplicar pedidos novamente";
    m.sol("a", &outra);
    let texto = "# Duplicar pedidos\nsintomaexclusivo causaexclusiva codigoexclusivo limitelocal";
    for nome in ["um.md", "dois.md"] {
        fs::write(m.v("a").join(nome), texto).unwrap();
    }
    fs::write(m.v("b").join("externa.md"), texto).unwrap();
    fs::write(m.v("a").join("outra.md"), "Arquivar relatórios contábeis").unwrap();
    let arq = m.v("a").join(".cemv/solucoes.md");
    let antes = fs::read(&arq).unwrap();
    let out = m.cli("a", &["duplicatas", "--json"]);
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(r.as_array().unwrap().len(), 6);
    assert!(r.to_string().contains(&id));
    assert!(!r.to_string().contains("externa.md"));
    assert_eq!(fs::read(arq).unwrap(), antes);
    assert_eq!(fs::read_to_string(m.v("a").join("um.md")).unwrap(), texto);
    assert!(!m.cli("a", &["duplicatas", "--min", "2"]).status.success());
}
