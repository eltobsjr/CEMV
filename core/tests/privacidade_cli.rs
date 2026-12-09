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
