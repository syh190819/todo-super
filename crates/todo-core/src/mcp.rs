//! Model Context Protocol (MCP) adapter for TodoSuper.
//!
//! This module is transport-agnostic: [`handle_line`] serves newline-delimited
//! JSON-RPC over stdio, [`handle_http_body`] serves a stateless Streamable HTTP
//! endpoint, and both call the same [`dispatch_tool`]. The eleven tools mirror
//! the uTools plugin's agent tools, so the desktop app exposes the same data
//! and rules to any MCP client without going through uTools.

use crate::{nl, Store, Task, TaskPatch, TaskQuery};
use chrono::{Local, NaiveDate, NaiveTime};
use serde_json::{json, Map, Value};

pub const SERVER_NAME: &str = "todosuper-mcp";
pub const SERVER_TITLE: &str = "TodoSuper";
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Newest protocol revision implemented here. Older clients are negotiated down.
pub const LATEST_PROTOCOL: &str = "2025-06-18";
const SUPPORTED_PROTOCOLS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "TodoSuper 是用户本机的待办清单（任务、清单/项目、标签、截止日期、优先级 0-4、重复规则、预计用时、提醒）。\
数据只保存在本机 TodoSuper 数据库中，与桌面应用和 uTools 插件共用。\
首次使用先调用 todo_list 或 todo_projects 查看现状；新增前可用 todo_search 去重；\
改任务前先用 todo_get 看到当前值；用户只要求记录时不要擅自完成任务或删除。\
todo_add 用自然语言快速添加（如“明天15:00交报告 !高 #工作 +工作 @2h”）；结构化写入用 todo_create / todo_update。";

pub const TOOL_NAMES: &[&str] = &[
    "todo_list",
    "todo_search",
    "todo_get",
    "todo_create",
    "todo_add",
    "todo_update",
    "todo_complete",
    "todo_reopen",
    "todo_delete",
    "todo_stats",
    "todo_projects",
];

type ToolResult<T> = std::result::Result<T, String>;
type RpcResult<T> = std::result::Result<T, (i64, String)>;

pub fn tool_names() -> Vec<&'static str> {
    TOOL_NAMES.to_vec()
}

fn string_prop(desc: &str) -> Value {
    json!({ "type": "string", "description": desc })
}

/// MCP `tools/list` payload. Descriptions are intentionally prescriptive so
/// agents pick the right tool and pass dates in the format the store expects.
pub fn tool_definitions() -> Vec<Value> {
    let id = string_prop("任务 id（todo_list / todo_search / todo_create 等返回的 id）");
    let status = json!({
        "type": "string", "enum": ["open", "done", "cancelled", "all"],
        "description": "状态：open 未完成（默认）、done 已完成、cancelled 已取消、all 全部"
    });
    let limit = |d: &str| json!({ "type": "integer", "minimum": 1, "description": d });

    vec![
        json!({
            "name": "todo_list",
            "description": "列出任务，默认只返回未完成（open），按到期日/优先级排序。可按状态、清单、标签、到期日过滤；overdue=true 只看已逾期。limit 默认 100（1-500），offset 默认 0。返回 {count, tasks}。任务很多时用 todo_search。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "status": status,
                    "project_id": string_prop("清单/项目 id；填 inbox 表示未归属任何清单的任务"),
                    "tag": string_prop("按标签精确过滤（不带 #）"),
                    "due_on": string_prop("只看这一天到期的任务，YYYY-MM-DD"),
                    "due_before": string_prop("只看这一天及之前到期的任务，YYYY-MM-DD"),
                    "query": string_prop("标题/备注关键词（服务器端不区分大小写包含）；也可改用 todo_search"),
                    "overdue": { "type": "boolean", "description": "true = 只看未完成且已逾期的任务" },
                    "limit": limit("最多返回条数，默认 100，范围 1-500"),
                    "offset": { "type": "integer", "minimum": 0, "description": "跳过前 N 条，默认 0" }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_search",
            "description": "按关键词搜索任务的标题和备注（不区分大小写的包含匹配）。默认搜索全部状态（open/done/cancelled），按相关性无关的默认顺序返回 {count, tasks}；limit 默认 30（1-200）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": string_prop("搜索关键词，必填且不能为空"),
                    "status": status,
                    "limit": limit("最多返回条数，默认 30，范围 1-200")
                },
                "required": ["query"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_get",
            "description": "按 id 读取一个任务的完整当前值（含备注、标签、重复规则、提醒等）。修改或完成前可先调用以确认。返回任务对象；不存在时报错。",
            "inputSchema": {
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_create",
            "description": "结构化创建任务。title 必填；due 用 YYYY-MM-DD，due_time 用 HH:MM（24 小时制，需配合 due）。重要程度 importance 与紧急程度 urgency 是两条独立的 0-4 轴（0=未评估/不紧急，1=低/可缓，2=中/稍急，3=高/紧急，4=核心/立即），按真实含义分别填写；priority 是兼容旧客户端的单轴字段，仅当未提供 importance/urgency 时生效（两轴都设为该值）。tags 为字符串数组；project_id 必须是已有清单 id；repeat 支持 daily/weekly/monthly/yearly/weekdays 或 every:N:days|weeks|months|years；estimate_min 为正整数分钟。当 due 与 due_time 都给出且未指定 remind_before 时，默认提前 0 分钟提醒。返回 {task}。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "title": string_prop("任务标题，不能为空"),
                    "notes": string_prop("备注/详细说明，默认空字符串"),
                    "due": { "type": ["string", "null"], "description": "截止日期 YYYY-MM-DD，可省略或 null" },
                    "due_time": { "type": ["string", "null"], "description": "截止时间 HH:MM（24 小时制），可省略或 null" },
                    "priority": { "type": "integer", "minimum": 0, "maximum": 4, "description": "优先级 0-4，默认 0" },
                    "importance": { "type": "integer", "minimum": 0, "maximum": 4, "description": "重要程度：0 未评估、1 低、2 中、3 高、4 核心；与紧急程度独立" },
                    "urgency": { "type": "integer", "minimum": 0, "maximum": 4, "description": "紧急程度：0 不紧急、1 可缓、2 稍急、3 紧急、4 立即；与重要程度独立" },
                    "project_id": { "type": ["string", "null"], "description": "已有清单 id，或 null 表示收件箱" },
                    "tags": { "type": "array", "items": { "type": "string" }, "description": "标签数组，不带 #" },
                    "repeat": { "type": ["string", "null"], "description": "重复规则：daily/weekly/monthly/yearly/weekdays/every:N:days|weeks|months|years" },
                    "estimate_min": { "type": ["integer", "null"], "minimum": 1, "description": "预计用时（分钟），正整数" },
                    "remind_before": { "type": ["integer", "null"], "minimum": 0, "description": "提前多少分钟提醒；null 表示不提醒；省略且给了日期+时间则默认 0" }
                },
                "required": ["title"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_add",
            "description": "用一句自然语言快速添加任务，复用 TodoSuper 的解析规则：明天/今天/后天/周X、上午/下午/晚上+时间；重要性用 ?高/?中/?低/?核心 或 ?/??/???；紧急度用 !急/!高/!中/!低 或 !/!!/!!!；#标签、+清单名（不存在则自动创建）、@30m/@2h 预计用时、每天/每周/每月/重复规则等。两条轴互相独立，例如“?高 !低”表示重要但不急，“?低 !!!”表示不重要但立刻处理。返回 {task, parsed}。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "raw": string_prop("要解析的一整句自然语言，例如“明天15:00交报告 ?高 !!! #工作 +工作 @2h”")
                },
                "required": ["raw"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_update",
            "description": "按 id 修改任务的部分字段；至少要提供一个除 id 外的字段。importance（重要程度）与 urgency（紧急程度）各自独立 0-4，可以只改其中一条；priority 是旧单轴字段，仅在本次未传 importance/urgency 时把两轴同时设为该值。title 不能为空；status 可改为 open/done/cancelled；notes 传 null 或 \"\" 清空；tags 传 null 或 [] 清空；due、due_time、project_id、repeat、estimate_min、remind_before 传 null 表示清除；这些轴不能为 null。返回更新后的 {task}。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": id,
                    "title": string_prop("新的标题，不能为空"),
                    "notes": { "type": ["string", "null"], "description": "新的备注；null 或空字符串清空" },
                    "due": { "type": ["string", "null"], "description": "新的截止日期 YYYY-MM-DD；null 清除" },
                    "due_time": { "type": ["string", "null"], "description": "新的截止时间 HH:MM；null 清除" },
                    "priority": { "type": "integer", "minimum": 0, "maximum": 4, "description": "优先级 0-4；不能为 null" },
                    "importance": { "type": "integer", "minimum": 0, "maximum": 4, "description": "重要程度 0-4；与紧急程度独立，不能为 null" },
                    "urgency": { "type": "integer", "minimum": 0, "maximum": 4, "description": "紧急程度 0-4；与重要程度独立，不能为 null" },
                    "status": { "type": "string", "enum": ["open", "done", "cancelled"], "description": "状态；不能为 null" },
                    "project_id": { "type": ["string", "null"], "description": "已有清单 id；null 移到收件箱" },
                    "tags": { "type": ["array", "null"], "items": { "type": "string" }, "description": "新的标签数组；null 或 [] 清空" },
                    "repeat": { "type": ["string", "null"], "description": "新的重复规则；null 清除" },
                    "estimate_min": { "type": ["integer", "null"], "minimum": 1, "description": "预计分钟数；null 清除" },
                    "remind_before": { "type": ["integer", "null"], "minimum": 0, "description": "提前提醒分钟数；null 清除提醒" }
                },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_complete",
            "description": "把任务标记为完成。若任务是重复任务，会自动生成下一期（spawned）。返回 {completed, spawned?}。对已完成任务重复调用是幂等的，但不会重复生成下一期（由核心存储保证）。",
            "inputSchema": {
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_reopen",
            "description": "把已完成或已取消的任务重新打开为 open，并清除完成时间。返回 {task}。",
            "inputSchema": {
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_delete",
            "description": "按 id 永久删除任务。仅在用户明确要求删除时调用。任务不存在时报错。返回 {ok, id}。",
            "inputSchema": {
                "type": "object",
                "properties": { "id": id },
                "required": ["id"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "todo_stats",
            "description": "读取待办统计快照：未完成数 open、今日完成 done_today、已逾期 overdue、今日到期 due_today、今日专注分钟 focus_minutes_today、连续完成天数 streak_days、最近 7 天每日完成数 week（旧到新）。",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "todo_projects",
            "description": "列出全部清单/项目（含收件箱之外的命名清单的 id、name、color、icon 等）。创建或移动任务需要 project_id 时先调用它。返回清单数组。",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
    ]
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn ok_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn pick_task(t: &Task) -> Value {
    json!({
        "id": t.id,
        "title": t.title,
        "notes": t.notes,
        "due": t.due,
        "due_time": t.due_time,
        "priority": t.priority,
        "importance": t.importance,
        "urgency": t.urgency,
        "status": t.status,
        "project_id": t.project_id,
        "tags": t.tags,
        "repeat": t.repeat,
        "estimate_min": t.estimate_min,
        "remind_before": t.remind_before,
        "reminded": t.reminded,
        "completed_at": t.completed_at,
    })
}

fn tool_ok(data: Value) -> Value {
    let envelope = json!({ "ok": true, "data": data });
    json!({
        "content": [{ "type": "text", "text": envelope.to_string() }],
        "structuredContent": envelope,
        "isError": false
    })
}

fn tool_err(message: &str) -> Value {
    let envelope = json!({ "ok": false, "error": message });
    json!({
        "content": [{ "type": "text", "text": format!("TodoSuper 错误：{message}") }],
        "structuredContent": envelope,
        "isError": true
    })
}

// ---------------------------------------------------------------------------
// Tool argument parsing
// ---------------------------------------------------------------------------

fn req_string(args: &Map<String, Value>, key: &str, label: &str) -> ToolResult<String> {
    match args.get(key) {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        Some(Value::String(_)) => Err(format!("{label}不能为空")),
        Some(_) => Err(format!("{label}必须是字符串")),
        None => Err(format!("缺少必填参数 {key}（{label}）")),
    }
}

/// Trimmed string or `None`; absent, `null` and blank all mean "not provided".
fn opt_trim(args: &Map<String, Value>, key: &str) -> ToolResult<Option<String>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim();
            Ok(if t.is_empty() { None } else { Some(t.to_string()) })
        }
        Some(_) => Err(format!("{key} 必须是字符串")),
    }
}

fn parse_date(value: &str) -> ToolResult<String> {
    let s = value.trim();
    let d = NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|_| format!("日期格式无效：{s:?}，应为 YYYY-MM-DD（例如 2026-12-31）"))?;
    if d.format("%Y-%m-%d").to_string() != s {
        return Err(format!("日期格式无效：{s:?}，应为 YYYY-MM-DD"));
    }
    Ok(s.to_string())
}

fn parse_time(value: &str) -> ToolResult<String> {
    let s = value.trim();
    let t = NaiveTime::parse_from_str(s, "%H:%M")
        .map_err(|_| format!("时间格式无效：{s:?}，应为 24 小时制 HH:MM（例如 09:30 或 21:05）"))?;
    if t.format("%H:%M").to_string() != s {
        return Err(format!("时间格式无效：{s:?}，应为 24 小时制 HH:MM"));
    }
    Ok(s.to_string())
}

fn parse_repeat(value: &str) -> ToolResult<String> {
    let s = value.trim().to_lowercase();
    let simple = matches!(s.as_str(), "daily" | "weekly" | "monthly" | "yearly" | "weekdays");
    let custom = s.strip_prefix("every:").map(|rest| {
        let mut parts = rest.split(':');
        let n = parts.next().and_then(|x| x.parse::<i64>().ok());
        let unit = parts.next();
        let extra = parts.next();
        matches!(n, Some(v) if v >= 1)
            && extra.is_none()
            && matches!(unit, Some("days" | "day" | "weeks" | "week" | "months" | "month" | "years" | "year"))
    }).unwrap_or(false);
    if simple || custom {
        Ok(s)
    } else {
        Err(format!(
            "repeat 规则无效：{}；支持 daily/weekly/monthly/yearly/weekdays 或 every:N:days|weeks|months|years（N 为正整数）",
            value.trim()
        ))
    }
}

fn parse_priority(value: &Value) -> ToolResult<i64> {
    parse_axis("priority", value)
}

fn parse_axis(name: &str, value: &Value) -> ToolResult<i64> {
    match value.as_i64() {
        Some(p) if (0..=4).contains(&p) => Ok(p),
        _ => Err(format!("{name} 必须是 0-4 的整数")),
    }
}

fn axes_from_args(args: &Map<String, Value>) -> ToolResult<(i64, i64)> {
    let legacy = match args.get("priority") {
        None | Some(Value::Null) => None,
        Some(v) => Some(parse_priority(v)?),
    };
    let importance = match args.get("importance") {
        None => None,
        Some(Value::Null) => return Err("importance 不能为 null".into()),
        Some(v) => Some(parse_axis("importance", v)?),
    };
    let urgency = match args.get("urgency") {
        None => None,
        Some(Value::Null) => return Err("urgency 不能为 null".into()),
        Some(v) => Some(parse_axis("urgency", v)?),
    };
    let any_axis = importance.is_some() || urgency.is_some();
    let p = legacy.unwrap_or(0);
    let i = importance.unwrap_or(if any_axis { 0 } else { p }).clamp(0, 4);
    let u = urgency.unwrap_or(if any_axis { 0 } else { p }).clamp(0, 4);
    Ok((i, u))
}

fn parse_estimate(value: &Value) -> ToolResult<i64> {
    match value.as_i64() {
        Some(v) if v >= 1 => Ok(v),
        _ => Err("estimate_min 必须是正整数（分钟）".to_string()),
    }
}

fn parse_remind(value: &Value) -> ToolResult<i64> {
    match value.as_i64() {
        Some(v) if v >= 0 => Ok(v),
        _ => Err("remind_before 必须是非负整数（提前的分钟数，0 表示准点提醒）".to_string()),
    }
}

fn parse_tags_value(value: &Value) -> ToolResult<Vec<String>> {
    let arr = value.as_array().ok_or_else(|| "tags 必须是字符串数组".to_string())?;
    let mut out = Vec::with_capacity(arr.len());
    for (i, item) in arr.iter().enumerate() {
        let s = item.as_str().ok_or_else(|| format!("tags[{i}] 必须是字符串"))?;
        let t = s.trim().trim_start_matches('#').trim();
        if !t.is_empty() {
            out.push(t.to_string());
        }
    }
    Ok(out)
}

fn validate_project(store: &Store, id: &str) -> ToolResult<()> {
    let exists = store
        .list_projects()
        .map_err(|e| e.to_string())?
        .iter()
        .any(|p| p.id == id);
    if exists {
        Ok(())
    } else {
        Err(format!("清单不存在：{id}；请先调用 todo_projects 获取有效的 project_id（收件箱用 null）"))
    }
}

/// Optional project id on create: blank → inbox (None); non-blank must exist.
fn opt_project(args: &Map<String, Value>, store: &Store) -> ToolResult<Option<String>> {
    match args.get("project_id") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Ok(None)
            } else {
                validate_project(store, t)?;
                Ok(Some(t.to_string()))
            }
        }
        Some(_) => Err("project_id 必须是清单 id 字符串或 null".to_string()),
    }
}

// ---------------------------------------------------------------------------
// Tool implementations
// ---------------------------------------------------------------------------

fn validate_status_filter(s: &str) -> ToolResult<String> {
    match s {
        "open" | "done" | "cancelled" | "all" => Ok(s.to_string()),
        other => Err(format!("status 无效：{other}；可选 open/done/cancelled/all")),
    }
}

fn opt_bool(args: &Map<String, Value>, key: &str) -> ToolResult<Option<bool>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("{key} 必须是布尔值 true/false")),
    }
}

fn opt_int(args: &Map<String, Value>, key: &str) -> ToolResult<Option<i64>> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_i64().map(Some).ok_or_else(|| format!("{key} 必须是整数")),
    }
}

fn todo_list(store: &Store, args: &Map<String, Value>, forced_status: Option<&str>, default_limit: i64, max_limit: i64) -> ToolResult<Value> {
    let status = match forced_status {
        Some(s) => Some(s.to_string()),
        None => opt_trim(args, "status")?.map(|s| validate_status_filter(&s)).transpose()?,
    };
    let project_id = opt_trim(args, "project_id")?;
    let tag = opt_trim(args, "tag")?.map(|s| s.trim_start_matches('#').to_string());
    let due_on = opt_trim(args, "due_on")?.map(|s| parse_date(&s)).transpose()?;
    let due_before = opt_trim(args, "due_before")?.map(|s| parse_date(&s)).transpose()?;
    let q = match args.get("query") {
        Some(Value::String(s)) => Some(s.clone()),
        None | Some(Value::Null) => None,
        Some(_) => return Err("query 必须是字符串".to_string()),
    };
    let overdue = opt_bool(args, "overdue")?.unwrap_or(false);
    let limit = opt_int(args, "limit")?.unwrap_or(default_limit).clamp(1, max_limit);
    let offset = opt_int(args, "offset")?.unwrap_or(0).max(0);
    let query = TaskQuery {
        status,
        project_id,
        tag,
        due_before,
        due_on,
        q,
        include_overdue_only: Some(overdue),
        limit: Some(limit),
        offset: Some(offset),
    };
    let tasks = store.list_tasks(&query).map_err(|e| e.to_string())?;
    Ok(json!({
        "count": tasks.len(),
        "tasks": tasks.iter().map(pick_task).collect::<Vec<_>>()
    }))
}

fn parse_clearable_string(value: &Value, key: &str, parse: fn(&str) -> ToolResult<String>) -> ToolResult<Option<String>> {
    match value {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => parse(s).map(Some),
        _ => Err(format!("{key} 必须是字符串或 null")),
    }
}

fn todo_create(store: &Store, args: &Map<String, Value>) -> ToolResult<Value> {
    let title = req_string(args, "title", "任务标题")?;
    let notes = match args.get("notes") {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err("notes 必须是字符串".to_string()),
    };
    let due = match args.get("due") {
        None => None,
        Some(v) => parse_clearable_string(v, "due", parse_date)?,
    };
    let due_time = match args.get("due_time") {
        None => None,
        Some(v) => parse_clearable_string(v, "due_time", parse_time)?,
    };
    if due_time.is_some() && due.is_none() {
        return Err("设置 due_time 时必须同时提供 due（YYYY-MM-DD）；只有日期时可省略 due_time".to_string());
    }
    let (importance, urgency) = axes_from_args(args)?;
    let priority = importance.max(urgency);
    let project_id = opt_project(args, store)?;
    let tags = match args.get("tags") {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => parse_tags_value(v)?,
    };
    let repeat = match args.get("repeat") {
        None => None,
        Some(v) => parse_clearable_string(v, "repeat", parse_repeat)?,
    };
    let estimate_min = match args.get("estimate_min") {
        None | Some(Value::Null) => None,
        Some(v) => Some(parse_estimate(v)?),
    };
    let remind_before = match args.get("remind_before") {
        None => {
            if due.is_some() && due_time.is_some() {
                Some(0)
            } else {
                None
            }
        }
        Some(Value::Null) => None,
        Some(v) => Some(parse_remind(v)?),
    };
    // Unknown keys are rejected instead of silently dropped.
    for k in args.keys() {
        if !matches!(
            k.as_str(),
            "title" | "notes" | "due" | "due_time" | "priority" | "importance" | "urgency" | "project_id" | "tags" | "repeat" | "estimate_min" | "remind_before"
        ) {
            return Err(format!("未知字段：{k}"));
        }
    }
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let task = Task {
        id: String::new(),
        title,
        notes,
        due,
        due_time,
        priority,
        importance,
        urgency,
        status: "open".to_string(),
        project_id,
        tags,
        repeat,
        estimate_min,
        order_key: 0.0,
        created_at: now.clone(),
        updated_at: now,
        completed_at: None,
        remind_before,
        reminded: false,
    };
    let created = store.create_task(task).map_err(|e| e.to_string())?;
    Ok(json!({ "task": pick_task(&created) }))
}

fn todo_add(store: &Store, args: &Map<String, Value>) -> ToolResult<Value> {
    for k in args.keys() {
        if k != "raw" {
            return Err(format!("未知字段：{k}"));
        }
    }
    let raw = match args.get("raw") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
        Some(Value::String(_)) => return Err("raw 不能为空".to_string()),
        Some(_) => return Err("raw 必须是字符串".to_string()),
        None => return Err("缺少必填参数 raw（要解析的自然语言）".to_string()),
    };
    let mut draft = nl::parse(&raw, Local::now().date_naive());
    if draft.title.trim().is_empty() {
        draft.title = raw.trim().to_string();
    }
    let wanted_project = draft.project.as_ref().map(|s| s.trim().trim_start_matches('+').to_string()).filter(|s| !s.is_empty());
    let mut project_created = false;
    let mut project_name = wanted_project.clone();
    let project_id = match wanted_project {
        None => None,
        Some(name) => {
            let existing = store.list_projects().map_err(|e| e.to_string())?.into_iter().find(|p| p.name == name);
            match existing {
                Some(p) => Some(p.id),
                None => {
                    let p = store.create_project(&name, "", "").map_err(|e| e.to_string())?;
                    project_created = true;
                    project_name = Some(p.name.clone());
                    Some(p.id)
                }
            }
        }
    };
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let remind_before = if draft.due.is_some() && draft.due_time.is_some() { Some(0) } else { None };
    let parsed = json!({
        "title": draft.title,
        "due": draft.due,
        "due_time": draft.due_time,
        "priority": draft.priority,
        "importance": draft.importance,
        "urgency": draft.urgency,
        "tags": draft.tags,
        "repeat": draft.repeat,
        "estimate_min": draft.estimate_min,
        "project": project_name,
        "project_created": project_created,
    });
    let task = Task {
        id: String::new(),
        title: draft.title,
        notes: String::new(),
        due: draft.due,
        due_time: draft.due_time,
        priority: draft.priority,
        importance: draft.importance,
        urgency: draft.urgency,
        status: "open".to_string(),
        project_id,
        tags: draft.tags,
        repeat: draft.repeat,
        estimate_min: draft.estimate_min,
        order_key: 0.0,
        created_at: now.clone(),
        updated_at: now,
        completed_at: None,
        remind_before,
        reminded: false,
    };
    let created = store.create_task(task).map_err(|e| e.to_string())?;
    Ok(json!({ "task": pick_task(&created), "parsed": parsed }))
}

fn todo_update(store: &Store, args: &Map<String, Value>) -> ToolResult<Value> {
    let id = req_string(args, "id", "任务 id")?;
    for k in args.keys() {
        if !matches!(
            k.as_str(),
            "id" | "title" | "notes" | "due" | "due_time" | "priority" | "importance" | "urgency" | "status" | "project_id" | "tags" | "repeat" | "estimate_min" | "remind_before"
        ) {
            return Err(format!("未知字段：{k}"));
        }
    }
    let mut patch = TaskPatch::default();
    let mut touched = false;

    if args.contains_key("title") {
        patch.title = Some(req_string(args, "title", "任务标题")?);
        touched = true;
    }
    if let Some(v) = args.get("notes") {
        patch.notes = Some(match v {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            _ => return Err("notes 必须是字符串或 null".to_string()),
        });
        touched = true;
    }
    if let Some(v) = args.get("due") {
        patch.due = Some(parse_clearable_string(v, "due", parse_date)?);
        touched = true;
    }
    if let Some(v) = args.get("due_time") {
        patch.due_time = Some(parse_clearable_string(v, "due_time", parse_time)?);
        touched = true;
    }
    if args.contains_key("priority") {
        let v = args.get("priority").unwrap();
        if v.is_null() {
            return Err("priority 不能为 null".to_string());
        }
        patch.priority = Some(parse_priority(v)?);
        touched = true;
    }
    for (key, slot) in [("importance", &mut patch.importance), ("urgency", &mut patch.urgency)] {
        if let Some(v) = args.get(key) {
            if v.is_null() {
                return Err(format!("{key} 不能为 null"));
            }
            *slot = Some(parse_axis(key, v)?);
            touched = true;
        }
    }
    if args.contains_key("status") {
        let s = match args.get("status") {
            Some(Value::String(s)) => s.trim(),
            _ => return Err("status 必须是 open/done/cancelled 之一".to_string()),
        };
        if !matches!(s, "open" | "done" | "cancelled") {
            return Err(format!("status 无效：{s}；可选 open/done/cancelled（不能用 all）"));
        }
        patch.status = Some(s.to_string());
        touched = true;
    }
    if let Some(v) = args.get("project_id") {
        patch.project_id = Some(match v {
            Value::Null => None,
            Value::String(s) if s.trim().is_empty() => None,
            Value::String(s) => {
                let p = s.trim();
                validate_project(store, p)?;
                Some(p.to_string())
            }
            _ => return Err("project_id 必须是清单 id 字符串或 null".to_string()),
        });
        touched = true;
    }
    if let Some(v) = args.get("tags") {
        patch.tags = Some(match v {
            Value::Null => Vec::new(),
            other => parse_tags_value(other)?,
        });
        touched = true;
    }
    if let Some(v) = args.get("repeat") {
        patch.repeat = Some(parse_clearable_string(v, "repeat", parse_repeat)?);
        touched = true;
    }
    if let Some(v) = args.get("estimate_min") {
        patch.estimate_min = Some(match v {
            Value::Null => None,
            other => Some(parse_estimate(other)?),
        });
        touched = true;
    }
    if let Some(v) = args.get("remind_before") {
        patch.remind_before = Some(match v {
            Value::Null => None,
            other => Some(parse_remind(other)?),
        });
        touched = true;
    }
    if !touched {
        return Err("至少要提供一个要修改的字段（除 id 外）".to_string());
    }
    // Context-sensitive checks against the task's current values.
    let current = store.get_task(&id).map_err(|e| e.to_string())?;
    let effective_due = match &patch.due {
        Some(v) => v.as_deref(),
        None => current.due.as_deref(),
    };
    let effective_time = match &patch.due_time {
        Some(v) => v.as_deref(),
        None => current.due_time.as_deref(),
    };
    if args.contains_key("due") && patch.due == Some(None) && effective_time.is_some() && !args.contains_key("due_time") {
        return Err("清除 due 时请同时把 due_time 设为 null（或改用新的 due）".to_string());
    }
    if effective_due.is_none() && effective_time.is_some() {
        return Err("任务要设置 due_time 时必须同时有 due（YYYY-MM-DD）".to_string());
    }
    let updated = store.update_task(&id, &patch).map_err(|e| e.to_string())?;
    Ok(json!({ "task": pick_task(&updated) }))
}

/// Execute one of the eleven tools. `Err` is a *tool-level* failure (reported to
/// the model with `isError: true`), never a JSON-RPC protocol error.
pub fn dispatch_tool(store: &Store, name: &str, args: &Map<String, Value>) -> std::result::Result<Value, String> {
    match name {
        "todo_list" => todo_list(store, args, None, 100, 500),
        "todo_search" => {
            let query = req_string(args, "query", "搜索关键词")?;
            let mut narrowed = Map::new();
            narrowed.insert("query".to_string(), Value::String(query));
            for k in ["status", "limit"] {
                if let Some(v) = args.get(k) {
                    narrowed.insert(k.to_string(), v.clone());
                }
            }
            for k in args.keys() {
                if !matches!(k.as_str(), "query" | "status" | "limit") {
                    return Err(format!("未知字段：{k}"));
                }
            }
            let status = match opt_trim(&narrowed, "status")? {
                Some(s) => s,
                None => "all".to_string(),
            };
            let status = validate_status_filter(&status)?;
            todo_list(store, &narrowed, Some(&status), 30, 200)
        }
        "todo_get" => {
            let id = req_string(args, "id", "任务 id")?;
            let t = store.get_task(&id).map_err(|e| e.to_string())?;
            Ok(pick_task(&t))
        }
        "todo_create" => todo_create(store, args),
        "todo_add" => todo_add(store, args),
        "todo_update" => todo_update(store, args),
        "todo_complete" => {
            let id = req_string(args, "id", "任务 id")?;
            // Idempotent at the MCP boundary: a retried tool call on an already
            // completed task must not spawn another occurrence. (The store's
            // primitive always spawns when a repeat rule is present, so guard
            // here before delegating.)
            let current = store.get_task(&id).map_err(|e| e.to_string())?;
            if current.status == "done" {
                return Ok(json!({ "completed": pick_task(&current) }));
            }
            let out = store.complete_task(&id).map_err(|e| e.to_string())?;
            let mut result = json!({ "completed": pick_task(&out.completed) });
            if let Some(next) = out.spawned {
                result["spawned"] = pick_task(&next);
            }
            Ok(result)
        }
        "todo_reopen" => {
            let id = req_string(args, "id", "任务 id")?;
            let t = store.reopen_task(&id).map_err(|e| e.to_string())?;
            Ok(json!({ "task": pick_task(&t) }))
        }
        "todo_delete" => {
            let id = req_string(args, "id", "任务 id")?;
            // delete_task is a no-op for missing ids; check first so the model
            // gets a clear error instead of a false success.
            store.get_task(&id).map_err(|e| e.to_string())?;
            store.delete_task(&id).map_err(|e| e.to_string())?;
            Ok(json!({ "ok": true, "id": id }))
        }
        "todo_stats" => {
            let stats = store.stats().map_err(|e| e.to_string())?;
            serde_json::to_value(stats).map_err(|e| e.to_string())
        }
        "todo_projects" => {
            let projects = store.list_projects().map_err(|e| e.to_string())?;
            serde_json::to_value(projects).map_err(|e| e.to_string())
        }
        other => Err(format!("未知工具：{other}")),
    }
}

// ---------------------------------------------------------------------------
// JSON-RPC / MCP method handling
// ---------------------------------------------------------------------------

fn handle_request(store: &Store, method: &str, params: &Value) -> RpcResult<Value> {
    match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(LATEST_PROTOCOL);
            let negotiated = if SUPPORTED_PROTOCOLS.contains(&requested) {
                requested
            } else {
                LATEST_PROTOCOL
            };
            Ok(json!({
                "protocolVersion": negotiated,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": SERVER_NAME, "title": SERVER_TITLE, "version": SERVER_VERSION },
                "instructions": INSTRUCTIONS
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => {
            let obj = params
                .as_object()
                .ok_or_else(|| (-32602, "Invalid params: tools/call 需要 params 对象".to_string()))?;
            let name = obj
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| (-32602, "Invalid params: 缺少工具名 name".to_string()))?;
            if !TOOL_NAMES.contains(&name) {
                return Err((-32602, format!("Unknown tool: {name}")));
            }
            let empty = Map::new();
            let args = match obj.get("arguments") {
                None | Some(Value::Null) => &empty,
                Some(Value::Object(m)) => m,
                Some(_) => return Err((-32602, "Invalid params: arguments 必须是对象".to_string())),
            };
            let result = match dispatch_tool(store, name, args) {
                Ok(data) => tool_ok(data),
                Err(message) => tool_err(&message),
            };
            Ok(result)
        }
        other => Err((-32601, format!("Method not found: {other}"))),
    }
}

/// Handle one decoded JSON-RPC message. Returns `None` for notifications
/// (messages without an `id`), which must not receive a reply.
pub fn handle_message(store: &Store, message: &Value) -> Option<Value> {
    let Some(obj) = message.as_object() else {
        return Some(error_response(Value::Null, -32600, "Invalid Request: JSON-RPC 消息必须是对象"));
    };
    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // A notification without a method is still a notification-shaped
        // message; do not answer something the client did not identify.
        return id.map(|id| error_response(id, -32600, "Invalid Request: 缺少 method"));
    };
    let id = match id {
        Some(v) => v,
        None => return None, // notifications/initialized, notifications/cancelled, ...
    };
    let params = obj.get("params").cloned().unwrap_or(Value::Null);
    if method.starts_with("notifications/") {
        // A notification with an id is malformed, but never execute it as a request.
        return Some(error_response(id, -32600, "Invalid Request: 通知不能带 id"));
    }
    match handle_request(store, method, &params) {
        Ok(result) => Some(ok_response(id, result)),
        Err((code, message)) => Some(error_response(id, code, &message)),
    }
}

fn handle_value(store: &Store, value: &Value) -> Option<Value> {
    if let Some(batch) = value.as_array() {
        if batch.is_empty() {
            return Some(error_response(Value::Null, -32600, "Invalid Request: 空的批处理"));
        }
        let responses: Vec<Value> = batch.iter().filter_map(|m| handle_message(store, m)).collect();
        if responses.is_empty() {
            None
        } else {
            Some(Value::Array(responses))
        }
    } else {
        handle_message(store, value)
    }
}

/// Parse and handle one line of newline-delimited JSON-RPC (stdio transport).
/// Returns `None` when no reply should be written (notifications).
pub fn handle_line(store: &Store, line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => return Some(error_response(Value::Null, -32700, &format!("Parse error: {e}")).to_string()),
    };
    handle_value(store, &value).map(|v| v.to_string())
}

/// Handle a POST body for the stateless Streamable HTTP transport.
/// Returns `(http_status, optional_json_body)`; `202`/`None` means the body was
/// only notifications. JSON-RPC errors (including parse errors) are still JSON
/// bodies so the client can surface them.
pub fn handle_http_body(store: &Store, body: &[u8]) -> (u16, Option<String>) {
    let Ok(text) = std::str::from_utf8(body) else {
        let err = error_response(Value::Null, -32700, "Parse error: 请求体不是 UTF-8");
        return (400, Some(err.to_string()));
    };
    if text.trim().is_empty() {
        let err = error_response(Value::Null, -32600, "Invalid Request: 请求体为空");
        return (400, Some(err.to_string()));
    }
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            let err = error_response(Value::Null, -32700, &format!("Parse error: {e}"));
            return (400, Some(err.to_string()));
        }
    };
    match handle_value(store, &value) {
        Some(response) => (200, Some(response.to_string())),
        None => (202, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(store: &Store, name: &str, args: Value) -> Value {
        let msg = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args }
        });
        let resp = handle_message(store, &msg).expect("tools/call must reply");
        assert!(resp.get("error").is_none(), "unexpected protocol error: {resp}");
        resp["result"].clone()
    }

    fn text_ok(result: &Value) -> Value {
        assert_eq!(result["isError"], false, "tool error: {result}");
        result["structuredContent"].clone()
    }

    fn data(store: &Store, name: &str, args: Value) -> Value {
        let r = call(store, name, args);
        let ok = text_ok(&r);
        assert_eq!(ok["ok"], true);
        ok["data"].clone()
    }

    fn err_text(store: &Store, name: &str, args: Value) -> String {
        let r = call(store, name, args);
        assert_eq!(r["isError"], true, "expected tool error: {r}");
        r["structuredContent"]["error"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn initialize_negotiates_protocol_and_lists_eleven_tools() {
        let store = Store::open_in_memory().unwrap();
        let init = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } }
        });
        let resp = handle_message(&store, &init).unwrap();
        assert_eq!(resp["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(resp["result"]["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(resp["result"]["capabilities"]["tools"]["listChanged"], false);
        assert!(!resp["result"]["instructions"].as_str().unwrap().is_empty());
        // Unknown protocol revisions fall back to the newest revision we speak.
        let newer = json!({ "jsonrpc": "2.0", "id": "abc", "method": "initialize", "params": { "protocolVersion": "2099-01-01" } });
        let resp = handle_message(&store, &newer).unwrap();
        assert_eq!(resp["id"], "abc");
        assert_eq!(resp["result"]["protocolVersion"], LATEST_PROTOCOL);
        // Notifications receive no reply.
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert!(handle_message(&store, &note).is_none());
        // ping and tools/list
        let ping = json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" });
        assert_eq!(handle_message(&store, &ping).unwrap()["result"], json!({}));
        let list = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" });
        let resp = handle_message(&store, &list).unwrap();
        let tools = resp["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), TOOL_NAMES.len());
        for (tool, name) in tools.iter().zip(TOOL_NAMES.iter()) {
            assert_eq!(tool["name"], *name);
            assert_eq!(tool["inputSchema"]["type"], "object");
            assert!(tool["description"].as_str().map(|d| !d.is_empty()).unwrap_or(false));
        }
        // Every advertised tool is callable with {} at the protocol level and
        // returns a tool result (isError for missing required arguments), not a
        // JSON-RPC error.
        for name in TOOL_NAMES {
            let msg = json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": name, "arguments": {} } });
            let resp = handle_message(&store, &msg).unwrap();
            assert!(resp.get("error").is_none(), "{name} returned protocol error {resp}");
            assert!(resp["result"]["content"].is_array());
        }
    }

    #[test]
    fn stdio_parse_errors_batches_and_unknown_methods() {
        let store = Store::open_in_memory().unwrap();
        assert!(handle_line(&store, "   ").is_none());
        let parse = serde_json::from_str::<Value>(&handle_line(&store, "{not json").unwrap()).unwrap();
        assert_eq!(parse["error"]["code"], -32700);
        assert_eq!(parse["id"], Value::Null);
        let unknown = handle_line(&store, r#"{"jsonrpc":"2.0","id":9,"method":"nope"}"#).unwrap();
        let v: Value = serde_json::from_str(&unknown).unwrap();
        assert_eq!(v["error"]["code"], -32601);
        let bad = handle_line(&store, r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#).unwrap();
        let v: Value = serde_json::from_str(&bad).unwrap();
        assert_eq!(v["error"]["code"], -32602);
        let bad_args = handle_line(&store, r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"todo_list","arguments":[]}}"#).unwrap();
        let v: Value = serde_json::from_str(&bad_args).unwrap();
        assert_eq!(v["error"]["code"], -32602);
        // Batch: two requests + one notification -> two responses.
        let batch = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"tools/list"}]"#;
        let v: Value = serde_json::from_str(&handle_line(&store, batch).unwrap()).unwrap();
        let arr = v.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["id"], 1);
        assert_eq!(arr[1]["id"], 2);
        // HTTP transport: notifications -> 202 with no body; malformed -> 400.
        let (status, body) = handle_http_body(&store, br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        assert_eq!(status, 202);
        assert!(body.is_none());
        let (status, body) = handle_http_body(&store, b"{bad");
        assert_eq!(status, 400);
        assert_eq!(serde_json::from_str::<Value>(&body.unwrap()).unwrap()["error"]["code"], -32700);
        let (status, body) = handle_http_body(&store, br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#);
        assert_eq!(status, 200);
        assert_eq!(serde_json::from_str::<Value>(&body.unwrap()).unwrap()["result"], json!({}));
    }

    #[test]
    fn create_list_get_update_complete_reopen_delete_roundtrip() {
        let store = Store::open_in_memory().unwrap();
        let created = data(&store, "todo_create", json!({
            "title": "  写周报  ", "notes": "第一版", "due": "2020-01-01", "due_time": "09:05",
            "priority": 3, "tags": ["#工作", "  ", "写作"], "repeat": "weekly", "estimate_min": 45
        }));
        let task = &created["task"];
        let id = task["id"].as_str().unwrap().to_string();
        assert_eq!(task["title"], "写周报");
        assert_eq!(task["status"], "open");
        assert_eq!(task["priority"], 3);
        assert_eq!(task["tags"], json!(["工作", "写作"]));
        assert_eq!(task["remind_before"], 0, "due+time defaults to a reminder at due time");
        assert_eq!(task["due_time"], "09:05");
        assert_eq!(task["estimate_min"], 45);

        // create without due/time -> no reminder
        let plain = data(&store, "todo_create", json!({ "title": "买牛奶" }));
        assert!(plain["task"]["remind_before"].is_null());
        assert!(plain["task"]["due"].is_null());

        let listed = data(&store, "todo_list", json!({}));
        assert_eq!(listed["count"], 2);
        assert_eq!(listed["tasks"][0]["title"], "写周报", "due date sorts first");
        let overdue = data(&store, "todo_list", json!({ "overdue": true }));
        assert_eq!(overdue["count"], 1);
        assert_eq!(overdue["tasks"][0]["id"], id);
        let by_tag = data(&store, "todo_list", json!({ "tag": "#写作" }));
        assert_eq!(by_tag["count"], 1);
        let inbox = data(&store, "todo_list", json!({ "project_id": "inbox", "query": "牛奶" }));
        assert_eq!(inbox["count"], 1);
        let done_list = data(&store, "todo_list", json!({ "status": "done" }));
        assert_eq!(done_list["count"], 0);

        let got = data(&store, "todo_get", json!({ "id": id }));
        assert_eq!(got["notes"], "第一版");

        // Partial update, including explicit clears via null.
        let updated = data(&store, "todo_update", json!({
            "id": id, "title": "写周报（终稿）", "notes": null, "due": null, "due_time": null,
            "priority": 4, "tags": null, "estimate_min": null, "remind_before": null
        }));
        let u = &updated["task"];
        assert_eq!(u["title"], "写周报（终稿）");
        assert_eq!(u["notes"], "");
        assert!(u["due"].is_null());
        assert!(u["due_time"].is_null());
        assert_eq!(u["repeat"], "weekly");
        assert_eq!(u["tags"], json!([]));
        assert_eq!(u["priority"], 4);

        // Status via update (done without recurrence spawn).
        let cancelled = data(&store, "todo_update", json!({ "id": id, "status": "cancelled" }));
        assert_eq!(cancelled["task"]["status"], "cancelled");
        let reopened = data(&store, "todo_reopen", json!({ "id": id }));
        assert_eq!(reopened["task"]["status"], "open");
        assert!(reopened["task"]["completed_at"].is_null());

        // Complete the repeating task: next occurrence spawned.
        let done = data(&store, "todo_complete", json!({ "id": id }));
        assert_eq!(done["completed"]["status"], "done");
        assert!(done["completed"]["completed_at"].is_string());
        let spawned = &done["spawned"];
        assert_eq!(spawned["status"], "open");
        assert_eq!(spawned["title"], "写周报（终稿）");
        let spawned_id = spawned["id"].as_str().unwrap().to_string();
        // Complete again: idempotent, no additional spawned task.
        let again = data(&store, "todo_complete", json!({ "id": id }));
        assert!(again.get("spawned").is_none());
        let open = data(&store, "todo_list", json!({}));
        assert_eq!(open["count"], 2, "buy milk + the spawned occurrence");

        // Search covers title + notes and all statuses by default.
        let found = data(&store, "todo_search", json!({ "query": "周报" }));
        assert_eq!(found["count"], 2);
        let none = data(&store, "todo_search", json!({ "query": "不存在的词xyz" }));
        assert_eq!(none["count"], 0);

        // Delete, then operations on the missing id are tool errors.
        let deleted = data(&store, "todo_delete", json!({ "id": spawned_id }));
        assert_eq!(deleted["ok"], true);
        assert!(err_text(&store, "todo_get", json!({ "id": spawned_id })).contains("不存在"));
        assert!(err_text(&store, "todo_delete", json!({ "id": spawned_id })).contains("不存在"));

        let stats = data(&store, "todo_stats", json!({}));
        assert_eq!(stats["open"], 1);
        assert_eq!(stats["done_today"], 1);
        assert!(stats["week"].is_array());
        let projects = data(&store, "todo_projects", json!({}));
        assert!(projects.is_array());
    }

    #[test]
    fn add_parses_natural_language_and_auto_creates_project() {
        let store = Store::open_in_memory().unwrap();
        let added = data(&store, "todo_add", json!({ "raw": "明天 交周报 !高 #工作 +新建清单 @2h 每周" }));
        let task = &added["task"];
        let parsed = &added["parsed"];
        assert_eq!(task["title"], "交周报");
        assert!(task["due"].as_str().is_some());
        assert_eq!(task["priority"], 3);
        assert_eq!(task["tags"], json!(["工作"]));
        assert_eq!(task["estimate_min"], 120);
        assert_eq!(task["repeat"], "weekly");
        assert_eq!(parsed["project"], "新建清单");
        assert_eq!(parsed["project_created"], true);
        let projects = data(&store, "todo_projects", json!({}));
        let arr = projects.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["name"], "新建清单");
        assert_eq!(task["project_id"], arr[0]["id"]);
        // Second add reuses the project instead of duplicating it.
        let added2 = data(&store, "todo_add", json!({ "raw": "买咖啡 +新建清单" }));
        assert_eq!(added2["parsed"]["project_created"], false);
        assert_eq!(added2["task"]["project_id"], arr[0]["id"]);
        assert_eq!(data(&store, "todo_projects", json!({})).as_array().unwrap().len(), 1);
        // A raw string that parses to no title still yields a task from raw text.
        let raw_only = data(&store, "todo_add", json!({ "raw": "just plain text" }));
        assert_eq!(raw_only["task"]["title"], "just plain text");
    }

    #[test]
    fn validation_errors_are_tool_errors_and_clear_messages() {
        let store = Store::open_in_memory().unwrap();
        assert!(err_text(&store, "todo_create", json!({})).contains("title"));
        assert!(err_text(&store, "todo_create", json!({ "title": "   " })).contains("不能为空"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "due": "2026-13-40" })).contains("YYYY-MM-DD"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "due": "2026-12-24", "due_time": "9:30" })).contains("HH:MM"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "due": "2026-12-24", "due_time": "25:00" })).contains("HH:MM"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "due_time": "09:30" })).contains("due"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "priority": 9 })).contains("0-4"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "priority": "high" })).contains("0-4"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "estimate_min": 0 })).contains("estimate_min"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "remind_before": -1 })).contains("remind_before"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "repeat": "sometimes" })).contains("repeat"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "tags": "home" })).contains("tags"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "project_id": "does-not-exist" })).contains("清单不存在"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "status": "done" })).contains("未知字段"));
        assert!(err_text(&store, "todo_list", json!({ "status": "bogus" })).contains("status"));
        assert!(err_text(&store, "todo_list", json!({ "due_on": "tomorrow" })).contains("YYYY-MM-DD"));
        assert!(err_text(&store, "todo_search", json!({ "query": "  " })).contains("不能为空"));
        assert!(err_text(&store, "todo_get", json!({ "id": "missing" })).contains("不存在"));

        // create a task to exercise update validation
        let task = data(&store, "todo_create", json!({ "title": "原任务", "due": "2026-12-24", "due_time": "09:00", "estimate_min": 10 }));
        let id = task["task"]["id"].as_str().unwrap().to_string();
        assert!(err_text(&store, "todo_update", json!({ "id": id })).contains("至少"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "title": "  " })).contains("不能为空"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "priority": null })).contains("不能为 null"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "status": "all" })).contains("status"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "due": null })).contains("due_time"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "status": null })).contains("status"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "unknown": 1 })).contains("未知字段"));
        assert!(err_text(&store, "todo_update", json!({ "id": "missing", "title": "x" })).contains("不存在"));
        // Clearing both due and due_time together works; setting a time without a date then fails.
        let cleared = data(&store, "todo_update", json!({ "id": id, "due": null, "due_time": null }));
        assert!(cleared["task"]["due"].is_null());
        assert!(err_text(&store, "todo_update", json!({ "id": id, "due_time": "10:00" })).contains("due"));
        // Valid custom transforms are normalised.
        let ok = data(&store, "todo_update", json!({ "id": id, "due": "2026-12-31", "due_time": "23:59", "repeat": "Every:3:Weeks", "tags": ["a", "b"] }));
        assert_eq!(ok["task"]["repeat"], "every:3:weeks");
        assert_eq!(ok["task"]["due_time"], "23:59");
        let ok2 = data(&store, "todo_update", json!({ "id": id, "repeat": "weekdays" }));
        assert_eq!(ok2["task"]["repeat"], "weekdays");
        // limit is clamped, never a crash.
        for v in [0, -5, 99999] {
            let r = data(&store, "todo_list", json!({ "limit": v }));
            assert_eq!(r["count"], 1);
            assert!(r["tasks"].as_array().unwrap().len() <= 500);
        }
    }

    #[test]
    fn update_can_move_between_projects_and_done_tasks_do_not_spawn_without_complete() {
        let store = Store::open_in_memory().unwrap();
        let p = store.create_project("项目A", "#fff", "").unwrap();
        let p2 = store.create_project("项目B", "#000", "").unwrap();
        let t = data(&store, "todo_create", json!({ "title": "重复任务", "repeat": "daily", "project_id": p.id }));
        let id = t["task"]["id"].as_str().unwrap().to_string();
        let moved = data(&store, "todo_update", json!({ "id": id, "project_id": p2.id }));
        assert_eq!(moved["task"]["project_id"], p2.id);
        let inbox = data(&store, "todo_update", json!({ "id": id, "project_id": null }));
        assert!(inbox["task"]["project_id"].is_null());
        // status=done via update: store sets completed_at but no next occurrence.
        let done = data(&store, "todo_update", json!({ "id": id, "status": "done" }));
        assert_eq!(done["task"]["status"], "done");
        assert!(done["task"]["completed_at"].is_string());
        let all = store.list_tasks(&TaskQuery { status: Some("all".into()), ..Default::default() }).unwrap();
        assert_eq!(all.len(), 1);
    }

    #[test]
    fn two_axes_are_validated_ranked_and_kept_independent() {
        let store = Store::open_in_memory().unwrap();
        let created = data(&store, "todo_create", json!({ "title": "写方案", "importance": 4, "urgency": 1 }));
        let task = &created["task"];
        let id = task["id"].as_str().unwrap().to_string();
        assert_eq!(task["importance"], 4);
        assert_eq!(task["urgency"], 1);
        assert_eq!(task["priority"], 4);

        // Changing urgency leaves importance alone; priority is max(importance, urgency).
        let raised = data(&store, "todo_update", json!({ "id": id, "urgency": 4 }));
        assert_eq!(raised["task"]["importance"], 4);
        assert_eq!(raised["task"]["urgency"], 4);
        let lowered = data(&store, "todo_update", json!({ "id": id, "importance": 1 }));
        assert_eq!(lowered["task"]["importance"], 1);
        assert_eq!(lowered["task"]["urgency"], 4);
        assert_eq!(lowered["task"]["priority"], 4);

        // Explicit zero is allowed and is not mistaken for "not provided".
        let cleared = data(&store, "todo_update", json!({ "id": id, "importance": 0 }));
        assert_eq!(cleared["task"]["importance"], 0);
        assert_eq!(cleared["task"]["urgency"], 4);
        assert_eq!(cleared["task"]["priority"], 4);

        // Legacy priority-only calls keep mirroring both axes.
        let legacy = data(&store, "todo_create", json!({ "title": "旧参数", "priority": 2 }));
        assert_eq!(legacy["task"]["importance"], 2);
        assert_eq!(legacy["task"]["urgency"], 2);
        let legacy_update = data(&store, "todo_update", json!({ "id": legacy["task"]["id"], "priority": 3 }));
        assert_eq!(legacy_update["task"]["importance"], 3);
        assert_eq!(legacy_update["task"]["urgency"], 3);

        // Out-of-range, wrong-type and null values are rejected with clear messages.
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "importance": 5 })).contains("importance 必须是 0-4 的整数"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "urgency": -1 })).contains("urgency 必须是 0-4 的整数"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "urgency": "high" })).contains("urgency 必须是 0-4 的整数"));
        assert!(err_text(&store, "todo_create", json!({ "title": "x", "importance": 1.5 })).contains("importance 必须是 0-4 的整数"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "importance": null })).contains("importance 不能为 null"));
        assert!(err_text(&store, "todo_update", json!({ "id": id, "urgency": 9 })).contains("urgency 必须是 0-4 的整数"));
        let unchanged = data(&store, "todo_get", json!({ "id": id }));
        assert_eq!(unchanged["importance"], 0);
        assert_eq!(unchanged["urgency"], 4);
    }

    #[test]
    fn api_reports_mcp_capabilities_for_the_desktop_settings_dialog() {
        let store = std::sync::Arc::new(Store::open_in_memory().unwrap());
        let api = crate::api::Api { store, token: None };
        let (status, content_type, body) = api.dispatch("GET", "/api/mcp/info", "", b"", None);
        assert_eq!(status, 200);
        assert!(content_type.starts_with("application/json"));
        let info: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(info["version"], SERVER_VERSION);
        assert_eq!(info["tools"].as_array().unwrap().len(), TOOL_NAMES.len());
        assert_eq!(info["transport"], json!(["stdio", "streamable-http"]));
        assert_eq!(info["args"], Value::Null, "not a field: args live under stdio");
        assert_eq!(info["stdio"]["args"], json!([]));
        assert_eq!(info["http"]["default_url"], "http://127.0.0.1:37337/mcp");
        assert!(info["hint"].as_str().map(|s| !s.is_empty()).unwrap_or(false));
        // During `cargo test` the binary lives in target/debug/deps, so the
        // sibling lookup should be truthful rather than a hard-coded "yes".
        let exe_name = if cfg!(windows) { "todosuper-mcp.exe" } else { "todosuper-mcp" };
        assert!(info["executable"].as_str().unwrap().ends_with(exe_name));
        assert_eq!(info["available"], info["executable"].as_str().map(|p| std::path::Path::new(p).is_file()).unwrap_or(false));
        // The route still obeys the API token guard when configured.
        let secured = crate::api::Api { store: std::sync::Arc::new(Store::open_in_memory().unwrap()), token: Some("t".into()) };
        let (status, _, _) = secured.dispatch("GET", "/api/mcp/info", "", b"", None);
        assert_eq!(status, 401);
        let (status, _, _) = secured.dispatch("GET", "/api/mcp/info", "", b"", Some("t"));
        assert_eq!(status, 200);
    }
}
