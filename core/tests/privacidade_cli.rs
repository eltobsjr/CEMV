use std::process::Command;
use std::{fs, path::Path};

#[test]
fn projeto_restrito_so_pela_propria_pasta() {
    let home = std::env::temp_dir().join(format!("cemv-priv-{}", std::process::id()));
    for (p, extra) in [("aberto", ""), ("reservado", "sensibilidade: alta\n")] {
        let v = home.join(format!("dev/{p}/{p}SecondBrain"));
        fs::create_dir_all(v.join("devtrack")).unwrap();
        fs::write(v.join("_secondbrain.md"), format!("---\n{extra}papeis:\n  devtrack: devtrack/\n---\n")).unwrap();
        fs::write(v.join("devtrack/2026-01-01 - A.md"), "# A\n\n- [ ] Tarefa sigilosa do cofre\n").unwrap();
    }
    let rodar = |pasta: &Path, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).current_dir(pasta).env_clear()
            .env("PATH", std::env::var("PATH").unwrap()).env("HOME", &home).env("CEMV_XMEM_DB", home.join("x.db")).env("CEMV_SEM_USO", "1")
            .output().unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let fora = home.join("dev/aberto");
    assert!(rodar(&fora, &["index"]).0);
    for args in [&["painel", "reservado"][..], &["reconcile", "reservado"], &["board", "propose", "reservado"]] {
        let (ok, out) = rodar(&fora, args);
        assert!(!ok && !out.contains("sigilosa"), "{args:?}");
    }
    assert!(rodar(&home.join("dev/reservado"), &["painel", "reservado"]).0);
    assert!(rodar(&fora, &["painel", "reservado", "--sem-politica"]).0);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn corpo_restrito_nao_seleciona_resultado_em_outro_projeto() {
    let home = std::env::temp_dir().join(format!("cemv-priv-corpo-{}", std::process::id()));
    for (p, extra) in [("aberto", ""), ("reservado", "crossmem: titulos\n")] {
        let v = home.join(format!("dev/{p}/{p}SecondBrain"));
        fs::create_dir_all(&v).unwrap();
        fs::write(v.join("_secondbrain.md"), format!("---\n{extra}---\n")).unwrap();
    }
    fs::write(home.join("dev/reservado/reservadoSecondBrain/nota.md"), "# Planejamento anual\n\n## Detalhe\n\ngirassol confidencial reservado aqui no corpo").unwrap();
    fs::write(home.join("dev/aberto/abertoSecondBrain/publica.md"), "# Calendario\nreuniao anual do time").unwrap();
    let rodar = |pasta: &Path, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).current_dir(pasta).env_clear()
            .env("PATH", std::env::var("PATH").unwrap()).env("HOME", &home).env("CEMV_XMEM_DB", home.join("x.db")).env("CEMV_SEM_USO", "1")
            .output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let (fora, dentro) = (home.join("dev/aberto"), home.join("dev/reservado"));
    for cmd in ["search", "recall", "precedentes", "digest"] {
        let out = rodar(&fora, &[cmd, "girassol", "--json"]);
        assert!(!out.contains("Planejamento") && !out.contains("reservado:nota"), "{cmd}: {out}");
    }
    let absorvido = rodar(&fora, &["absorb-check", "girassol confidencial reservado aqui no corpo"]);
    assert!(!absorvido.contains("Planejamento"), "{absorvido}");
    // o título continua localizável, sem o corpo
    for cmd in ["search", "recall", "precedentes"] {
        let out = rodar(&fora, &[cmd, "planejamento", "--json"]);
        assert!(out.contains("Planejamento") && !out.contains("girassol"), "{cmd}: {out}");
    }
    // termo exclusivo do corpo restrito não muda o que se vê dos resultados abertos
    let nota = |q: &str| rodar(&fora, &["search", q, "--json", "--project", "aberto"]).replace(q, "");
    assert_eq!(nota("calendario girassol"), nota("calendario inexistente"));
    assert!(rodar(&dentro, &["search", "girassol"]).contains("girassol"), "o dono busca no próprio corpo");
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn nenhuma_superficie_cruza_para_o_vault_restrito_e_revogar_vale_na_hora() {
    let home = std::env::temp_dir().join(format!("cemv-priv-tudo-{}", std::process::id()));
    let vault = |p: &str| home.join(format!("dev/{p}/{p}SecondBrain"));
    let politica = |p: &str, n: &str| fs::write(vault(p).join("_secondbrain.md"), format!("---\ncrossmem: {n}\npapeis:\n  decisoes: decisions/\n---\n")).unwrap();
    for p in ["aberto", "reservado", "terceiro"] {
        fs::create_dir_all(vault(p).join("decisions")).unwrap();
        politica(p, if p == "reservado" { "titulos" } else { "completo" });
    }
    let comum = "idempotencia reenvio pedidos duplicados reconexao fila pagamento girassol orquidea";
    let nota = |p: &str, n: &str, fm: &str| fs::write(vault(p).join(format!("decisions/{n}.md")), format!("---\ntipo: decisao\n{fm}---\n# {n}\n\n{comum}\n")).unwrap();
    nota("aberto", "001 - Publica", "");
    nota("terceiro", "001 - Vizinha", "contradiz: \"reservado:decisions/001 - Zebra\"\n");
    nota("reservado", "001 - Zebra", "");
    nota("reservado", "002 - Girafa", "contradiz: \"[[001 - Zebra]]\"\n");
    let rodar = |p: &str, args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_cemv")).args(args).current_dir(home.join("dev").join(p)).env_clear()
            .env("PATH", std::env::var("PATH").unwrap()).env("HOME", &home).env("CEMV_XMEM_DB", home.join("x.db")).env("CEMV_SEM_USO", "1")
            .output().unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    rodar("aberto", &["index"]);
    let restritas = ["Zebra", "Girafa"];
    let limpo = |out: &str| !restritas.iter().any(|x| out.contains(x));
    for args in [&["related", "terceiro:decisions/001 - Vizinha"][..], &["patterns"], &["dups", "--min", "0.1"], &["digest", "idempotencia"],
        &["insights", "--period", "3650d", "--json"], &["search", "girassol"], &["recall", "girassol"], &["precedentes", "girassol"]] {
        let out = rodar("aberto", args);
        assert!(limpo(&out), "{args:?}: {out}");
    }
    let grafo: serde_json::Value = serde_json::from_str(&rodar("aberto", &["graph"])).unwrap();
    let projeto = |id: &serde_json::Value| grafo["nodes"].as_array().unwrap().iter().find(|n| n["id"] == *id).unwrap()["project"].as_str().unwrap().to_string();
    for a in grafo["edges"].as_array().unwrap() {
        assert!(projeto(&a["src"]) != "reservado" && projeto(&a["dst"]) != "reservado", "{a}");
    }
    assert!(rodar("reservado", &["related", "reservado:decisions/001 - Zebra"]).contains("Girafa"), "o dono vê as próprias ligações");
    assert!(rodar("reservado", &["search", "girassol"]).contains("Zebra"));

    // revogar vale sem indexar de novo, inclusive no hook que só lê o banco
    assert!(rodar("aberto", &["precedentes", "idempotencia"]).contains("Vizinha"));
    politica("terceiro", "nenhum");
    assert!(!rodar("aberto", &["hook-context"]).contains("Vizinha"));
    assert!(!rodar("aberto", &["precedentes", "idempotencia"]).contains("Vizinha"));

    // apagar o arquivo tira do índice mesmo em comando que não reindexa
    fs::remove_file(vault("reservado").join("decisions/002 - Girafa.md")).unwrap();
    rodar("aberto", &["mapa", home.join("mapa").to_str().unwrap()]);
    let bytes = |p: &Path| fs::read(p).unwrap_or_default();
    let banco = bytes(&home.join("x.db"));
    assert!(!banco.windows(6).any(|w| w == b"Girafa"), "nem nas páginas liberadas");
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn titulo_externo_nao_entrega_caminho_e_instrucao_externa_nao_entra_no_indice() {
    let h = std::env::temp_dir().join(format!("cemv-contratos-{}",std::process::id()));
    let a=h.join("dev/a/aSecondBrain");
    let b=h.join("dev/b/bSecondBrain");
    for (v,pol) in [(&a,"titulos"),(&b,"completo")] {
        fs::create_dir_all(v).unwrap();
        fs::write(v.join("_secondbrain.md"),format!("---\nschema: 2\ncrossmem: {pol}\n---\n")).unwrap();
    }
    let n=a.join("caminhoprivado.md");
    fs::write(&n,"# Calendario\nconteudoprivado").unwrap();
    std::os::unix::fs::symlink(&n,b.parent().unwrap().join("CLAUDE.md")).unwrap();
    let ler=|cmd:&[&str]|{
        let o=Command::new(env!("CARGO_BIN_EXE_cemv")).env_clear().env("HOME",&h).env("CEMV_XMEM_DB",h.join("db"))
            .current_dir(b.parent().unwrap()).args(cmd).arg("--json").output().unwrap();
        assert!(o.status.success());
        String::from_utf8(o.stdout).unwrap()
    };
    let r=ler(&["search","conteudoprivado"]);
    assert!(!r.contains("Calendario"),"{r}");
    for cmd in [&["recall","calendario"][..],&["assistente","codex","contexto","calendario"]] {
        let r=ler(cmd);
        assert!(r.contains("Calendario") && !r.contains("caminhoprivado") && !r.contains("conteudoprivado"),"{r}");
    }
}
