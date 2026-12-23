//! Domain model shared by every front-end.

use serde::{Deserialize, Serialize};

/// Where a task sits on the Eisenhower matrix, if it has been placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    None = 0,
    Low = 1,
    Medium = 2,
    High = 3,
    Urgent = 4,
}

impl Priority {
    pub fn as_i64(self) -> i64 {
        self as i64
    }

    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Priority::Low,
            2 => Priority::Medium,
            3 => Priority::High,
            4 => Priority::Urgent,
            _ => Priority::None,
        }
    }
}

/// Lifecycle of a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Open,
    Done,
    Cancelled,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Open => "open",
            Status::Done => "done",
            Status::Cancelled => "cancelled",
        }
    }

    pub fn from_str(v: &str) -> Self {
        match v {
            "done" => Status::Done,
            "cancelled" => Status::Cancelled,
            _ => Status::Open,
        }
    }
}

/// A single to-do item.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    /// `YYYY-MM-DD` local date, when the task has a due day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// `HH:MM` local time, optional even when `due` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due_time: Option<String>,
    /// Legacy single-axis priority. Kept for clients written before the two-axis
    /// model; always equals `importance.max(urgency)` on values read from the store.
    #[serde(default)]
    pub priority: i64,
    /// How much the task matters, 0–4. Independent from urgency.
    #[serde(default)]
    pub importance: i64,
    /// How soon the task must be handled, 0–4. Independent from importance.
    #[serde(default)]
    pub urgency: i64,
    #[serde(default)]
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    /// RRULE-ish simple recurrence: `daily` / `weekly` / `monthly` / `yearly`,
    /// optionally `every:N:days`. `None` means a one-off task.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<String>,
    /// Minutes estimated, used by the focus timer and the day plan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate_min: Option<i64>,
    /// Sort key inside a project; lower comes first.
    #[serde(default)]
    pub order_key: f64,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<String>,
    /// Reminder offset in minutes before `due`+`due_time`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remind_before: Option<i64>,
    /// Set once a reminder has fired so it does not fire twice.
    #[serde(default)]
    pub reminded: bool,
}

impl Task {
    pub fn is_done(&self) -> bool {
        self.status == "done"
    }

    pub fn is_open(&self) -> bool {
        self.status == "open"
    }
}

/// A project / list a task can belong to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub order_key: f64,
    pub created_at: String,
}

/// Aggregated counters used by the dashboard.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stats {
    pub open: i64,
    pub done_today: i64,
    pub overdue: i64,
    pub due_today: i64,
    pub focus_minutes_today: i64,
    pub streak_days: i64,
    /// Completion counts for the last 7 days, oldest first.
    pub week: Vec<DayCount>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DayCount {
    pub day: String,
    pub done: i64,
}

/// A pomodoro / focus session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FocusSession {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    #[serde(default)]
    pub minutes: i64,
    #[serde(default)]
    pub kind: String,
}

/// Patch payload for `PATCH /api/tasks/:id`; every field is optional.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TaskPatch {
    pub title: Option<String>,
    pub notes: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub due: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub due_time: Option<Option<String>>,
    pub priority: Option<i64>,
    pub importance: Option<i64>,
    pub urgency: Option<i64>,
    pub status: Option<String>,
    #[serde(default, deserialize_with = "double_option")]
    pub project_id: Option<Option<String>>,
    pub tags: Option<Vec<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub repeat: Option<Option<String>>,
    #[serde(default, deserialize_with = "double_option")]
    pub estimate_min: Option<Option<i64>>,
    pub order_key: Option<f64>,
    #[serde(default, deserialize_with = "double_option")]
    pub remind_before: Option<Option<i64>>,
}

/// Distinguishes "field absent" from "field explicitly null" so a PATCH can clear values.
fn double_option<'de, D, T>(de: D) -> std::result::Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

/// Query filter for listing tasks.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TaskQuery {
    /// `open` | `done` | `cancelled` | `all`
    pub status: Option<String>,
    pub project_id: Option<String>,
    pub tag: Option<String>,
    /// `YYYY-MM-DD`; tasks due on or before this day.
    pub due_before: Option<String>,
    pub due_on: Option<String>,
    /// Case-insensitive substring match on title + notes.
    pub q: Option<String>,
    pub include_overdue_only: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

impl TaskQuery {
    pub fn effective_status(&self) -> &str {
        match self.status.as_deref() {
            Some("done") => "done",
            Some("cancelled") => "cancelled",
            Some("all") => "all",
            _ => "open",
        }
    }
}
