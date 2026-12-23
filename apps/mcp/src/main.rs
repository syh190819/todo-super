//! `todosuper-mcp` — standalone stdio / loopback-HTTP MCP server for TodoSuper.
//!
//! stdio mode is the default and speaks newline-delimited JSON-RPC on
//! stdin/stdout. It never logs to stdout (stdout is protocol-only).
//! `--http [127.0.0.1:37337]` serves a stateless Streamable HTTP endpoint at
//! `/mcp`, protected by a bearer token.

use serde_json::json;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::PathBuf;
use std::process::exit;
use tiny_http::{Header, Request, Response, Server};
use todo_core::mcp::{self, SERVER_NAME, SERVER_VERSION};
use todo_core::paths;
use todo_core::Store;

const DEFAULT_HTTP_ADDR: &str = "127.0.0.1:37337";
const DEFAULT_TOKEN_META: &str = "mcp_http_token";

fn help() -> &'static str {
    "todosuper-mcp — TodoSuper 的内置 MCP Server（stdio / Streamable HTTP）\n\
\n\
用法:\n\
  todosuper-mcp [--data-dir <dir>]                  stdio MCP（默认，供 MCP 客户端以子进程方式启动）\n\
  todosuper-mcp --http [127.0.0.1:37337] [--token <t>] [--data-dir <dir>]\n\
                                                   启动本机 Streamable HTTP MCP（仅回环地址）\n\
  todosuper-mcp --version | --help\n\
\n\
说明:\n\
  · 默认使用与 TodoSuper 桌面版相同的数据目录（%APPDATA%\\TodoSuper\\todos.db）。\n\
  · --data-dir 可指向其它目录（测试或隔离环境）；也可设环境变量 TODO_SUPER_DATA_DIR。\n\
  · stdio 模式 stdout 只输出 JSON-RPC，日志请勿写到 stdout。\n\
  · HTTP 模式需要 Authorization: Bearer <token> 或 X-TodoSuper-Token: <token>。\n\
    token 优先取 --token，其次环境变量 TODOSUPER_MCP_TOKEN，否则自动生成并保存在本地数据库。\n\
  · HTTP 启动后会向 stdout 打印一行 ready JSON（含 url 与 token），可用 GET /health 探活。\n"
}

struct Options {
    data_dir: Option<PathBuf>,
    http: Option<String>,
    token: Option<String>,
}

fn parse_args() -> Result<Option<Options>, String> {
    let mut data_dir = None;
    let mut http = None;
    let mut token = None;
    let mut it = std::env::args().skip(1).peekable();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{}", help());
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("todosuper-mcp {SERVER_VERSION}");
                return Ok(None);
            }
            "--data-dir" => {
                let v = it.next().ok_or_else(|| "--data-dir 需要一个目录参数".to_string())?;
                if v.trim().is_empty() {
                    return Err("--data-dir 不能为空".to_string());
                }
                data_dir = Some(PathBuf::from(v));
            }
            "--token" => {
                let v = it.next().ok_or_else(|| "--token 需要一个参数".to_string())?;
                if v.trim().is_empty() {
                    return Err("--token 不能为空".to_string());
                }
                token = Some(v);
            }
            "--http" => {
                // Optional address: `--http 127.0.0.1:0` or just `--http` (default port).
                let addr = match it.peek() {
                    Some(next) if !next.starts_with('-') => it.next().unwrap(),
                    _ => DEFAULT_HTTP_ADDR.to_string(),
                };
                http = Some(addr);
            }
            other => return Err(format!("未知参数：{other}（用 --help 查看用法）")),
        }
    }
    Ok(Some(Options { data_dir, http, token }))
}

fn open_store(opts: &Options) -> Result<Store, String> {
    let dir = match &opts.data_dir {
        Some(d) => d.clone(),
        None => paths::resolve_data_dir()?,
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建数据目录 {}：{e}", dir.display()))?;
    let db = dir.join("todos.db");
    Store::open(&db).map_err(|e| format!("无法打开数据库 {}：{e}", db.display()))
}

fn run_stdio(store: &Store) -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| format!("读取 stdin 失败：{e}"))?;
        if let Some(reply) = mcp::handle_line(store, &line) {
            writeln!(out, "{reply}").map_err(|e| format!("写入 stdout 失败：{e}"))?;
            out.flush().map_err(|e| format!("刷新 stdout 失败：{e}"))?;
        }
    }
    Ok(())
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    matches!(h.as_str(), "127.0.0.1" | "localhost" | "::1")
}

fn split_host_port(addr: &str) -> Option<(&str, &str)> {
    let s = addr.trim();
    if let Some(rest) = s.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = after.strip_prefix(':')?;
        Some((host, port))
    } else {
        let (host, port) = s.rsplit_once(':')?;
        Some((host, port))
    }
}

fn bearer(headers: &[tiny_http::Header], name_eq: fn(&str, &str) -> bool, wanted: &str) -> Option<String> {
    for h in headers {
        let name = h.field.as_str();
        if name_eq(name.as_str(), "Authorization") {
            let v = h.value.as_str().trim();
            if v.len() >= 7 && v[..7].eq_ignore_ascii_case("Bearer ") {
                return Some(v[7..].trim().to_string());
            }
        } else if name_eq(name.as_str(), "X-TodoSuper-Token") {
            return Some(h.value.as_str().trim().to_string());
        }
    }
    let _ = wanted;
    None
}

fn header_eq(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn send(request: Request, status: u16, content_type: Option<&str>, body: &str) -> io::Result<()> {
    let mut response = Response::from_data(body.as_bytes().to_vec()).with_status_code(status);
    if let Some(ct) = content_type {
        if let Ok(h) = Header::from_bytes("Content-Type", ct) {
            response = response.with_header(h);
        }
    }
    request.respond(response)
}

fn run_http(store: &Store, opts: &Options, addr: &str) -> Result<(), String> {
    let (host, port) = split_host_port(addr).ok_or_else(|| format!("无效的监听地址：{addr}（示例 127.0.0.1:37337）"))?;
    if !is_loopback_host(host) {
        return Err(format!("为安全起见只允许监听回环地址（127.0.0.1 / localhost / ::1），拒绝：{host}"));
    }
    let port_num: u16 = port.parse().map_err(|_| format!("无效端口：{port}"))?;
    // Rebuild a canonical bind string (brackets for IPv6).
    let bind_addr = if host.eq_ignore_ascii_case("localhost") {
        format!("127.0.0.1:{port_num}")
    } else if host.contains(':') {
        format!("[{host}]:{port_num}")
    } else {
        format!("{host}:{port_num}")
    };
    let token = match opts.token.clone().or_else(|| std::env::var("TODOSUPER_MCP_TOKEN").ok().filter(|s| !s.trim().is_empty())) {
        Some(t) => t,
        None => {
            let existing = store.get_meta(DEFAULT_TOKEN_META).ok().flatten().filter(|s| !s.trim().is_empty());
            match existing {
                Some(t) => t,
                None => {
                    let t = uuid::Uuid::new_v4().simple().to_string();
                    store.set_meta(DEFAULT_TOKEN_META, &t).map_err(|e| format!("保存 HTTP token 失败：{e}"))?;
                    t
                }
            }
        }
    };
    let server = Server::http(&bind_addr).map_err(|e| format!("无法监听 {bind_addr}：{e}"))?;
    let actual = server
        .server_addr()
        .to_ip()
        .map(|a| a.to_string())
        .unwrap_or_else(|| bind_addr.clone());
    let base = format!("http://{actual}");
    // The only non-protocol stdout output: one machine-readable ready line for
    // launchers/tests. stdio mode never reaches this code path.
    println!(
        "{}",
        json!({
            "event": "ready", "name": SERVER_NAME, "version": SERVER_VERSION,
            "transport": "streamable-http", "url": format!("{base}/mcp"),
            "health": format!("{base}/health"), "token": token, "pid": std::process::id()
        })
    );
    let _ = io::stdout().flush();

    for mut request in server.incoming_requests() {
        let method = request.method().as_str().to_ascii_uppercase();
        let raw_url = request.url().to_string();
        let path = raw_url.split('?').next().unwrap_or("").to_string();
        let outcome: io::Result<()> = (|| {
            if path == "/health" {
                if method == "GET" {
                    let body = json!({ "ok": true, "name": SERVER_NAME, "version": SERVER_VERSION, "transport": "streamable-http" }).to_string();
                    return send(request, 200, Some("application/json; charset=utf-8"), &body);
                }
                return send(request, 405, Some("application/json; charset=utf-8"), r#"{"ok":false,"error":"use GET /health"}"#);
            }
            if path != "/mcp" {
                return send(request, 404, Some("application/json; charset=utf-8"), r#"{"ok":false,"error":"not found; MCP endpoint is POST /mcp"}"#);
            }
            if method == "OPTIONS" {
                return send(request, 204, None, "");
            }
            if method != "POST" {
                return send(request, 405, Some("application/json; charset=utf-8"), r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32000,"message":"Method Not Allowed: use POST /mcp"}}"#);
            }
            // Authentication before reading/processing anything.
            let provided = bearer(request.headers(), header_eq, &token);
            let authorized = matches!(&provided, Some(v) if v == &token);
            if !authorized {
                return send(request, 401, Some("application/json; charset=utf-8"), r#"{"ok":false,"error":"unauthorized: send Authorization: Bearer <token>"}"#);
            }
            let mut body = Vec::new();
            if let Err(e) = request.as_reader().read_to_end(&mut body) {
                return send(request, 400, Some("application/json; charset=utf-8"), &json!({ "ok": false, "error": format!("cannot read body: {e}") }).to_string());
            }
            let (status, reply) = mcp::handle_http_body(store, &body);
            match reply {
                Some(json_body) => send(request, status, Some("application/json; charset=utf-8"), &json_body),
                None => send(request, status, None, ""),
            }
        })();
        if let Err(e) = outcome {
            eprintln!("todosuper-mcp: 响应请求失败：{e}");
        }
    }
    Ok(())
}

fn main() {
    let opts = match parse_args() {
        Ok(Some(o)) => o,
        Ok(None) => return,
        Err(e) => {
            eprintln!("todosuper-mcp: {e}");
            exit(2);
        }
    };
    let store = match open_store(&opts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("todosuper-mcp: {e}");
            exit(1);
        }
    };
    let result = match &opts.http {
        Some(addr) => run_http(&store, &opts, addr),
        None => run_stdio(&store),
    };
    if let Err(e) = result {
        eprintln!("todosuper-mcp: {e}");
        exit(1);
    }
}
