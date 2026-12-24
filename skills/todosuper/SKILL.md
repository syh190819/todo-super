---
name: todosuper
description: 通过本机 MCP 服务管理 TodoSuper 待办清单、任务与专注统计。用户要记账式地记待办、自然语言快速添加、查询/搜索/修改/完成/重开/删除任务、查看清单和今日统计时使用；只操作本机 TodoSuper 数据。
---

# TodoSuper 待办助手

你通过 `todosuper-mcp` 提供的 11 个工具操作用户本机的 TodoSuper 数据库。桌面版与 uTools 插件看到的是同一份数据（首选 `%APPDATA%\TodoSuper\todos.db`；若该目录不可写会按 `%LOCALAPPDATA%\TodoSuper` → 程序同目录 `TodoSuperData` → 系统临时目录 `TodoSuperData` 回退；`--data-dir` 或环境变量 `TODO_SUPER_DATA_DIR` 可显式固定目录）。

## 何时使用

- 用户说“记一下/加个待办/提醒我/明天要交…”，用 `todo_add`（快）或 `todo_create`（字段明确时）。
- 用户问“还有什么没做/今天到期/有哪些高优先级”，用 `todo_list` 或 `todo_stats`。
- 找历史任务或某件事，用 `todo_search`；改之前先 `todo_get` 看完整当前值。
- 完成、重开、删除是分开的工具，不要用 `todo_update` 的 `status` 冒充完成（`todo_complete` 才会给重复任务生成下一期）。

## 工具速查

| 工具 | 用途 | 关键参数 |
|---|---|---|
| `todo_list` | 列任务，默认只列未完成 | `status` open/done/cancelled/all、`project_id`、`tag`、`due_on`、`due_before`、`query`、`overdue`、`limit`(默认100,1–500)、`offset` |
| `todo_search` | 按关键词搜标题+备注，默认全状态 | `query` 必填、`status`、`limit`(默认30,1–200) |
| `todo_get` | 读取单个任务完整值 | `id` |
| `todo_create` | 结构化新建 | `title` 必填；`due` `YYYY-MM-DD`；`due_time` `HH:MM` 必须配合 `due`；`importance`/`urgency` 各自 0–4（旧 `priority` 兼容）；`project_id`；`tags`；`repeat`；`estimate_min`；`remind_before` |
| `todo_add` | 一句自然语言快速添加，能识别清单并自动建新清单 | `raw` |
| `todo_update` | 局部修改；除 `id` 外至少一个字段 | `importance`/`urgency` 可只改一条（旧 `priority` 兼容）；可空字段传 `null` 清空：`due`、`due_time`、`project_id`、`repeat`、`estimate_min`、`remind_before`、`tags`、`notes`；`importance`/`urgency`/`priority`/`status` 不可 null |
| `todo_complete` | 标记完成；重复任务自动生成下一期 | `id` |
| `todo_reopen` | 已完成/已取消 → 重新打开 | `id` |
| `todo_delete` | 永久删除，不可恢复 | `id` |
| `todo_stats` | 未完成/今日完成/逾期/今日到期/今日专注分钟/连续天数/最近7天 | 无 |
| `todo_projects` | 清单列表（拿 `project_id`） | 无 |

重要性/紧急度是两条独立的 0–4 轴：`importance`（重要程度：0 未评估、1 低、2 中、3 高、4 核心）和 `urgency`（紧急程度：0 不紧急、1 可缓、2 稍急、3 紧急、4 立即）。`todo_create` / `todo_update` 可以只填写或只修改其中一条；`priority` 是兼容旧客户端的单轴字段（等于两轴最大值），只有未提供两轴时才把两轴同时设为该值。助手应按任务的真实含义分别设置两轴，不要机械地设为同一个数。

重复规则 `repeat`：`daily` / `weekly` / `monthly` / `yearly` / `weekdays` / `every:N:days|weeks|months|years`（N≥1）。

## 自然语言快速添加 `todo_add`

`raw` 示例：`明天15:00交周报 !高 #工作 +工作 @2h 每周`

可识别：
- 日期：今天/明天/后天/周X/下周…/具体月日；配合上午/下午/晚上或 `15:00`。
- 紧急程度 `!`：`!低` `!中` `!高` `!急`（全角 `！` 也可），或裸 `!`/`!!`/`!!!` 对应 2/3/4。
- 重要程度 `?`：`?低` `?中` `?高` `?核心`，或裸 `?`/`??`/`???` 对应 2/3/4。`?` 与 `!` 可同时出现且互不覆盖。
- 标签：`#标签`（可多个，支持中文）。
- 清单：`+清单名`；不存在会自动创建，返回 `parsed.project_created=true`。
- 用时：`@30m`、`@2h`、`@90min`。
- 重复：`每天/每周/每月/每年/工作日/每N天/周/月` 等。
- 其余文字进入标题。返回 `parsed` 显示实际识别的字段，请核对后再回复用户。

## 推荐工作流

1. **首次接触**：`todo_list`（或用户指定范围）和 `todo_projects` 了解清单；不要凭空猜 `project_id`。
2. **新增前**：若用户可能已有同名/重复任务，先 `todo_search` 查重。
3. **一步到位**：字段清楚用 `todo_create`；一句话口语用 `todo_add`。
4. **修改前**：`todo_get` 确认。只改用户点名的字段，不要把“顺便改标题/日期”当成默认。
5. **完成**：用 `todo_complete`；返回的 `spawned` 是重复任务的下一期，告诉用户下一次日期。
6. **删除**：只在用户明确要求时执行，执行前确认 id 和标题；无法恢复。
7. **汇报**：用简短自然语言总结结果，附任务标题、日期、清单、标签等关键值；不要把原始 JSON 整段倒给用户。

## 凭据与错误

- 不需要任何 API key、Token 或网络；本地 stdio 模式由客户端启动 `todosuper-mcp`。
- HTTP 模式只在回环地址，配置示例见桌面「设置 → 内置 MCP Server」。token 不要复述到聊天里。
- 工具业务错误返回 `isError: true`，`structuredContent.error` 是中文原因（如日期格式、清单不存在、任务不存在）；修正参数后再试，不要盲目重试同一调用。
- 日期用公历 `YYYY-MM-DD`，时间用 24 小时制 `HH:MM`（例如下午 3 点写 `15:00`）。
- 纯操作本机数据；不要把这些工具用于批量抓取或用作用户未要求的删除/改写。
