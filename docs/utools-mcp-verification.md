# uTools 8.0.2 真实宿主 MCP 工具验收记录

- 日期：2026-12-23（北京时间，约 13:30–13:36）
- 宿主：官方 uTools 8.0.2，Windows x64，通过其内置 `utools-mcp-server`（Streamable HTTP MCP，`http://127.0.0.1:3501/mcp`）连接
- 插件：TodoSuper 开发模式安装（官方「uTools 开发者工具」新建的项目，应用 ID `zg19zfyx`）
- 协议：MCP `initialize` → `notifications/initialized` → `tools/list` → 逐个 `tools/call`
- 说明：本文件是人工根据真实请求输出整理的验收摘要；没有修改插件代码，调用经 `utools` 内置 MCP Server 转发到已安装到宿主的 TodoSuper。完整工具声明见 `docs/utools-mcp-tools-list.json`。

## 1. 工具注册

开发模式重新安装并打开项目后，`tools/list` 返回 13 个工具：2 个来自其他已安装插件（Everything、OCR），以及 **11 个 TodoSuper 工具**，名称前缀为 `utools_plugin_dev_z6192fyx_`：

| # | 工具 |
|---|---|
| 1 | `todo_list` |
| 2 | `todo_search` |
| 3 | `todo_get` |
| 4 | `todo_create` |
| 5 | `todo_add` |
| 6 | `todo_update` |
| 7 | `todo_complete` |
| 8 | `todo_reopen` |
| 9 | `todo_delete` |
| 10 | `todo_stats` |
| 11 | `todo_projects` |

`docs/utools-mcp-tools-list.json` 是 `tools/list` 中这 11 个工具的真实名称、description、inputSchema 导出；`docs/utools-plugin-mcp-tools.png` 是开发者工具「MCP 工具测试」页面显示 11 个工具的真实截图。

## 2. 逐工具调用结果

以下工具全部经真实 MCP `tools/call` 调用，返回 `isError=false`。测试前本地已有 1 条任务「写周报」，验收后保持仅此 1 条。

| 工具 | 调用参数（摘要） | 实际结果 |
|---|---|---|
| `todo_list` | `{}` | `count=1`；返回「写周报」，due `2026-12-24`，priority 3，tags `["工作"]`，estimate_min 30，status open |
| `todo_add` | `text="MCP真机验收任务 明天 !高 #验收 @25m"` | 新建 id `d617b3cf7b30`；标题「MCP真机验收任务」，due `2026-12-24`（服务器当天 2026-12-23 的“明天”），priority 3，tags `["验收"]`，estimate_min 25；`parsed` 各字段一致，project null |
| `todo_search` | `query="MCP真机验收"` | `count=1`，命中 id `d617b3cf7b30` |
| `todo_update` | `id=d617b3cf7b30`，`priority=4`，`due_time="18:30"`，`notes="MCP 实机验收通过"`，`remind_before=10` | 返回更新后任务：priority 4、due_time `18:30`、notes 正确、remind_before 10，其余字段保留 |
| `todo_list` | `tag="验收"`, `due_on="2026-12-24"`, `limit=5` | `count=1`，只返回更新后的验收任务，过滤生效 |
| `todo_get` | `id=d617b3cf7b30` | 返回同一任务，包含更新后的 notes、due_time、priority、remind_before 等字段 |
| `todo_complete` | `id=d617b3cf7b30` | `completed.status="done"`，`completed_at="2026-12-23T13:35:26"`（无重复规则，不生成新任务） |
| `todo_reopen` | `id=d617b3cf7b30` | `task.status="open"`，返回对象中不再有 completed_at |
| `todo_stats` | `{}` | `open=2`（原任务 + 验收任务），overdue 0，due_today 0，week 为 7 天数组，done_today/focus_minutes_today/streak_days 等字段齐全 |
| `todo_projects` | `{}` | `[]`（本次隔离的开发数据中没有清单） |
| `todo_create` | `title="MCP结构化验收任务"`, `due="2026-12-25"`, `due_time="09:30"`, `priority=2`, `tags=["验收","MCP"]`, `estimate_min=45`, `remind_before=5`, `notes="结构化创建"` | 新建 id `a602e5132884`，返回 task 的日期/时间/优先级/标签/备注/预时/提醒分钟均正确，reminded false |
| `todo_delete` | 分别 `id=d617b3cf7b30`、`id=a602e5132884` | 两次都返回 `{ok:true,id:...}` |
| `todo_list`（清理确认） | `{}` | `count=1`，只剩原有「写周报」id `db172528c63b`，无测试残留 |

## 3. 结论

- **11/11 个 AI/MCP 工具均已在真实 uTools 8.0.2 宿主注册，并通过真实 MCP 调用完成端到端验收**：自然语言解析建任务、结构化建任务、搜索、过滤、读取、更新、完成、重开、统计、清单查询、删除全部成功。
- 调用路径为：外部 MCP Client → uTools 内置 MCP Server → 已安装 TodoSuper 插件的 `utools.registerTool` handler → `lib/tools.js` → 本地 Rust `todosuper-server.exe` 的 HTTP API → SQLite；返回同样沿原路返回。
- 限制：开发模式工具名带 `dev_z6192fyx`；正式打包后的前缀由 uTools 决定。本验收使用 MCP 直接调用真实宿主工具，不等同于让 uTools 内置 AI 助手用自然语言自动选择工具（AI 模型选择行为不在插件范围内）。
