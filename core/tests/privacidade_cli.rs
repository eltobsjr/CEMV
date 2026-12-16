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
