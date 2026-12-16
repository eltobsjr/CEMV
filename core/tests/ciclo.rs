use cemv_core::{indice::Ambiente, specs};
use serde_json::Value;
use std::{fs, process::Command};

#[test]
fn ciclo() {
    let home = std::env::temp_dir().join(format!("cemv-ciclo-{}", std::process::id()));
    let projeto = home.join("dev/loja");
    let v = projeto.join("lojaSecondBrain");
    let p = v.join("features/001 - Soma.md");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(
        v.join("_secondbrain.md"),
        "---\nschema: 2\ncrossmem: completo\npapeis:\n  features: features/\n---\n",
    )
    .unwrap();
    fs::write(&p,"# Soma\n\n| CA | Critério | Verificação | Status |\n|--|--|--|--|\n| CA01 | soma correta | `sh teste.sh` | 🔲 |\n\n## Arquivos por critério\n- CA01: soma.txt, teste.sh\n").unwrap();
    fs::write(
        projeto.join("teste.sh"),
        "echo 'secret=marcadorficticio'\ngrep -q 4 soma.txt",
    )
    .unwrap();
    fs::write(projeto.join("soma.txt"), "3").unwrap();
    let a = Ambiente {
        home: home.clone(),
        banco: home.join("db"),
    };
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_cemv"))
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&projeto)
            .args(args)
            .output()
            .unwrap()
    };
    let run = |args: &[&str]| {
        let o = cli(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice::<Value>(&o.stdout).unwrap()
    };
    let git = |args: &[&str]| {
        assert!(Command::new("git")
            .env_clear()
            .env("HOME", &home)
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&projeto)
            .args(args)
            .output()
            .unwrap()
            .status
            .success())
    };
    git(&["init", "-q"]);
    git(&[
        "-c",
        "user.name=Teste",
        "-c",
        "user.email=teste.invalid",
        "commit",
        "--allow-empty",
        "-qm",
        "Base",
    ]);
    let coluna = || {
        let (db, _) = cemv_core::indice::indexar(&a, false).unwrap();
        let q =
            cemv_core::quadro_ui::dados(&a, &db, Some("loja"), chrono::Local::now().date_naive())
                .unwrap();
        q["cartoes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["tipo"] == "criterio-spec")
            .unwrap()["status"]
            .clone()
    };
    assert_eq!(
        run(&["prevenir", "soma", "--tarefa", "ajuste"])["tamanho"],
        "mini"
    );
    assert_eq!(run(&["prevenir", "soma"])["tamanho"], "padrao");
    let plan = run(&["prevenir", "soma", "--risco", "alto", "--json"]);
    assert_eq!(plan["tamanho"], "grande");
    assert!(specs::aprovar(&a, &v, "echo feito > resultado.txt").is_err());
    fs::write(
        v.join("_secondbrain.md"),
        "---\nschema: 2\nversionado: true\n---\n",
    )
    .unwrap();
    assert!(specs::aprovar(&a, &v, "true").is_err());
    assert!(!specs::precisa_aprovacao(&a, &v, "true").is_empty());
    fs::write(
        v.join("_secondbrain.md"),
        "---\nschema: 2\ncrossmem: completo\npapeis:\n  features: features/\n---\n",
    )
    .unwrap();
    let teste = || specs::verificar(&a, &v, &p, None, true, true, 5, &mut |_, _| {}).unwrap();
    assert_eq!(
        specs::verificar(&a, &v, &p, None, false, true, 5, &mut |_, _| {}).unwrap()[0]["resultado"],
        "aguarda-aprovacao"
    );
    let pendente = fs::read_to_string(&p).unwrap();
    fs::write(&p, pendente.replace("🔲", "✅")).unwrap();
    assert_eq!(coluna(), "revisao");
    fs::write(&p, pendente).unwrap();
    let falha = teste();
    assert!(!fs::read_to_string(falha[0]["log"].as_str().unwrap())
        .unwrap()
        .contains("marcadorficticio"));
    assert_eq!(falha[0]["resultado"], "falhou");
    assert!(!falha[0].to_string().contains("marcadorficticio"));
    fs::write(projeto.join("soma.txt"), "4").unwrap();
    assert_eq!(teste()[0]["resultado"], "passou");
    let status = || specs::situacao(&a, &v, Some(&p))[0]["criterios"][0].clone();
    assert_eq!(status()["tdd"], true);
    let linha = run(&["assistente", "codex", "linha", "001 - Soma"]);
    assert_eq!(linha["eventos"][0]["resultado"], "falhou");
    assert_eq!(linha["eventos"][1]["resultado"], "passou");
    assert_eq!(linha["eventos"][1]["ca"], "CA01");
    assert!(!linha.to_string().contains("teste.sh"));
    assert!(!status()["prova"]["commit"].as_str().unwrap().is_empty());
    assert_eq!(coluna(), "feito");
    let original = fs::read_to_string(&p).unwrap();
    fs::write(&p, original.replace("soma.txt, ", "")).unwrap();
    assert_eq!(status()["situacao"], "reconferir");
    fs::write(&p, &original).unwrap();
    fs::write(projeto.join("soma.txt"), "5").unwrap();
    assert_eq!(coluna(), "revisao");
    fs::write(projeto.join("soma.txt"), "4").unwrap();
    let args = [
        "aprendizado",
        "001",
        "CA01",
        "validar soma",
        "--json",
        "--sim",
    ];
    assert_eq!(run(&args)["gravado"], true);
    fs::write(
        &p,
        fs::read_to_string(&p)
            .unwrap()
            .replace("soma correta", "nova regra"),
    )
    .unwrap();
    assert_eq!(status()["situacao"], "reconferir");
    assert_eq!(coluna(), "revisao");
    assert!(!cli(&args).status.success());
    assert_eq!(
        run(&["prevenir", "soma"])["historico_local"][0]["texto"],
        "validar soma"
    );
}
