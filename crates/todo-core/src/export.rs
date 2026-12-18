//! Export / import formats: JSON (lossless round-trip), Markdown, CSV, iCalendar.

use crate::model::{Project, Task};

pub fn to_json(tasks: &[Task], projects: &[Project]) -> crate::Result<String> {
    #[derive(serde::Serialize)]
    struct Bundle<'a> {
        version: u32,
        exported_at: String,
        projects: &'a [Project],
        tasks: &'a [Task],
    }
    let bundle = Bundle {
        version: 1,
        exported_at: crate::store::now_string(),
        projects,
        tasks,
    };
    Ok(serde_json::to_string_pretty(&bundle)?)
}

pub fn to_markdown(tasks: &[Task], projects: &[Project]) -> crate::Result<String> {
    use std::collections::BTreeMap;
    use std::fmt::Write;

    let mut out = String::new();
    let _ = writeln!(out, "# Todo 导出\n");
    let _ = writeln!(out, "导出时间：{}\n", crate::store::now_string());

    // Group by project
    let mut by_project: BTreeMap<Option<&str>, Vec<&Task>> = BTreeMap::new();
    for t in tasks {
        if t.status == "done" {
            continue;
        }
        by_project.entry(t.project_id.as_deref()).or_default().push(t);
    }

    let project_name = |pid: Option<&str>| -> String {
        pid.and_then(|p| projects.iter().find(|x| x.id == p))
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "收件箱".to_string())
    };

    for (pid, list) in &by_project {
        let _ = writeln!(out, "## {}\n", project_name(*pid));
        for t in list {
            let _ = writeln!(out, "- [ ] {}", t.title);
            if let Some(due) = &t.due {
                let time = t.due_time.as_deref().unwrap_or("");
                if time.is_empty() {
                    let _ = writeln!(out, "  - 截止：{due}");
                } else {
                    let _ = writeln!(out, "  - 截止：{due} {time}");
                }
            }
            if t.priority != 0 {
                let _ = writeln!(out, "  - 优先级：{}", priority_cn(t.priority));
            }
            if !t.tags.is_empty() {
                let _ = writeln!(out, "  - 标签：{}", t.tags.join(", "));
            }
            if let Some(r) = &t.repeat {
                let _ = writeln!(out, "  - 重复：{}", crate::recur::describe(r));
            }
            if !t.notes.trim().is_empty() {
                let _ = writeln!(out, "  - 备注：{}", t.notes.replace('\n', "\n    "));
            }
        }
        let _ = writeln!(out);
    }

    let done: Vec<&Task> = tasks.iter().filter(|t| t.status == "done").collect();
    if !done.is_empty() {
        let _ = writeln!(out, "## 已完成\n");
        for t in done {
            let _ = writeln!(out, "- [x] {}", t.title);
        }
        let _ = writeln!(out);
    }
    Ok(out)
}

pub fn to_csv(tasks: &[Task]) -> crate::Result<String> {
    use std::fmt::Write;
    let mut out = String::new();
    out.push_str("id,title,status,priority,due,due_time,project_id,tags,repeat,estimate_min,notes,created_at,completed_at\n");
    for t in tasks {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{}",
            t.id,
            csv_escape(&t.title),
            if t.status == "done" { "done" } else { "open" },
            t.priority as i64,
            t.due.as_deref().unwrap_or(""),
            t.due_time.as_deref().unwrap_or(""),
            t.project_id.as_deref().unwrap_or(""),
            csv_escape(&t.tags.join("|")),
            t.repeat.as_deref().unwrap_or(""),
            t.estimate_min.map(|m| m.to_string()).unwrap_or_default(),
            csv_escape(&t.notes),
            t.created_at,
            t.completed_at.as_deref().unwrap_or(""),
        );
    }
    Ok(out)
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Emit RFC 5545 VEVENTs for tasks that have a due date (all-day events).
pub fn to_ics(tasks: &[Task]) -> crate::Result<String> {
    use std::fmt::Write;
    let mut out = String::new();
    let _ = writeln!(out, "BEGIN:VCALENDAR");
    let _ = writeln!(out, "VERSION:2.0");
    let _ = writeln!(out, "PRODID:-//todo-super//ZH");
    let _ = writeln!(out, "CALSCALE:GREGORIAN");
    let stamp = chrono::Local::now().format("%Y%m%dT%H%M%SZ").to_string();
    for t in tasks.iter().filter(|t| t.due.is_some() && t.status == "open") {
        let due = t.due.as_deref().unwrap_or_default().replace('-', "");
        if due.len() != 8 {
            continue;
        }
        let _ = writeln!(out, "BEGIN:VEVENT");
        let _ = writeln!(out, "UID:{}@todo-super", t.id);
        let _ = writeln!(out, "DTSTAMP:{stamp}");
        let _ = writeln!(out, "DTSTART;VALUE=DATE:{due}");
        let _ = writeln!(out, "SUMMARY:{}", ics_escape(&t.title));
        if !t.notes.trim().is_empty() {
            let _ = writeln!(out, "DESCRIPTION:{}", ics_escape(&t.notes));
        }
        if !t.tags.is_empty() {
            let _ = writeln!(out, "CATEGORIES:{}", ics_escape(&t.tags.join(",")));
        }
        if t.priority >= 3 {
            let _ = writeln!(out, "PRIORITY:{}", (5 - t.priority as i64).max(1));
        }
        let _ = writeln!(out, "END:VEVENT");
    }
    let _ = writeln!(out, "END:VCALENDAR");
    Ok(out)
}

fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

fn priority_cn(p: i64) -> &'static str {
    match p {
        1 => "低",
        2 => "中",
        3 => "高",
        4 => "紧急",
        _ => "无",
    }
}
