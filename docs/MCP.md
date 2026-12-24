# TodoSuper 内置 MCP Server 与 Skill

`todosuper-mcp` 是随桌面版发布的独立 Rust 可执行文件。它和 `todo-super.exe`、uTools 插件共享同一份本机 SQLite 数据（首选 `%APPDATA%\TodoSuper\todos.db`），让任意支持 [Model Context Protocol](https://modelcontextprotocol.io/) 的 AI 客户端读写你的待办，不需要安装 Python/Node，也不需要联网。

数据目录由 `crates/todo-core/src/paths.rs` 解析：`--data-dir` / `TODO_SUPER_DATA_DIR` 优先；否则按 `%APPDATA%\TodoSuper` → `%LOCALAPPDATA%\TodoSuper` → 程序同目录 `TodoSuperData` → 系统临时目录 `TodoSuperData` 的顺序选择第一个可写目录。桌面版、MCP 进程与 uTools 后端都用这套规则，正常情况下落在 `%APPDATA%\TodoSuper` 并看到同一份数据；在受限环境里某一端回退到其它候选时，请用 `--data-dir` 显式固定到同一目录。

## 1. 两种接入方式

| 方式 | 适用 | 启动方式 |
|---|---|---|
| **stdio**（推荐，单机零配置） | 桌面 AI 客户端把 `todosuper-mcp` 作为子进程启动，走 stdin/stdout JSON-RPC | 在 MCP 客户端里配置 `command` 指向 `todosuper-mcp.exe` |
| **Streamable HTTP**（本机共享） | 多个客户端或需要常驻服务时 | 手动运行 `todosuper-mcp --http`，访问 `http://127.0.0.1:37337/mcp` |

打包后的桌面 zip 里，`todosuper-mcp.exe` 与 `todo-super.exe` 在同一目录。打开桌面版「设置 → 内置 MCP Server」会自动读取 `/api/mcp/info`，显示是否找到伴生程序，并可一键复制下文的客户端配置。

### stdio 客户端配置示例

```json
{
  "mcpServers": {
    "todosuper": {
      "command": "D:\\path\\to\\TodoSuper-0.1.0-win-x64\\todosuper-mcp.exe",
      "args": []
    }
  }
}
```

- 不写 `args` 时，按上面的可写候选顺序解析，正常情况下与桌面版共用 `%APPDATA%\TodoSuper\todos.db`；需要隔离、固定跨端共享目录或指定其它数据库时加 `"args": ["--data-dir", "D:\\path\\to\\dir"]`，或设置环境变量 `TODO_SUPER_DATA_DIR`。
- stdout 只输出 JSON-RPC 响应；stdin 关闭（客户端退出）时进程正常结束。
- stdio 模式不监听端口、不需要 token。

### Streamable HTTP

```powershell
.\todosuper-mcp.exe --http
# 或指定端口 / token：
.\todosuper-mcp.exe --http 127.0.0.1:37337 --token <随机token>
```

启动后只在 **stdout 第一行** 打印一条 ready JSON，包含实际 `url`、`health`、`token`、`pid`；其余诊断走 stderr。客户端 POST 到 `url`，并带上 `Authorization: Bearer <token>`（也接受 `X-TodoSuper-Token: <token>`）。

- 不带 `--token` 时优先读取环境变量 `TODOSUPER_MCP_TOKEN`，否则自动生成随机 token 并保存在本地数据库 meta 键 `mcp_http_token`。
- 为安全起见只允许绑定回环地址（`127.0.0.1` / `localhost` / `::1`）；绑定其它地址会拒绝启动。
- `GET /health` 无需 token，只返回名称、版本与传输方式，用于探活。
- `POST /mcp` 处理 JSON-RPC；支持单请求、批处理与通知。只有通知时返回 HTTP 202 空 body。鉴权失败 401；JSON 解析错误 / 空 body 400；错误请求方法 405。服务端无状态、不要求会话 ID。
- 协议版本：首选 `2025-06-18`；客户端请求 `2025-03-26` 或 `2024-11-05` 时按原版本应答；未知版本回落到 `2025-06-18`。

## 2. 能力与 11 个工具

`initialize` 声明 `capabilities.tools.listChanged = false`；`tools/list` 返回以下 11 个工具。工具成功时 `structuredContent = {ok:true, data:...}`；业务失败时 `isError:true`，`structuredContent.error` 是中文原因。

| 工具 | 作用 |
|---|---|
| `todo_list` | 列出任务（默认只列 open）。支持 `status`、`project_id`（`inbox` 表示未归属清单）、`tag`、`due_on`、`due_before`、`query`、`overdue`、`limit`（默认 100，钳制 1–500）、`offset` |
| `todo_search` | 按关键词搜索标题和备注（不区分大小写），默认全部状态；`limit` 默认 30，钳制 1–200 |
| `todo_get` | 按 id 读取单个任务 |
| `todo_create` | 结构化新建；`title` 必填。`due` 严格 `YYYY-MM-DD`，`due_time` 严格 24 小时制 `HH:MM` 且须同时有 `due`；**`importance`（重要程度）与 `urgency`（紧急程度）各自独立，均为 0–4 整数**，可只填一条；兼容旧字段 `priority`（0–4），只有未传两轴时才把两轴都设为 `priority`。`project_id` 必须是已有清单 id；`tags` 为字符串数组；`repeat` 支持 `daily/weekly/monthly/yearly/weekdays` 或 `every:N:days\|weeks\|months\|years`；`estimate_min` 正整数分钟；`remind_before` 非负整数分钟，给了 `due`+`due_time` 而未指定时默认 0 |
| `todo_add` | 用 TodoSuper 自然语言解析器一句添加：如 `明天15:00交周报 ?高 !急 #工作 +工作 @2h 每周`；`!` 设紧急程度、`?` 设重要程度；`+清单名` 不存在会自动创建；返回 `{task, parsed}` |
| `todo_update` | 局部修改；除 `id` 外至少给一个字段。`notes`、`tags`、`due`、`due_time`、`project_id`、`repeat`、`estimate_min`、`remind_before` 可传 `null` 清空（清 `due` 时若还存在 `due_time` 必须同时清 `due_time`）；`priority`、`status`（仅 `open/done/cancelled`）不能为 `null` |
| `todo_complete` | 标记完成；重复任务会生成下一期（`spawned`）。在 MCP 层做了幂等保护：对已完成任务重复调用不会再次生成下一期 |
| `todo_reopen` | 重新打开已完成/已取消任务（清除完成时间） |
| `todo_delete` | 按 id 永久删除；不存在返回业务错误。只在用户明确要求时使用 |
| `todo_stats` | 未完成、今日完成、逾期、今日到期、今日专注分钟、连续天数、最近 7 天完成数 |
| `todo_projects` | 列出清单/项目（含 id、名称等） |

注意：通过 `todo_update` 把 `status` 改成 `done` 与 `todo_complete` 不同，不会生成重复任务的下一期；建议助手完成时用 `todo_complete`。未知字段不会静默忽略，会返回明确的业务错误；任务/清单 id 来自对应列表工具，不要猜测。

### 重要程度 × 紧急程度

- `importance`：0 未评估、1 低、2 中、3 高、4 核心；回答“这件事值不值得做”。
- `urgency`：0 不紧急、1 可缓、2 稍急、3 紧急、4 立即；回答“是不是现在就要处理”。
- 两轴完全独立：例如“学习 Rust 架构”可设 `importance:4, urgency:1`；“回复快递电话”可设 `importance:1, urgency:4`。`todo_update` 可只改一条，另一条保持原值；两轴不能传 `null`，传 `0` 表示降回未评估/不紧急。
- 旧 `priority` 字段保留兼容：读取时始终为 `max(importance, urgency)`；旧数据库升级时把原单轴值同时迁入两轴，且仅迁移一次。旧客户端只传 `priority` 时两轴同时设为该值；同时传 `priority` 与任一轴时以显式两轴为准，仅传的那条轴取给定值，另一条为 0（新建）或保持原值（更新）。
- 桌面端与 uTools 插件以 `?`/`!` 分别编辑两轴，四象限视图按重要程度 ≥ 3 且紧急程度 ≥ 3 划分。自然语言示例：`?高 !急 回复客户报价`、`?? !! 调研新方案`。

## 3. Skill 文件

`skills/todosuper/SKILL.md` 是给 AI 客户端的说明文件（YAML frontmatter `name/description` + 中文操作指南），包含：

- 何时用哪个工具、11 个工具参数速查；
- 优先级、日期时间、重复规则和自然语言示例；
- 推荐工作流：先查重再新增、改前先读、删除需明确确认、完成后汇报关键字段；
- 错误处理与隐私边界。

安装：把 `skills/todosuper/` 整个目录复制到 AI 客户端的 skills 目录，或让支持 SKILL.md 的客户端加载该文件；MCP 连接按上一节配置。桌面 zip 的 `skills/todosuper/SKILL.md` 即为同一文件。

## 4. 隐私与数据

- 默认只读写本机 SQLite；无遥测、无云同步。
- 数据与桌面版/uTools 插件共用；在一个客户端完成的任务会立即反映到其它端（以各端刷新周期为准）。
- HTTP token 相当于本机数据访问权，不要截图、提交或发到聊天里；不需要 HTTP 时优先用 stdio。
- 公开仓库和自动化测试使用临时 `--data-dir`，不会修改你的真实待办；删除任务的工具只在被显式调用时执行。

## 5. 验证

```powershell
# 全量 Rust 测试（含 core 的 6 个 MCP 单元测试与 2 个真实进程集成测试）
cargo test --workspace --offline

# 单独运行 MCP 进程集成测试
cargo test -p todosuper-mcp --offline

# 对发布包里的真实 todosuper-mcp.exe 做黑盒验收（仅临时数据目录，结束后自动清理）
python scripts/verify-mcp.py --exe dist\<发布目录>\todosuper-mcp.exe --report docs/mcp-verification.json
```

`apps/mcp/tests/transport.rs` 会启动真实的 `todosuper-mcp.exe`：第一项走 stdio 完整会话并检查落盘的 `todos.db`；第二项走 HTTP，验证无 token/错 token 401、initialize 协议协商、工具调用、通知 202、坏 JSON 400、未知工具 -32602、`/health`，以及 HTTP 创建的任务能被另一个 stdio 进程读到。

`scripts/verify-mcp.py` 是面向发布产物的黑盒冒烟：stdio 下真实 `tools/call` 全部 11 个工具（含双轴 `importance=4, urgency=1` 的创建与只改 `urgency` 的更新、按备注搜索、`limit`、完成幂等、重开、删除、统计等），HTTP 下验证健康检查、Bearer 401、协议协商、通知 202、坏 JSON 400、未知工具 -32602、创建/搜索/完成。结果写入 `docs/mcp-verification.json`（含被测 exe 的 SHA-256、实际调用次数与断言列表），临时目录在 `finally` 中删除，不会碰用户数据库。
