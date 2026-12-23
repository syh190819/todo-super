//! Integration tests for the two-axis importance/urgency model and its
//! compatibility with the legacy single `priority` field.

use serde_json::{json, Value};
use std::sync::Arc;
use todo_core::api::Api;
use todo_core::model::{Project, Task, TaskPatch, TaskQuery};
use todo_core::store::Store;

fn new_task(title: &str) -> Task {
    serde_json::from_value(json!({
        "id": "",
        "title": title,
        "created_at": "",
        "updated_at": ""
    }))
    .expect("minimal task JSON")
}

fn patch(value: Value) -> TaskPatch {
    serde_json::from_value(value).expect("valid TaskPatch JSON")
}

#[test]
fn axes_are_independent_and_priority_tracks_the_higher_axis() {
    let store = Store::open_in_memory().unwrap();

    let mut first = new_task("写方案");
    first.importance = 4;
    first.urgency = 0;
    let first = store.create_task(first).unwrap();
    assert_eq!((first.importance, first.urgency, first.priority), (4, 0, 4));

    // Raising only urgency leaves importance untouched.
    let raised = store.update_task(&first.id, &patch(json!({ "urgency": 2 }))).unwrap();
    assert_eq!((raised.importance, raised.urgency, raised.priority), (4, 2, 4));

    // Lowering only importance recomputes the legacy compatibility value.
    let lowered = store.update_task(&first.id, &patch(json!({ "importance": 1 }))).unwrap();
    assert_eq!((lowered.importance, lowered.urgency, lowered.priority), (1, 2, 2));

    // Explicitly clearing both axes keeps priority at zero (not the old value).
    let cleared = store
        .update_task(&first.id, &patch(json!({ "importance": 0, "urgency": 0 })))
        .unwrap();
    assert_eq!((cleared.importance, cleared.urgency, cleared.priority), (0, 0, 0));

    // Out-of-range values are clamped instead of producing invalid rows.
    let clamped = store
        .update_task(&first.id, &patch(json!({ "importance": 9, "urgency": -3 })))
        .unwrap();
    assert_eq!((clamped.importance, clamped.urgency, clamped.priority), (4, 0, 4));

    let read = store.get_task(&first.id).unwrap();
    assert_eq!((read.importance, read.urgency, read.priority), (4, 0, 4));
    let listed = store.list_tasks(&TaskQuery::default()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].importance, listed[0].urgency, listed[0].priority), (4, 0, 4));

    // A pure urgency task reports urgency as its legacy priority.
    let mut second = new_task("回电话");
    second.urgency = 3;
    let second = store.create_task(second).unwrap();
    assert_eq!((second.importance, second.urgency, second.priority), (0, 3, 3));
}

#[test]
fn legacy_priority_mirrors_both_axes_and_explicit_axes_win_in_mixed_patches() {
    let store = Store::open_in_memory().unwrap();

    let mut legacy = new_task("旧客户端创建");
    legacy.priority = 3;
    let legacy = store.create_task(legacy).unwrap();
    assert_eq!((legacy.importance, legacy.urgency, legacy.priority), (3, 3, 3));

    // A legacy PATCH to priority updates both axes.
    let changed = store.update_task(&legacy.id, &patch(json!({ "priority": 1 }))).unwrap();
    assert_eq!((changed.importance, changed.urgency, changed.priority), (1, 1, 1));

    // When new and legacy fields arrive together the explicit axes win and
    // the legacy field is ignored for writing, then recomputed from them.
    let mixed = store
        .update_task(&legacy.id, &patch(json!({ "priority": 4, "importance": 0 })))
        .unwrap();
    assert_eq!((mixed.importance, mixed.urgency, mixed.priority), (0, 1, 1));

    // Explicit axis values, including zero, are authoritative.
    let zeroed = store
        .update_task(&legacy.id, &patch(json!({ "importance": 0, "urgency": 0 })))
        .unwrap();
    assert_eq!((zeroed.importance, zeroed.urgency, zeroed.priority), (0, 0, 0));

    // A later legacy-only patch still works on a row whose axes are zero.
    let restored = store.update_task(&legacy.id, &patch(json!({ "priority": 2 }))).unwrap();
    assert_eq!((restored.importance, restored.urgency, restored.priority), (2, 2, 2));
}

#[test]
fn replace_all_normalizes_legacy_backups_and_bounds_axis_values() {
    let store = Store::open_in_memory().unwrap();

    // Old JSON backups only carry priority.
    let old_backup: Vec<Task> = serde_json::from_value(json!([
        { "id": "old-1", "title": "只有旧优先级", "priority": 3, "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z" },
        { "id": "old-2", "title": "旧值为零", "priority": 0, "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-01T00:00:00Z" }
    ]))
    .unwrap();
    let mut bad = new_task("越界值");
    bad.id = "new-1".into();
    bad.importance = 99;
    bad.urgency = -5;
    let mut both = new_task("双轴备份");
    both.id = "new-2".into();
    both.importance = 1;
    both.urgency = 4;
    both.priority = 0;

    store.replace_all(&old_backup, &[] as &[Project]).unwrap();
    let tasks = store.list_tasks(&TaskQuery { status: Some("all".into()), ..Default::default() }).unwrap();
    let by_id = |id: &str| tasks.iter().find(|t| t.id == id).unwrap();
    assert_eq!((by_id("old-1").importance, by_id("old-1").urgency, by_id("old-1").priority), (3, 3, 3));
    assert_eq!((by_id("old-2").importance, by_id("old-2").urgency, by_id("old-2").priority), (0, 0, 0));

    store.replace_all(&[bad, both], &[] as &[Project]).unwrap();
    let tasks = store.list_tasks(&TaskQuery { status: Some("all".into()), ..Default::default() }).unwrap();
    let get = |id: &str| tasks.iter().find(|t| t.id == id).unwrap();
    assert_eq!((get("new-1").importance, get("new-1").urgency, get("new-1").priority), (4, 0, 4));
    assert_eq!((get("new-2").importance, get("new-2").urgency, get("new-2").priority), (1, 4, 4));
}

#[test]
fn legacy_sqlite_database_migrates_priority_into_both_axes_once() {
    let path = std::env::temp_dir().join(format!("todosuper-legacy-{}.db", uuid::Uuid::new_v4()));
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE tasks (
                id TEXT PRIMARY KEY, title TEXT NOT NULL, notes TEXT NOT NULL DEFAULT '',
                due TEXT, due_time TEXT, priority INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'open', project_id TEXT,
                tags TEXT NOT NULL DEFAULT '', repeat TEXT, estimate_min INTEGER,
                order_key REAL NOT NULL DEFAULT 0, created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL, completed_at TEXT, remind_before INTEGER,
                reminded INTEGER NOT NULL DEFAULT 0
            );
            INSERT INTO tasks (id,title,priority,created_at,updated_at) VALUES
                ('legacy-high','旧高优先级',4,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z'),
                ('legacy-none','旧无优先级',0,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');",
        )
        .unwrap();
    }

    {
        let store = Store::open(&path).unwrap();
        let high = store.get_task("legacy-high").unwrap();
        assert_eq!((high.importance, high.urgency, high.priority), (4, 4, 4));
        let none = store.get_task("legacy-none").unwrap();
        assert_eq!((none.importance, none.urgency, none.priority), (0, 0, 0));

        // User edits survive a restart: migration only fills NULL/negative
        // sentinel values and never re-derives axes from priority.
        store.update_task("legacy-high", &patch(json!({ "importance": 1, "urgency": 4 }))).unwrap();
    }
    {
        let store = Store::open(&path).unwrap();
        let high = store.get_task("legacy-high").unwrap();
        assert_eq!((high.importance, high.urgency, high.priority), (1, 4, 4));
    }
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{}", path.display(), suffix));
    }
}

#[test]
fn http_api_accepts_independent_axes_and_legacy_priority() {
    let api = Api { store: Arc::new(Store::open_in_memory().unwrap()), token: None };

    let (status, _, body) = api.dispatch(
        "POST",
        "/api/tasks",
        "",
        json!({ "title": "只写紧急", "urgency": 4 }).to_string().as_bytes(),
        None,
    );
    assert_eq!(status, 201);
    let created: Value = serde_json::from_str(&body).unwrap();
    assert_eq!((&created["importance"], &created["urgency"], &created["priority"]), (&json!(0), &json!(4), &json!(4)));
    let id = created["id"].as_str().unwrap().to_string();

    let (status, _, body) = api.dispatch(
        "PATCH",
        &format!("/api/tasks/{id}"),
        "",
        json!({ "importance": 3, "urgency": 1 }).to_string().as_bytes(),
        None,
    );
    assert_eq!(status, 200);
    let updated: Value = serde_json::from_str(&body).unwrap();
    assert_eq!((&updated["importance"], &updated["urgency"], &updated["priority"]), (&json!(3), &json!(1), &json!(3)));

    // Legacy-only HTTP client keeps working.
    let (status, _, body) = api.dispatch(
        "POST",
        "/api/tasks",
        "",
        json!({ "title": "旧客户端", "priority": 2 }).to_string().as_bytes(),
        None,
    );
    assert_eq!(status, 201);
    let legacy: Value = serde_json::from_str(&body).unwrap();
    assert_eq!((&legacy["importance"], &legacy["urgency"], &legacy["priority"]), (&json!(2), &json!(2), &json!(2)));

    let (status, _, body) = api.dispatch("GET", "/api/tasks", "status=all", b"", None);
    assert_eq!(status, 200);
    let listed: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(listed.as_array().unwrap().len(), 2);
}
