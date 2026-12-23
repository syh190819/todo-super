//! End-to-end tests for the real `todosuper-mcp.exe`: spawn the process, speak
//! its wire protocol, and check that data is persisted in SQLite.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_data_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!("todosuper-mcp-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct KillOnDrop(Child);
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn stdio_process_serves_session_and_persists_to_sqlite() {
    let dir = temp_data_dir("stdio");
    let mut child = Command::new(env!("CARGO_BIN_EXE_todosuper-mcp"))
        .arg("--data-dir")
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn todosuper-mcp");
    {
        let stdin = child.stdin.as_mut().unwrap();
        let lines = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"stdio-test","version":"1.0"}}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"todo_add","arguments":{"raw":"明天15:00交周报 !高 #工作 +测试清单 @30m"}}}"#,
            r#"{"jsonrpc":"2.0","id":"four","method":"tools/call","params":{"name":"todo_list","arguments":{"status":"open"}}}"#,
        ];
        for l in lines {
            writeln!(stdin, "{l}").unwrap();
        }
    }
    // Closing stdin must end the process cleanly (EOF = shutdown for stdio transports).
    let output = child.wait_with_output().expect("wait todosuper-mcp");
    assert!(output.status.success(), "status {:?}, stderr: {}", output.status, String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let replies: Vec<Value> = stdout.lines().map(|l| serde_json::from_str(l).expect("stdout must be pure JSON-RPC lines")).collect();
    assert_eq!(replies.len(), 4, "notification must not receive a reply: {stdout}");
    assert_eq!(replies[0]["id"], 1);
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], "todosuper-mcp");
    assert_eq!(replies[1]["id"], 2);
    let tools = replies[1]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 11);
    assert!(tools.iter().any(|t| t["name"] == "todo_complete"));
    assert_eq!(replies[2]["id"], 3);
    let created = &replies[2]["result"]["structuredContent"]["data"]["task"];
    assert_eq!(created["title"], "交周报");
    assert_eq!(created["priority"], 3);
    assert_eq!(created["estimate_min"], 30);
    assert_eq!(created["tags"], json!(["工作"]));
    assert!(created["id"].as_str().unwrap().len() > 8);
    assert_eq!(replies[3]["id"], "four", "string ids are echoed unchanged");
    assert_eq!(replies[3]["result"]["structuredContent"]["data"]["count"], 1);
    assert!(dir.join("todos.db").is_file(), "SQLite database must exist in --data-dir");
    let _ = std::fs::remove_dir_all(&dir);
}

fn http_request(port: u16, method: &str, path: &str, token: Option<&str>, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect MCP HTTP");
    let payload = body.unwrap_or("");
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\n"
    );
    if let Some(t) = token {
        req.push_str(&format!("Authorization: Bearer {t}\r\nX-TodoSuper-Token: {t}\r\n"));
    }
    req.push_str(&format!("Content-Length: {}\r\nConnection: close\r\n\r\n{payload}", payload.len()));
    stream.write_all(req.as_bytes()).unwrap();
    stream.flush().unwrap();
    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).unwrap();
    let text = String::from_utf8_lossy(&raw).to_string();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let status: u16 = head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    (status, body.to_string())
}

#[test]
fn http_process_requires_token_and_serves_streamable_http() {
    let dir = temp_data_dir("http");
    let child = Command::new(env!("CARGO_BIN_EXE_todosuper-mcp"))
        .args(["--http", "127.0.0.1:0", "--token", "test-token-123", "--data-dir"])
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn todosuper-mcp --http");
    let mut guard = KillOnDrop(child);
    let stdout = guard.0.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read ready line");
    let ready: Value = serde_json::from_str(line.trim()).unwrap_or_else(|e| panic!("bad ready line {line:?}: {e}"));
    assert_eq!(ready["event"], "ready");
    assert_eq!(ready["transport"], "streamable-http");
    assert_eq!(ready["token"], "test-token-123");
    let url = ready["url"].as_str().unwrap();
    let hostport = url.strip_prefix("http://").unwrap().split('/').next().unwrap();
    let port: u16 = hostport.rsplit_once(':').unwrap().1.parse().unwrap();
    assert_ne!(port, 0, "ready line must advertise the actual bound port");

    // Unauthenticated / wrong token are rejected before JSON-RPC parsing.
    let (status, _) = http_request(port, "POST", "/mcp", None, Some(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#));
    assert_eq!(status, 401);
    let (status, _) = http_request(port, "POST", "/mcp", Some("wrong"), Some(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#));
    assert_eq!(status, 401);

    // A full MCP request with bearer auth works over the HTTP endpoint.
    let (status, body) = http_request(
        port,
        "POST",
        "/mcp",
        Some("test-token-123"),
        Some(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#),
    );
    assert_eq!(status, 200, "body: {body}");
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(v["result"]["serverInfo"]["name"], "todosuper-mcp");

    let (status, body) = http_request(
        port,
        "POST",
        "/mcp",
        Some("test-token-123"),
        Some(r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"todo_create","arguments":{"title":"来自 HTTP 的任务","due":"2026-01-02","priority":2}}}"#),
    );
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["result"]["isError"], false, "{body}");
    assert_eq!(v["result"]["structuredContent"]["data"]["task"]["title"], "来自 HTTP 的任务");
    assert!(v["result"]["content"][0]["text"].as_str().unwrap().contains("来自 HTTP 的任务"));

    // Notifications are accepted with 202 and no body.
    let (status, body) = http_request(port, "POST", "/mcp", Some("test-token-123"), Some(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#));
    assert_eq!(status, 202);
    assert!(body.is_empty());

    // Invalid JSON -> 400 JSON-RPC parse error; unknown tool -> -32602; GET /mcp -> 405.
    let (status, body) = http_request(port, "POST", "/mcp", Some("test-token-123"), Some("{bad"));
    assert_eq!(status, 400);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], -32700);
    let (status, body) = http_request(port, "POST", "/mcp", Some("test-token-123"), Some(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#));
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["error"]["code"], -32602);
    let (status, _) = http_request(port, "GET", "/mcp", Some("test-token-123"), None);
    assert_eq!(status, 405);
    let (status, body) = http_request(port, "GET", "/health", None, None);
    assert_eq!(status, 200);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["name"], "todosuper-mcp");

    // The same task is visible in a separate stdio process reading the same DB.
    drop(guard);
    let mut stdio = Command::new(env!("CARGO_BIN_EXE_todosuper-mcp"))
        .arg("--data-dir")
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = stdio.stdin.as_mut().unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{{"name":"todo_list","arguments":{{"query":"HTTP"}}}}}}"#).unwrap();
    }
    let out = stdio.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let v: Value = serde_json::from_str(String::from_utf8(out.stdout).unwrap().trim()).unwrap();
    assert_eq!(v["result"]["structuredContent"]["data"]["count"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}
