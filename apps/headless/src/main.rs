//! TodoSuper headless backend.
//!
//! Serves the shared todo-core HTTP API and the embedded UI on a random
//! 127.0.0.1 port, backed by the same `%APPDATA%\TodoSuper\todos.db` the
//! desktop app uses (override with TODO_SUPER_DATA_DIR).
//!
//! Lifecycle: prints one JSON line on stdout once ready, then exits when its
//! stdin closes (the uTools preload keeps the pipe open for as long as the
//! plugin host lives) unless `--keep-alive` is passed. That makes orphaned
//! servers impossible even if the host crashes.

use std::io::{Read, Write};
use std::sync::Arc;

use serde_json::json;
use todo_core::api::{handle, Api};
use todo_core::Store;

const UI_INDEX: &str = include_str!("../../ui/index.html");
const UI_APP: &str = include_str!("../../ui/app.js");
const UI_LAYOUT: &str = include_str!("../../ui/layout.js");
const UI_CSS: &str = include_str!("../../ui/style.css");
const UI_STICKY: &str = include_str!("../../ui/sticky.html");

fn main() {
    // Same resolution order as the desktop app, so both share one database.
    let dir = match todo_core::paths::resolve_data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("cannot resolve data dir: {e}");
            std::process::exit(1);
        }
    };
    let _ = std::fs::create_dir_all(&dir);
    let ui_dir = dir.join("ui");
    let _ = std::fs::create_dir_all(&ui_dir);
    let _ = std::fs::write(ui_dir.join("index.html"), UI_INDEX);
    let _ = std::fs::write(ui_dir.join("app.js"), UI_APP);
    let _ = std::fs::write(ui_dir.join("layout.js"), UI_LAYOUT);
    let _ = std::fs::write(ui_dir.join("style.css"), UI_CSS);
    let _ = std::fs::write(ui_dir.join("sticky.html"), UI_STICKY);

    let store = match Store::open(dir.join("todos.db")) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("cannot open database: {e}");
            std::process::exit(1);
        }
    };
    let token = match store.get_meta("api_token").ok().flatten() {
        Some(t) if !t.is_empty() => t,
        _ => {
            let t = uuid::Uuid::new_v4().simple().to_string();
            let _ = store.set_meta("api_token", &t);
            t
        }
    };
    let api = Arc::new(Api {
        store,
        token: Some(token.clone()),
    });

    let server = match tiny_http::Server::http("127.0.0.1:0") {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot bind: {e}");
            std::process::exit(1);
        }
    };
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(0);
    let api_srv = api.clone();
    let ui_srv = ui_dir.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let _ = handle(&api_srv, req, Some(&ui_srv));
        }
    });

    let ready = json!({
        "port": port,
        "token": token,
        "api": format!("http://127.0.0.1:{port}"),
        "url": format!("http://127.0.0.1:{port}/?token={token}"),
        "pid": std::process::id(),
        "data_dir": dir.to_string_lossy(),
    });
    println!("{ready}");
    let _ = std::io::stdout().flush();

    let keep_alive = std::env::args().any(|a| a == "--keep-alive");
    if keep_alive {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
    // Exit when the parent closes our stdin pipe.
    let mut stdin = std::io::stdin();
    let mut buf = [0u8; 64];
    loop {
        match stdin.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
    }
    std::process::exit(0);
}
