use cemv_core::{indice::*, mapa};
use std::fs;
use std::path::Path;

fn escrever(p: &Path, t: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, t).unwrap();
}

fn tudo(p: &Path) -> String {
    let mut out = String::new();
    for e in fs::read_dir(p).unwrap().flatten() {
        if e.path().is_dir() {
            out += &tudo(&e.path());
        } else {
            out += &format!("{}\n{}", e.path().display(), fs::read_to_string(e.path()).unwrap());
        }
    }
    out
}

#[test]
fn so_titulos_e_ligacoes_e_nao_apaga_o_que_e_alheio() {
    let base = std::env::temp_dir().join(format!("cemv-mapa-{}", std::process::id()));
    let home = base.join("home");
    for (proj, extra) in [("aberto", ""), ("reservado", "sensibilidade: alta\n"), ("fora", "crossmem: nenhum\n")] {
        let v = home.join(format!("dev/{proj}/{proj}SecondBrain"));
        escrever(&v.join("_secondbrain.md"), &format!("---\n{extra}---\n"));
        escrever(&v.join("a.md"), &format!("# Titulo de {proj}\n\ncorpo-secreto-{proj}\n\n[[b]] relacionado: aberto:a\n"));
        escrever(&v.join("b.md"), &format!("---\nrelacionado: aberto:a\n---\n\n# Segunda {proj}\n\ncorpo-secreto-{proj}\n"));
    }
    let amb = Ambiente { home: home.clone(), banco: base.join("x.db") };
    let (c, _) = indexar(&amb, false).unwrap();
    let destino = base.join("mapa");
    let r = mapa::exportar(&c, &destino).unwrap();
    let t = tudo(&destino);
    assert_eq!(r.projetos, 2);
    assert!(r.entre_projetos >= 1, "a ligação declarada entre projetos aparece");
    assert!(t.contains("Titulo de aberto") && t.contains("Titulo de reservado"));
    assert!(!t.contains("corpo-secreto"), "nenhum corpo de nota sai do vault");
    assert!(!t.contains("Titulo de fora"), "crossmem nenhum não entra");
    assert!(t.contains("tags: [tipo-") && t.contains("projeto-aberto"), "tipo e projeto viram tags para o filtro do grafo");
    assert!(t.contains("entre-projetos"), "nota com ligação entre projetos ganha a tag");
    mapa::exportar(&c, &destino).unwrap(); // refazer é seguro

    let alheia = base.join("alheia");
    escrever(&alheia.join("meu.md"), "não apague");
    assert!(mapa::exportar(&c, &alheia).is_err());
    assert!(alheia.join("meu.md").is_file());
    fs::remove_dir_all(base).unwrap();
}
