//! JSON-over-HTTP API.
//!
//! A deliberately small, dependency-light server: `tiny_http` on 127.0.0.1 with a
//! token guard. The same binary serves the UI, so the desktop app and a browser
//! (or the uTools plugin) talk to exactly the same endpoints.

use crate::export;
use crate::model::*;
use crate::nl;
use crate::store::{Store, today_string};
use crate::Error;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct Api {
    pub store: Arc<Store>,
    /// When set, every /api request must carry this token (header `x-todo-token`
    /// or `?token=` — the latter for <img>/download links).
    pub token: Option<String>,
}

impl Api {
    /// Handle one request. Returns the HTTP status and body.
    pub fn dispatch(
        &self,
        method: &str,
        path: &str,
        query: &str,
        body: &[u8],
        provided_token: Option<&str>,
    ) -> (u16, &'static str, String) {
        // (status, content_type, body)
        let path = path.trim_end_matches('/');
        let q = parse_query(query);

        if let Some(expected) = &self.token {
            let from_query = q.get("token");
            let ok = matches!(provided_token, Some(t) if t == expected)
                || matches!(from_query, Some(t) if t == expected);
            if !ok {
                return (401, JSON, r#"{"error":"unauthorized"}"#.to_string());
            }
        }

        match (method, path) {
            ("GET", "/api/health") => {
                return (200, JSON, json!({"ok": true, "version": env!("CARGO_PKG_VERSION")}).to_string())
            }
            ("GET", "/api/bootstrap") => return self.bootstrap(),
            ("GET", "/api/tasks") => return self.list(&q),
            ("POST", "/api/tasks") => return self.create(body),
            ("GET", "/api/projects") => return self.projects(),
            ("POST", "/api/projects") => return self.create_project(body),
            ("GET", "/api/stats") => return self.stats(),
            ("GET", "/api/parse") => return self.parse_nl(&q),
            ("GET", "/api/reminders/due") => return self.reminders_due(&q),
            ("GET", "/api/search") => return self.list(&q),
            ("GET", "/api/export") => return self.export(&q),
            ("GET", "/api/meta") => return self.get_meta(&q),
            ("POST", "/api/meta") => return self.set_meta(body),
            ("GET", "/api/mcp/info") => return self.mcp_info(),
            ("GET", "/api/update/check") => return self.update_check(),
            ("POST", "/api/update/apply") => return self.update_apply(),
            ("POST", "/api/import") => return self.import(body),
            _ => {}
        }

        // Handled before the `/api/tasks/{id}` prefix so it is not shadowed.
        if path == "/api/tasks/reorder" && method == "POST" {
            return self.reorder(body);
        }

        // /api/tasks/{id}[/action]
        if let Some(rest) = path.strip_prefix("/api/tasks/") {
            let mut parts = rest.splitn(2, '/');
            let id = parts.next().unwrap_or("");
            let action = parts.next().unwrap_or("");
            if id.is_empty() {
                return (404, JSON, err("not found"));
            }
            return match (method, action) {
                ("GET", "") => self.get_task(id),
                ("PATCH", "") => self.update_task(id, body),
                ("DELETE", "") => self.delete_task(id),
                ("POST", "complete") => self.complete(id),
                ("POST", "reopen") => self.reopen(id),
                ("POST", "move") => self.move_task(id, body),
                ("POST", "reminder/ack") => self.ack_reminder(id),
                ("POST", "focus/start") => self.focus_start(id, body),
                ("POST", "focus/stop") => self.focus_stop(id, body),
                _ => (404, JSON, err("not found")),
            };
        }

        if let Some(id) = path.strip_prefix("/api/projects/") {
            return match method {
                "PATCH" => self.update_project(id, body),
                "DELETE" => self.delete_project(id),
                _ => (404, JSON, err("not found")),
            };
        }

        (404, JSON, err("not found"))
    }

    fn bootstrap(&self) -> (u16, &'static str, String) {
        let body = match (
            self.store.list_projects(),
            self.store.list_tasks(&TaskQuery::default()),
            self.store.stats(),
        ) {
            (Ok(projects), Ok(tasks), Ok(stats)) => json!({
                "projects": projects,
                "tasks": tasks,
                "stats": stats,
                "today": today_string(),
            }),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                return (500, JSON, err(&e.to_string()))
            }
        };
        (200, JSON, body.to_string())
    }

    fn list(&self, q: &Q) -> (u16, &'static str, String) {
        let query = TaskQuery {
            status: q.get("status").map(|s| s.to_string()),
            project_id: q.get("project").map(|s| s.to_string()),
            tag: q.get("tag").map(|s| s.to_string()),
            due_before: q.get("due_before").map(|s| s.to_string()),
            due_on: q.get("due_on").map(|s| s.to_string()),
            q: q.get("q").map(|s| s.to_string()),
            include_overdue_only: Some(q.get("overdue").map(|s| s == "1").unwrap_or(false)),
            limit: q.get("limit").and_then(|s| s.parse().ok()),
            offset: q.get("offset").and_then(|s| s.parse().ok()),
        };
        match self.store.list_tasks(&query) {
            Ok(tasks) => (200, JSON, json!(tasks).to_string()),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    fn create(&self, body: &[u8]) -> (u16, &'static str, String) {
        let input: TaskInput = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.create_task(input.into_task()) {
            Ok(t) => (201, JSON, json!(t).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn get_task(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.get_task(id) {
            Ok(t) => (200, JSON, json!(t).to_string()),
            Err(Error::NotFound(_)) => (404, JSON, err("任务不存在")),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    fn update_task(&self, id: &str, body: &[u8]) -> (u16, &'static str, String) {
        let patch: TaskPatch = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.update_task(id, &patch) {
            Ok(t) => (200, JSON, json!(t).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn delete_task(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.delete_task(id) {
            Ok(()) => (200, JSON, r#"{"ok":true}"#.to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn complete(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.complete_task(id) {
            Ok(out) => (200, JSON, json!(out).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn reopen(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.reopen_task(id) {
            Ok(t) => (200, JSON, json!(t).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn move_task(&self, id: &str, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct Move {
            project: Option<String>,
        }
        let mv: Move = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.move_task(id, mv.project.as_deref()) {
            Ok(t) => (200, JSON, json!(t).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn reorder(&self, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct Reorder {
            ids: Vec<String>,
        }
        let r: Reorder = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.reorder(&r.ids) {
            Ok(()) => (200, JSON, r#"{"ok":true}"#.to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn projects(&self) -> (u16, &'static str, String) {
        match self.store.list_projects() {
            Ok(p) => (200, JSON, json!(p).to_string()),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    fn create_project(&self, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct NewProject {
            name: String,
            #[serde(default)]
            color: Option<String>,
            #[serde(default)]
            icon: Option<String>,
        }
        let p: NewProject = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.create_project(&p.name, p.color.as_deref().unwrap_or(""), p.icon.as_deref().unwrap_or("")) {
            Ok(p) => (201, JSON, json!(p).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn update_project(&self, id: &str, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct P {
            #[serde(default)]
            name: Option<String>,
            #[serde(default)]
            color: Option<String>,
            #[serde(default)]
            icon: Option<String>,
            #[serde(default)]
            archived: Option<bool>,
        }
        let p: P = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        let mut cur = match self.store.list_projects() {
            Ok(list) => match list.into_iter().find(|x| x.id == id) {
                Some(x) => x,
                None => return (404, JSON, err("清单不存在")),
            },
            Err(e) => return (500, JSON, err(&e.to_string())),
        };
        if let Some(n) = p.name {
            if n.trim().is_empty() {
                return (400, JSON, err("清单名称不能为空"));
            }
            cur.name = n.trim().to_string();
        }
        if let Some(c) = p.color {
            cur.color = c;
        }
        if let Some(ic) = p.icon {
            cur.icon = ic;
        }
        if let Some(a) = p.archived {
            cur.archived = a;
        }
        match self.store.update_project(&cur) {
            Ok(()) => (200, JSON, json!(cur).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn delete_project(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.delete_project(id) {
            Ok(()) => (200, JSON, r#"{"ok":true}"#.to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn stats(&self) -> (u16, &'static str, String) {
        match self.store.stats() {
            Ok(s) => (200, JSON, json!(s).to_string()),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    fn parse_nl(&self, q: &Q) -> (u16, &'static str, String) {
        let text = q.get("text").unwrap_or("");
        let today = chrono::Local::now().date_naive();
        let d = nl::parse(text, today);
        (200, JSON, json!(d).to_string())
    }

    fn export(&self, q: &Q) -> (u16, &'static str, String) {
        let format = q.get("format").unwrap_or("json");
        let tasks = match self.store.all_tasks() {
            Ok(t) => t,
            Err(e) => return (500, JSON, err(&e.to_string())),
        };
        let projects = self.store.list_projects().unwrap_or_default();
        match format {
            "md" | "markdown" => match export::to_markdown(&tasks, &projects) {
                Ok(s) => (200, "text/markdown; charset=utf-8".into(), s),
                Err(e) => (500, JSON, err(&e.to_string())),
            },
            "csv" => match export::to_csv(&tasks) {
                Ok(s) => (200, "text/csv; charset=utf-8".into(), s),
                Err(e) => (500, JSON, err(&e.to_string())),
            },
            "ics" => match export::to_ics(&tasks) {
                Ok(s) => (200, "text/calendar; charset=utf-8".into(), s),
                Err(e) => (500, JSON, err(&e.to_string())),
            },
            _ => match export::to_json(&tasks, &projects) {
                Ok(s) => (200, JSON, s),
                Err(e) => (500, JSON, err(&e.to_string())),
            },
        }
    }

    fn get_meta(&self, q: &Q) -> (u16, &'static str, String) {
        let key = q.get("key").unwrap_or("settings");
        match self.store.get_meta(key) {
            Ok(v) => (200, JSON, json!({ "key": key, "value": v }).to_string()),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    /// Capabilities and the sibling MCP server executable bundled with this
    /// build. The settings dialog uses it to show an accurate client config.
    fn mcp_info(&self) -> (u16, &'static str, String) {
        let exe_name = if cfg!(windows) { "todosuper-mcp.exe" } else { "todosuper-mcp" };
        let expected = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(exe_name)));
        let available = expected.as_ref().map(|p| p.is_file()).unwrap_or(false);
        let body = json!({
            "transport": ["stdio", "streamable-http"],
            "stdio": { "command": if available { expected.as_ref().map(|p| p.to_string_lossy().to_string()) } else { None }, "args": [] },
            "http": { "default_url": "http://127.0.0.1:37337/mcp", "health": "http://127.0.0.1:37337/health", "auth": "Authorization: Bearer <token>", "note": "启动 todosuper-mcp --http 后终端会打印 token；仅监听回环地址" },
            "tools": crate::mcp::tool_names(),
            "version": crate::mcp::SERVER_VERSION,
            "available": available,
            "executable": expected.map(|p| p.to_string_lossy().to_string()),
            "hint": if available { "在同目录启动 todosuper-mcp 即可作为 MCP 客户端子进程，默认共享桌面版数据库" } else { "当前运行目录旁未找到 todosuper-mcp 可执行文件；请使用发布包，或把 todosuper-mcp 放到桌面程序同目录" },
        });
        (200, JSON, body.to_string())
    }

    fn update_check(&self) -> (u16, &'static str, String) {
        let body = match crate::update::check_for_update() {
            Ok(v) => v,
            Err(e) => json!({ "ok": false, "error": e }),
        };
        (200, JSON, body.to_string())
    }

    fn update_apply(&self) -> (u16, &'static str, String) {
        let body = match crate::update::start_update() {
            Ok(v) => v,
            Err(e) => json!({ "ok": false, "started": false, "error": e }),
        };
        (200, JSON, body.to_string())
    }

    fn set_meta(&self, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct M {
            key: String,
            value: String,
        }
        let m: M = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.set_meta(&m.key, &m.value) {
            Ok(()) => (200, JSON, r#"{"ok":true}"#.to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn import(&self, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct Imp {
            tasks: Vec<Task>,
            #[serde(default)]
            projects: Vec<Project>,
        }
        let imp: Imp = match parse_body(body) {
            Ok(v) => v,
            Err(e) => return (400, JSON, err(&e)),
        };
        match self.store.replace_all(&imp.tasks, &imp.projects) {
            Ok(n) => (200, JSON, json!({ "imported": n }).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn focus_start(&self, id: &str, body: &[u8]) -> (u16, &'static str, String) {
        #[derive(serde::Deserialize)]
        struct F {
            #[serde(default)]
            minutes: Option<i64>,
        }
        let f: F = parse_body(body).unwrap_or(F { minutes: None });
        match self.store.start_focus(Some(id), "focus") {
            Ok(s) => (201, JSON, json!(s).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    fn focus_stop(&self, id: &str, _body: &[u8]) -> (u16, &'static str, String) {
        match self.store.stop_focus_for_task(id) {
            Ok(s) => (200, JSON, json!(s).to_string()),
            Err(e) => (400, JSON, err(&e.to_string())),
        }
    }

    /// Tasks whose reminder time has arrived and which have not been acknowledged yet.
    /// `within` (minutes, 0..=1440, default 0) looks ahead; a plugin can call this
    /// periodically and acknowledge each delivered reminder so it fires exactly once.
    fn reminders_due(&self, q: &Q) -> (u16, &'static str, String) {
        let within = q
            .get("within")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0)
            .clamp(0, 1440);
        match self.store.due_reminders(within) {
            Ok(tasks) => (200, JSON, json!({ "tasks": tasks }).to_string()),
            Err(e) => (500, JSON, err(&e.to_string())),
        }
    }

    fn ack_reminder(&self, id: &str) -> (u16, &'static str, String) {
        match self.store.get_task(id) {
            Err(Error::NotFound(_)) => (404, JSON, err("任务不存在")),
            Err(e) => (500, JSON, err(&e.to_string())),
            Ok(_) => match self.store.mark_reminded(id) {
                Ok(()) => (200, JSON, r#"{"ok":true}"#.to_string()),
                Err(e) => (500, JSON, err(&e.to_string())),
            },
        }
    }
}

const JSON: &str = "application/json; charset=utf-8";

/// Body accepted by `POST /api/tasks`; everything but `title` is optional.
#[derive(serde::Deserialize, Default)]
struct TaskInput {
    #[serde(default)]
    title: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    due: Option<String>,
    #[serde(default)]
    due_time: Option<String>,
    /// Legacy single-axis value. When importance/urgency are supplied, priority
    /// is ignored for the axes and recomputed as their maximum.
    #[serde(default)]
    priority: Option<i64>,
    #[serde(default)]
    importance: Option<i64>,
    #[serde(default)]
    urgency: Option<i64>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    repeat: Option<String>,
    #[serde(default)]
    estimate_min: Option<i64>,
    #[serde(default)]
    remind_before: Option<i64>,
}

impl TaskInput {
    fn into_task(self) -> Task {
        let legacy = self.priority.unwrap_or(0).clamp(0, 4);
        let any_axis = self.importance.is_some() || self.urgency.is_some();
        let importance = self.importance
            .unwrap_or(if any_axis { 0 } else { legacy }).clamp(0, 4);
        let urgency = self.urgency
            .unwrap_or(if any_axis { 0 } else { legacy }).clamp(0, 4);
        Task {
            id: String::new(),
            title: self.title,
            notes: self.notes,
            due: self.due,
            due_time: self.due_time,
            priority: importance.max(urgency),
            importance,
            urgency,
            status: self.status.unwrap_or_else(|| "open".into()),
            project_id: self.project_id,
            tags: self.tags,
            repeat: self.repeat,
            estimate_min: self.estimate_min,
            order_key: 0.0,
            created_at: String::new(),
            updated_at: String::new(),
            completed_at: None,
            remind_before: self.remind_before,
            reminded: false,
        }
    }
}

fn err(msg: &str) -> String {
    json!({ "error": msg }).to_string()
}

fn parse_body<T: DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    if body.is_empty() {
        return Err("请求体为空".into());
    }
    serde_json::from_slice(body).map_err(|e| format!("JSON 解析失败: {e}"))
}

/// Very small query-string helper; no urlencoding crate needed for our own UI,
/// but percent-decoding is supported so `?q=%E6%8A%A5%E5%91%8A` works.
struct Q(Vec<(String, String)>);

impl Q {
    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

fn parse_query(query: &str) -> Q {
    Q(query
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|pair| {
            let mut it = pair.splitn(2, '=');
            let k = percent_decode(it.next().unwrap_or(""));
            let v = percent_decode(it.next().unwrap_or(""));
            (k, v)
        })
        .collect())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = &s[i + 1..i + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Serve one request through `tiny_http`, resolving the (optional) static asset.
pub fn handle(
    api: &Api,
    mut req: tiny_http::Request,
    static_dir: Option<&std::path::Path>,
) -> std::io::Result<()> {
    let url = req.url().to_string();
    let (path, query) = match url.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (url.clone(), String::new()),
    };

    let method_owned = req.method().as_str().to_string();
    // CORS: the uTools plugin (file:// origin) and browser tabs call this API.
    if method_owned == "OPTIONS" {
        let mut resp = tiny_http::Response::empty(204);
        for (k, v) in CORS_HEADERS {
            resp = resp.with_header(
                tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header"),
            );
        }
        return req.respond(resp);
    }

    if !path.starts_with("/api/") {
        return serve_static(req, &path, static_dir);
    }

    let token = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("x-todo-token"))
        .map(|h| h.value.as_str().to_string());

    let method = method_owned;
    let mut body = Vec::new();
    if matches!(method.as_str(), "POST" | "PATCH" | "PUT") {
        use std::io::Read;
        let mut r = req.as_reader();
        let _ = r.read_to_end(&mut body);
    }

    let (status, ctype, text) = api.dispatch(&method, &path, &query, &body, token.as_deref());
    let header = tiny_http::Header::from_bytes(&b"Content-Type"[..], ctype.as_bytes())
        .expect("valid header");
    let mut response = tiny_http::Response::from_string(text)
        .with_status_code(status)
        .with_header(header)
        .with_header(
            tiny_http::Header::from_bytes(&b"Cache-Control"[..], b"no-store").expect("valid header"),
        );
    for (k, v) in CORS_HEADERS {
        response = response.with_header(
            tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).expect("valid header"),
        );
    }
    req.respond(response)
}

const CORS_HEADERS: [(&str, &str); 5] = [
    ("Access-Control-Allow-Origin", "*"),
    ("Access-Control-Allow-Methods", "GET, POST, PATCH, DELETE, OPTIONS"),
    ("Access-Control-Allow-Headers", "Content-Type, x-todo-token"),
    ("Access-Control-Max-Age", "600"),
    ("Vary", "Origin"),
];

fn serve_static(
    req: tiny_http::Request,
    path: &str,
    static_dir: Option<&std::path::Path>,
) -> std::io::Result<()> {
    let Some(dir) = static_dir else {
        return req.respond(tiny_http::Response::from_string("Not Found").with_status_code(404));
    };
    let rel = if path == "/" || path.is_empty() {
        "index.html"
    } else {
        path.trim_start_matches('/')
    };
    // Path traversal guard: only plain names and one level of sub-directory.
    if rel.contains("..") {
        return req.respond(tiny_http::Response::from_string("Bad Request").with_status_code(400));
    }
    let file = dir.join(rel);
    let bytes = match std::fs::read(&file) {
        Ok(b) => b,
        Err(_) => {
            // SPA fallback
            match std::fs::read(dir.join("index.html")) {
                Ok(b) => b,
                Err(_) => {
                    return req
                        .respond(tiny_http::Response::from_string("Not Found").with_status_code(404))
                }
            }
        }
    };
    let ctype = mime_for(rel);
    let header =
        tiny_http::Header::from_bytes(&b"Content-Type"[..], ctype.as_bytes()).expect("valid header");
    let cache = tiny_http::Header::from_bytes(&b"Cache-Control"[..], &b"no-cache"[..])
        .expect("valid header");
    req.respond(tiny_http::Response::from_data(bytes).with_header(header).with_header(cache))
}

fn mime_for(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".html") || lower.ends_with(".htm") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".json") {
        JSON
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else {
        "application/octet-stream"
    }
}

/// Extra convenience for the desktop app: same dispatch, but returning `Value`.
pub fn dispatch_value(api: &Api, method: &str, path: &str, body: Value) -> (u16, Value) {
    let raw = body.to_string();
    let (status, _ct, text) = api.dispatch(method, path, "", raw.as_bytes(), None);
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}
