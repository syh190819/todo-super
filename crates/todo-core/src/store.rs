//! SQLite persistence. One `tasks` row per task, one `projects` row per list,
//! plus focus sessions and a small key/value `meta` table.

use std::path::Path;
use std::sync::Mutex;

use chrono::{Datelike, Duration, Local, NaiveDate};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Row};

use crate::model::*;
use crate::{Error, Result};

const TASK_COLS: &str = "id, title, notes, due, due_time, priority, status, project_id, tags, \
                         repeat, estimate_min, order_key, created_at, updated_at, completed_at, \
                         remind_before, reminded, importance, urgency";

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    /// Open (and migrate) the database at `path`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| {
                Error::Io(std::io::Error::new(
                    e.kind(),
                    format!("无法创建数据目录 {}：{e}", dir.display()),
                ))
            })?;
        }
        let conn = Connection::open(path).map_err(|e| {
            Error::Io(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("无法打开数据库 {}：{e}", path.display()),
            ))
        })?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            r#"
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS tasks (
                id           TEXT PRIMARY KEY,
                title        TEXT NOT NULL,
                notes        TEXT NOT NULL DEFAULT '',
                due          TEXT,
                due_time     TEXT,
                priority     INTEGER NOT NULL DEFAULT 0,
                status       TEXT NOT NULL DEFAULT 'open',
                project_id   TEXT,
                tags         TEXT NOT NULL DEFAULT '',
                repeat       TEXT,
                estimate_min INTEGER,
                order_key    REAL NOT NULL DEFAULT 0,
                created_at   TEXT NOT NULL,
                updated_at   TEXT NOT NULL,
                completed_at TEXT,
                remind_before INTEGER,
                reminded     INTEGER NOT NULL DEFAULT 0,
                importance   INTEGER NOT NULL DEFAULT -1,
                urgency      INTEGER NOT NULL DEFAULT -1
            );
            CREATE INDEX IF NOT EXISTS idx_tasks_status_due ON tasks(status, due);
            CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id);

            CREATE TABLE IF NOT EXISTS projects (
                id         TEXT PRIMARY KEY,
                name       TEXT NOT NULL,
                color      TEXT NOT NULL DEFAULT '',
                icon       TEXT NOT NULL DEFAULT '',
                archived   INTEGER NOT NULL DEFAULT 0,
                order_key  REAL NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS focus_sessions (
                id         TEXT PRIMARY KEY,
                task_id    TEXT,
                started_at TEXT NOT NULL,
                ended_at   TEXT,
                minutes    INTEGER NOT NULL DEFAULT 0,
                kind       TEXT NOT NULL DEFAULT 'focus'
            );
            CREATE INDEX IF NOT EXISTS idx_focus_started ON focus_sessions(started_at);

            CREATE TABLE IF NOT EXISTS meta (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "#,
        )?;
        // Two-axis migration. Databases created before importance/urgency existed
        // mirror their legacy single priority into BOTH axes, preserving existing
        // intent; the legacy value keeps being written as max(importance, urgency).
        for col in ["importance", "urgency"] {
            let mut stmt = conn.prepare("PRAGMA table_info(tasks)")?;
            let exists = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .filter_map(|x| x.ok())
                .any(|name| name == col);
            if !exists {
                conn.execute(
                    &format!("ALTER TABLE tasks ADD COLUMN {col} INTEGER NOT NULL DEFAULT -1"),
                    [],
                )?;
            }
        }
        conn.execute("UPDATE tasks SET importance = priority WHERE importance < 0", [])?;
        conn.execute("UPDATE tasks SET urgency = priority WHERE urgency < 0", [])?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---------------------------------------------------------------- tasks

    pub fn create_task(&self, mut t: Task) -> Result<Task> {
        if t.title.trim().is_empty() {
            return Err(Error::BadRequest("任务标题不能为空".into()));
        }
        let now = now_string();
        if t.id.is_empty() {
            t.id = new_id();
        }
        t.created_at = now.clone();
        t.updated_at = now;
        if t.status.is_empty() {
            t.status = "open".into();
        }
        mirror_legacy_priority(&mut t);
        normalize_axes(&mut t);
        let conn = self.lock();
        conn.execute(
            "INSERT INTO tasks (id, title, notes, due, due_time, priority, status, project_id, tags, \
             repeat, estimate_min, order_key, created_at, updated_at, completed_at, remind_before, reminded, importance, urgency) \
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
            params![
                t.id,
                t.title.trim(),
                t.notes,
                t.due,
                t.due_time,
                t.priority,
                t.status,
                t.project_id,
                join_tags(&t.tags),
                t.repeat,
                t.estimate_min,
                t.order_key,
                t.created_at,
                t.updated_at,
                t.completed_at,
                t.remind_before,
                i64::from(t.reminded),
                t.importance,
                t.urgency,
            ],
        )?;
        Ok(t)
    }

    pub fn get_task(&self, id: &str) -> Result<Task> {
        let conn = self.lock();
        conn.query_row(
            &format!("SELECT {TASK_COLS} FROM tasks WHERE id = ?1"),
            params![id],
            row_to_task,
        )
        .optional()?
        .ok_or_else(|| Error::NotFound(format!("任务 {id} 不存在")))
    }

    pub fn update_task(&self, id: &str, patch: &TaskPatch) -> Result<Task> {
        let mut task = self.get_task(id)?;
        if let Some(v) = &patch.title {
            if v.trim().is_empty() {
                return Err(Error::BadRequest("任务标题不能为空".into()));
            }
            task.title = v.trim().to_string();
        }
        if let Some(v) = &patch.notes {
            task.notes = v.clone();
        }
        if let Some(v) = &patch.due {
            task.due = v.clone();
        }
        if let Some(v) = &patch.due_time {
            task.due_time = v.clone();
        }
        // Legacy `priority` patched alone sets both axes (old clients keep their
        // behaviour). New clients send importance and/or urgency independently.
        let axis_patch = patch.importance.is_some() || patch.urgency.is_some();
        if let Some(v) = patch.importance {
            task.importance = v.clamp(0, 4);
        } else if let Some(v) = patch.priority {
            if !axis_patch { task.importance = v.clamp(0, 4); }
        }
        if let Some(v) = patch.urgency {
            task.urgency = v.clamp(0, 4);
        } else if let Some(v) = patch.priority {
            if !axis_patch { task.urgency = v.clamp(0, 4); }
        }
        normalize_axes(&mut task);
        if let Some(v) = &patch.status {
            task.status = v.clone();
            task.completed_at = if v == "done" { Some(now_string()) } else { None };
        }
        if let Some(v) = &patch.project_id {
            task.project_id = v.clone();
        }
        if let Some(v) = &patch.tags {
            task.tags = v.clone();
        }
        if let Some(v) = &patch.repeat {
            task.repeat = v.clone();
        }
        if let Some(v) = patch.estimate_min {
            task.estimate_min = v;
        }
        if let Some(v) = patch.order_key {
            task.order_key = v;
        }
        if let Some(v) = &patch.remind_before {
            task.remind_before = *v;
            task.reminded = false;
        }
        task.updated_at = now_string();
        self.write_task(&task)?;
        Ok(task)
    }

    fn write_task(&self, t: &Task) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE tasks SET title=?2, notes=?3, due=?4, due_time=?5, priority=?6, status=?7, \
             project_id=?8, tags=?9, repeat=?10, estimate_min=?11, order_key=?12, updated_at=?13, \
             completed_at=?14, remind_before=?15, reminded=?16, importance=?17, urgency=?18 WHERE id=?1",
            params![
                t.id,
                t.title,
                t.notes,
                t.due,
                t.due_time,
                t.priority,
                t.status,
                t.project_id,
                join_tags(&t.tags),
                t.repeat,
                t.estimate_min,
                t.order_key,
                t.updated_at,
                t.completed_at,
                t.remind_before,
                i64::from(t.reminded),
                t.importance,
                t.urgency,
            ],
        )?;
        Ok(())
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Complete a task. A repeating task is closed *and* the next occurrence is
    /// created, so stats keep the history while the list stays actionable.
    pub fn complete_task(&self, id: &str) -> Result<CompleteOutcome> {
        let task = self.get_task(id)?;
        let now = now_string();
        let next = match &task.repeat {
            Some(rule) if !rule.trim().is_empty() => crate::recur::next_due(task.due.as_deref(), rule),
            _ => None,
        };

        {
            let conn = self.lock();
            conn.execute(
                "UPDATE tasks SET status='done', completed_at=?2, updated_at=?2 WHERE id=?1",
                params![id, now],
            )?;
        }
        let completed = self.get_task(id)?;

        let spawned = if let Some(next_due) = next {
            let mut clone = task.clone();
            clone.id = new_id();
            clone.status = "open".into();
            clone.completed_at = None;
            clone.reminded = false;
            clone.due = Some(next_due);
            clone.created_at = now_string();
            clone.updated_at = now_string();
            Some(self.create_task(clone)?)
        } else {
            None
        };
        Ok(CompleteOutcome { completed, spawned })
    }

    pub fn reopen_task(&self, id: &str) -> Result<Task> {
        {
            let conn = self.lock();
            conn.execute(
                "UPDATE tasks SET status='open', completed_at=NULL, updated_at=?2 WHERE id=?1",
                params![id, now_string()],
            )?;
        }
        self.get_task(id)
    }

    pub fn list_tasks(&self, q: &TaskQuery) -> Result<Vec<Task>> {
        let mut sql = format!("SELECT {TASK_COLS} FROM tasks WHERE 1=1");
        let mut args: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        match q.effective_status() {
            "all" => {}
            "done" => sql.push_str(" AND status='done'"),
            "cancelled" => sql.push_str(" AND status='cancelled'"),
            _ => sql.push_str(" AND status='open'"),
        }
        if let Some(p) = &q.project_id {
            if p == "inbox" {
                sql.push_str(" AND (project_id IS NULL OR project_id='')");
            } else {
                sql.push_str(" AND project_id = ?");
                args.push(Box::new(p.clone()));
            }
        }
        if let Some(tag) = &q.tag {
            sql.push_str(" AND (char(10) || tags || char(10)) LIKE ? ESCAPE '\\'");
            args.push(Box::new(format!("%\n{}\n%", escape_like(tag))));
        }
        if let Some(d) = &q.due_on {
            sql.push_str(" AND due = ?");
            args.push(Box::new(d.clone()));
        }
        if let Some(d) = &q.due_before {
            sql.push_str(" AND due IS NOT NULL AND due <= ?");
            args.push(Box::new(d.clone()));
        }
        if q.include_overdue_only.unwrap_or(false) {
            sql.push_str(" AND status='open' AND due IS NOT NULL AND due < ?");
            args.push(Box::new(today_string()));
        }
        if let Some(kw) = &q.q {
            if !kw.trim().is_empty() {
                sql.push_str(" AND (lower(title) LIKE ? ESCAPE '\\' OR lower(notes) LIKE ? ESCAPE '\\')");
                let pat = format!("%{}%", escape_like(&kw.to_lowercase()));
                args.push(Box::new(pat.clone()));
                args.push(Box::new(pat));
            }
        }
        sql.push_str(" ORDER BY (due IS NULL) ASC, due ASC, importance DESC, urgency DESC, order_key ASC, created_at ASC");
        if let Some(limit) = q.limit {
            sql.push_str(" LIMIT ?");
            args.push(Box::new(limit));
        }
        if let Some(off) = q.offset {
            if q.limit.is_none() {
                sql.push_str(" LIMIT -1");
            }
            sql.push_str(" OFFSET ?");
            args.push(Box::new(off));
        }

        let conn = self.lock();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args.iter().map(|b| b.as_ref())), row_to_task)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Tasks that are due soon and still need a reminder ping.
    pub fn due_reminders(&self, within_minutes: i64) -> Result<Vec<Task>> {
        let limit = Local::now().naive_local() + Duration::minutes(within_minutes);
        let conn = self.lock();
        let mut stmt = conn.prepare(&format!(
            "SELECT {TASK_COLS} FROM tasks
             WHERE status='open' AND reminded=0 AND due IS NOT NULL AND remind_before IS NOT NULL"
        ))?;
        let rows = stmt.query_map([], row_to_task)?;
        let mut out = Vec::new();
        for r in rows {
            let t = r?;
            if let Some(at) = due_datetime(&t) {
                let remind_at = at - Duration::minutes(t.remind_before.unwrap_or(0));
                if remind_at <= limit {
                    out.push(t);
                }
            }
        }
        Ok(out)
    }

    pub fn mark_reminded(&self, id: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute("UPDATE tasks SET reminded=1 WHERE id=?1", params![id])?;
        Ok(())
    }

    /// Move a task to another project and append it to the end of that list.
    pub fn move_task(&self, id: &str, project_id: Option<&str>) -> Result<Task> {
        let max: Option<f64> = {
            let conn = self.lock();
            conn.query_row(
                "SELECT MAX(order_key) FROM tasks WHERE project_id IS ?1",
                params![project_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten()
        };
        let patch = TaskPatch {
            project_id: Some(project_id.map(|s| s.to_string())),
            order_key: Some(max.unwrap_or(0.0) + 1024.0),
            ..Default::default()
        };
        self.update_task(id, &patch)
    }

    /// Persist an explicit ordering (ids in display order).
    pub fn reorder(&self, ids: &[String]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        for (i, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE tasks SET order_key=?2 WHERE id=?1",
                params![id, (i as f64 + 1.0) * 1024.0],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // ------------------------------------------------------------- projects

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let conn = self.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, color, icon, archived, order_key, created_at FROM projects \
             ORDER BY order_key ASC, created_at ASC",
        )?;
        let rows = stmt.query_map([], row_to_project)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn create_project(&self, name: &str, color: &str, icon: &str) -> Result<Project> {
        if name.trim().is_empty() {
            return Err(Error::BadRequest("清单名称不能为空".into()));
        }
        let max: f64 = {
            let conn = self.lock();
            conn.query_row("SELECT COALESCE(MAX(order_key), 0) FROM projects", [], |r| r.get(0))?
        };
        let p = Project {
            id: new_id(),
            name: name.trim().to_string(),
            color: color.to_string(),
            icon: icon.to_string(),
            archived: false,
            order_key: max + 1024.0,
            created_at: now_string(),
        };
        let conn = self.lock();
        conn.execute(
            "INSERT INTO projects (id, name, color, icon, archived, order_key, created_at) \
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![p.id, p.name, p.color, p.icon, i64::from(p.archived), p.order_key, p.created_at],
        )?;
        Ok(p)
    }

    pub fn update_project(&self, p: &Project) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE projects SET name=?2, color=?3, icon=?4, archived=?5, order_key=?6 WHERE id=?1",
            params![p.id, p.name, p.color, p.icon, i64::from(p.archived), p.order_key],
        )?;
        Ok(())
    }

    pub fn delete_project(&self, id: &str) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute("UPDATE tasks SET project_id=NULL WHERE project_id=?1", params![id])?;
        tx.execute("DELETE FROM projects WHERE id=?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    // --------------------------------------------------------------- focus

    pub fn start_focus(&self, task_id: Option<&str>, kind: &str) -> Result<FocusSession> {
        let s = FocusSession {
            id: new_id(),
            task_id: task_id.map(|s| s.to_string()),
            started_at: now_string(),
            ended_at: None,
            minutes: 0,
            kind: kind.to_string(),
        };
        let conn = self.lock();
        conn.execute(
            "INSERT INTO focus_sessions (id, task_id, started_at, ended_at, minutes, kind) \
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![s.id, s.task_id, s.started_at, s.ended_at, s.minutes, s.kind],
        )?;
        Ok(s)
    }

    pub fn end_focus(&self, id: &str, minutes: i64) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "UPDATE focus_sessions SET ended_at=?2, minutes=?3 WHERE id=?1",
            params![id, now_string(), minutes.max(0)],
        )?;
        Ok(())
    }

    /// Stop the newest running focus session for `task_id` and compute the
    /// elapsed minutes; returns the updated session.
    pub fn stop_focus_for_task(&self, task_id: &str) -> Result<FocusSession> {
        let (id, started, minutes): (String, String, i64) = {
            let conn = self.lock();
            conn.query_row(
                "SELECT id, started_at, minutes FROM focus_sessions \
                 WHERE task_id=?1 AND ended_at IS NULL ORDER BY started_at DESC LIMIT 1",
                params![task_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?
        };
        let elapsed = chrono::NaiveDateTime::parse_from_str(&started, "%Y-%m-%dT%H:%M:%S")
            .ok()
            .map(|s| {
                let now = Local::now().naive_local();
                (now - s).num_minutes().max(0)
            })
            .unwrap_or(minutes);
        let minutes = if minutes > 0 { minutes } else { elapsed };
        self.end_focus(&id, minutes)?;
        let conn = self.lock();
        let s = conn.query_row(
            "SELECT id, task_id, started_at, ended_at, minutes, kind FROM focus_sessions WHERE id=?1",
            params![id],
            |r| {
                Ok(FocusSession {
                    id: r.get(0)?,
                    task_id: r.get(1)?,
                    started_at: r.get(2)?,
                    ended_at: r.get(3)?,
                    minutes: r.get(4)?,
                    kind: r.get(5)?,
                })
            },
        )?;
        Ok(s)
    }

    // --------------------------------------------------------------- stats

    pub fn stats(&self) -> Result<Stats> {
        let today = today_string();
        let conn = self.lock();
        let open: i64 = conn.query_row("SELECT COUNT(*) FROM tasks WHERE status='open'", [], |r| r.get(0))?;
        let overdue: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE status='open' AND due IS NOT NULL AND due < ?1",
            params![today],
            |r| r.get(0),
        )?;
        let due_today: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE status='open' AND due = ?1",
            params![today],
            |r| r.get(0),
        )?;
        let done_today: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE status='done' AND substr(completed_at,1,10) = ?1",
            params![today],
            |r| r.get(0),
        )?;
        let focus_minutes_today: i64 = conn.query_row(
            "SELECT COALESCE(SUM(minutes),0) FROM focus_sessions WHERE substr(started_at,1,10) = ?1",
            params![today],
            |r| r.get(0),
        )?;

        let mut week = Vec::new();
        for i in (0..7).rev() {
            let day = (Local::now().date_naive() - Duration::days(i))
                .format("%Y-%m-%d")
                .to_string();
            let done: i64 = conn.query_row(
                "SELECT COUNT(*) FROM tasks WHERE status='done' AND substr(completed_at,1,10)=?1",
                params![day],
                |r| r.get(0),
            )?;
            week.push(DayCount { day, done });
        }

        // Streak: consecutive days with at least one completion, counting back
        // from today (a still-empty today does not break yesterday's streak).
        let mut streak_days = 0i64;
        let mut cursor = Local::now().date_naive();
        loop {
            let d = cursor.format("%Y-%m-%d").to_string();
            let done: i64 = conn.query_row(
                "SELECT COUNT(*) FROM tasks WHERE status='done' AND substr(completed_at,1,10)=?1",
                params![d],
                |r| r.get(0),
            )?;
            if done > 0 {
                streak_days += 1;
                cursor -= Duration::days(1);
            } else if cursor == Local::now().date_naive() {
                cursor -= Duration::days(1);
            } else {
                break;
            }
            if streak_days > 3650 {
                break;
            }
        }

        Ok(Stats {
            open,
            done_today,
            overdue,
            due_today,
            focus_minutes_today,
            streak_days,
            week,
        })
    }

    // ---------------------------------------------------------------- meta

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        let conn = self.lock();
        conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2) \
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        let conn = self.lock();
        Ok(conn
            .query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0))
            .optional()?)
    }

    /// Write a consistent snapshot of the database to `path` (VACUUM INTO).
    pub fn backup_to(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let path_str = path.to_string_lossy().to_string();
        let conn = self.lock();
        let _ = std::fs::remove_file(path);
        conn.execute("VACUUM INTO ?1", params![path_str])?;
        Ok(())
    }

    /// Every task, for export.
    pub fn all_tasks(&self) -> Result<Vec<Task>> {
        self.list_tasks(&TaskQuery {
            status: Some("all".into()),
            limit: None,
            ..Default::default()
        })
    }

    /// Replace the whole database from an import payload.
    pub fn replace_all(&self, tasks: &[Task], projects: &[Project]) -> Result<()> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM tasks", [])?;
        tx.execute("DELETE FROM projects", [])?;
        for p in projects {
            tx.execute(
                "INSERT INTO projects (id, name, color, icon, archived, order_key, created_at) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![p.id, p.name, p.color, p.icon, i64::from(p.archived), p.order_key, p.created_at],
            )?;
        }
        for t in tasks {
            // Old JSON backups only contain `priority`. Mirror it into both
            // axes before normalising so importing them does not lose the value.
            let mut t = t.clone();
            mirror_legacy_priority(&mut t);
            normalize_axes(&mut t);
            tx.execute(
                "INSERT INTO tasks (id, title, notes, due, due_time, priority, status, project_id, tags, \
                 repeat, estimate_min, order_key, created_at, updated_at, completed_at, remind_before, reminded, importance, urgency) \
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
                params![
                    t.id, t.title, t.notes, t.due, t.due_time, t.priority, t.status, t.project_id,
                    join_tags(&t.tags), t.repeat, t.estimate_min, t.order_key, t.created_at,
                    t.updated_at, t.completed_at, t.remind_before, i64::from(t.reminded),
                    t.importance, t.urgency,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct CompleteOutcome {
    pub completed: Task,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawned: Option<Task>,
}

use serde::Serialize;

fn row_to_task(r: &Row<'_>) -> rusqlite::Result<Task> {
    let mut t = Task {
        id: r.get(0)?,
        title: r.get(1)?,
        notes: r.get(2)?,
        due: r.get(3)?,
        due_time: r.get(4)?,
        priority: r.get(5)?,
        status: r.get(6)?,
        project_id: r.get(7)?,
        tags: split_tags(&r.get::<_, String>(8)?),
        repeat: r.get(9)?,
        estimate_min: r.get(10)?,
        order_key: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
        completed_at: r.get(14)?,
        remind_before: r.get(15)?,
        reminded: r.get::<_, i64>(16)? != 0,
        importance: r.get(17)?,
        urgency: r.get(18)?,
    };
    normalize_axes(&mut t);
    Ok(t)
}

/// Keep the two axes inside 0–4 and the legacy priority as their maximum.
fn normalize_axes(t: &mut Task) {
    t.importance = t.importance.clamp(0, 4);
    t.urgency = t.urgency.clamp(0, 4);
    t.priority = t.importance.max(t.urgency);
}

/// Tasks built by old code or deserialized from an old backup carry only
/// `priority`; both axis fields default to zero. In that one case mirror it.
/// An explicit pair of zeros from a new client is left untouched.
fn mirror_legacy_priority(t: &mut Task) {
    if t.importance == 0 && t.urgency == 0 && t.priority > 0 {
        let v = t.priority.clamp(0, 4);
        t.importance = v;
        t.urgency = v;
    }
}

fn row_to_project(r: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        color: r.get(2)?,
        icon: r.get(3)?,
        archived: r.get::<_, i64>(4)? != 0,
        order_key: r.get(5)?,
        created_at: r.get(6)?,
    })
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..12].to_string()
}

pub fn now_string() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn today_string() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

/// Combine `due` + `due_time` into a comparable local datetime.
pub fn due_datetime(t: &Task) -> Option<chrono::NaiveDateTime> {
    let d = t.due.as_deref()?;
    let date = NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()?;
    let time = t
        .due_time
        .as_deref()
        .and_then(|s| chrono::NaiveTime::parse_from_str(s, "%H:%M").ok())
        .unwrap_or_else(|| chrono::NaiveTime::from_hms_opt(9, 0, 0).unwrap());
    Some(date.and_time(time))
}

fn join_tags(tags: &[String]) -> String {
    let mut seen = Vec::new();
    for t in tags {
        let t = t.trim().trim_start_matches('#').to_string();
        if !t.is_empty() && !seen.contains(&t) {
            seen.push(t);
        }
    }
    seen.join("\n")
}

fn split_tags(s: &str) -> Vec<String> {
    s.split('\n')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// Local date for "today", used in tests.
pub fn today_naive() -> NaiveDate {
    Local::now().date_naive()
}

#[allow(dead_code)]
fn weekday_name(d: NaiveDate) -> &'static str {
    match d.weekday() {
        chrono::Weekday::Mon => "周一",
        chrono::Weekday::Tue => "周二",
        chrono::Weekday::Wed => "周三",
        chrono::Weekday::Thu => "周四",
        chrono::Weekday::Fri => "周五",
        chrono::Weekday::Sat => "周六",
        chrono::Weekday::Sun => "周日",
    }
}
