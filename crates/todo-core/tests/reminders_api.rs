//! Contract tests for the reminder endpoints the uTools plugin polls.
//! A reminder is delivered once: `GET /api/reminders/due` returns it until
//! `POST /api/tasks/{id}/reminder/ack` acknowledges it, after which it is silent.

use std::sync::Arc;

use chrono::{Duration, Local};
use serde_json::{json, Value};
use todo_core::api::Api;
use todo_core::Store;

fn api() -> Api {
    Api {
        store: Arc::new(Store::open_in_memory().unwrap()),
        token: Some("secret".into()),
    }
}

fn call(api: &Api, method: &str, path: &str, query: &str, body: Value) -> (u16, Value) {
    let raw = body.to_string();
    let (status, _ct, text) = api.dispatch(
        method,
        path,
        query,
        if raw == "null" { b"" } else { raw.as_bytes() },
        Some("secret"),
    );
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

fn create_due(api: &Api, title: &str, minutes_from_now: i64, remind_before: Option<i64>) -> String {
    let at = Local::now().naive_local() + Duration::minutes(minutes_from_now);
    let (status, task) = call(
        api,
        "POST",
        "/api/tasks",
        "",
        json!({
            "title": title,
            "due": at.format("%Y-%m-%d").to_string(),
            "due_time": at.format("%H:%M").to_string(),
            "remind_before": remind_before,
        }),
    );
    assert_eq!(status, 201, "create failed: {task}");
    task["id"].as_str().unwrap().to_string()
}

fn due_titles(api: &Api, within: &str) -> Vec<String> {
    let (status, body) = call(api, "GET", "/api/reminders/due", within, Value::Null);
    assert_eq!(status, 200, "{body}");
    body["tasks"]
        .as_array()
        .expect("tasks array")
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn reminder_fires_once_and_ack_is_required() {
    let api = api();
    let id = create_due(&api, "交水费", -1, Some(0));
    assert_eq!(due_titles(&api, ""), vec!["交水费"]);

    // Polling again before acknowledging is harmless and still returns the task once.
    assert_eq!(due_titles(&api, "").len(), 1);

    let (status, body) = call(&api, "POST", &format!("/api/tasks/{id}/reminder/ack"), "", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(body["ok"], true);
    assert!(due_titles(&api, "").is_empty(), "acknowledged reminder must not fire again");

    // The task itself is still open and untouched.
    let (status, task) = call(&api, "GET", &format!("/api/tasks/{id}"), "", Value::Null);
    assert_eq!(status, 200);
    assert_eq!(task["status"], "open");
    assert_eq!(task["title"], "交水费");
}

#[test]
fn only_open_tasks_with_remind_before_are_returned() {
    let api = api();
    create_due(&api, "没有提醒", -5, None);
    create_due(&api, "明天的事", 60 * 24, Some(0));
    let done_id = create_due(&api, "已完成", -5, Some(0));
    let (status, _) = call(&api, "POST", &format!("/api/tasks/{done_id}/complete"), "", json!({}));
    assert_eq!(status, 200);

    assert!(due_titles(&api, "").is_empty());
    // Looking ahead one hour surfaces only the reminder that is inside the window.
    let ahead = create_due(&api, "半小时后", 30, Some(0));
    assert_eq!(due_titles(&api, "within=45"), vec!["半小时后"]);
    let (status, _) = call(&api, "POST", &format!("/api/tasks/{ahead}/reminder/ack"), "", Value::Null);
    assert_eq!(status, 200);
    assert!(due_titles(&api, "within=45").is_empty());
}

#[test]
fn ack_unknown_and_bad_within_are_handled() {
    let api = api();
    let (status, body) = call(&api, "POST", "/api/tasks/nope/reminder/ack", "", Value::Null);
    assert_eq!(status, 404, "{body}");

    // A malformed window must not widen the query; it falls back to "now".
    create_due(&api, "现在", -1, Some(0));
    assert_eq!(due_titles(&api, "within=abc"), vec!["现在"]);
}

#[test]
fn reminder_endpoints_require_token() {
    let api = api();
    let (status, _ct, _body) = api.dispatch("GET", "/api/reminders/due", "", b"", None);
    assert_eq!(status, 401);
    let (status, _ct, _body) = api.dispatch("POST", "/api/tasks/x/reminder/ack", "", b"", None);
    assert_eq!(status, 401);
}
