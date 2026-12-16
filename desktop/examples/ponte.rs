//! SÓ PARA DESENVOLVIMENTO: serve `ui/` e `POST /api` no 127.0.0.1, chamando o mesmo `tela::chamar` da janela.
//! Recusa rodar sem banco e HOME isolados. Não entra no binário do app.
use cemv_core::{indice::Ambiente, tela};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;

fn responder(mut s: TcpStream, status: &str, tipo: &str, corpo: &[u8]) {
    let csp = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'";
    let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Type: {tipo}; charset=utf-8\r\nContent-Security-Policy: {csp}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", corpo.len());
    let _ = s.write_all(corpo);
}

fn atender(s: TcpStream, porta: u16) {
    let mut r = BufReader::new(match s.try_clone() {
        Ok(x) => x,
        Err(_) => return,
    });
    let mut linha = String::new();
    if r.read_line(&mut linha).is_err() {
        return;
    }
    let mut partes = linha.split_whitespace();
    let (metodo, alvo) = (partes.next().unwrap_or(""), partes.next().unwrap_or("/"));
    let (mut tamanho, mut host, mut tipo) = (0usize, String::new(), String::new());
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            match k.to_ascii_lowercase().as_str() {
                "content-length" => tamanho = v.trim().parse().unwrap_or(0),
                "host" => host = v.trim().to_string(),
                "content-type" => tipo = v.trim().to_string(),
                _ => {}
            }
        }
    }
    // Host fixo contra DNS rebinding; `application/json` obriga preflight a quem vier de outra origem.
    if host != format!("127.0.0.1:{porta}") {
        return responder(s, "403 Forbidden", "text/plain", b"host");
    }
    if metodo == "POST" && alvo == "/api" {
        if !tipo.starts_with("application/json") || tamanho > 2_000_000 {
            return responder(s, "400 Bad Request", "text/plain", b"pedido");
        }
        let mut corpo = vec![0; tamanho];
        if r.read_exact(&mut corpo).is_err() {
            return;
        }
        let pedido: Value = serde_json::from_slice(&corpo).unwrap_or_default();
        let saida = match tela::chamar(&Ambiente::do_sistema(), pedido["op"].as_str().unwrap_or(""), &pedido["p"]) {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"erro": e}),
        };
        return responder(s, "200 OK", "application/json", saida.to_string().as_bytes());
    }
    let nome = if alvo == "/" { "index.html" } else { alvo.trim_start_matches('/') };
    if nome.contains("..") || nome.contains('/') {
        return responder(s, "404 Not Found", "text/plain", b"nada");
    }
    let tipo = match nome.rsplit('.').next() {
        Some("html") => "text/html",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        _ => "application/octet-stream",
    };
    match std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("ui").join(nome)) {
        Ok(b) => responder(s, "200 OK", tipo, &b),
        Err(_) => responder(s, "404 Not Found", "text/plain", b"nada"),
    }
}

fn main() {
    let home = std::env::var("HOME").unwrap_or_default();
    if !home.contains("/target/demo") || cemv_core::indice::env("XMEM_DB").is_none() || cemv_core::indice::env("DADOS").is_none() {
        eprintln!("a ponte só roda isolada: use dev/demo.sh");
        std::process::exit(2);
    }
    let porta: u16 = std::env::var("CEMV_PONTE_PORTA").ok().and_then(|p| p.parse().ok()).unwrap_or(4178);
    let ouvinte = TcpListener::bind(("127.0.0.1", porta)).expect("porta ocupada");
    println!("ponte em http://127.0.0.1:{porta}");
    for s in ouvinte.incoming().flatten() {
        std::thread::spawn(move || atender(s, porta));
    }
}
