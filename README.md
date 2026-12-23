# TodoSuper

一款用 **Rust** 写的免费 Todo 应用（tao + wry / WebView2，单 exe 约 8.5 MB），同时提供 **uTools 8 插件版**（复用同一套 Rust 后端与 UI，并把 11 个待办工具注册给 uTools AI Agent）。
目标：把 uTools 官方 Todo 的好用之处全部做到，并且原生支持 Agent 调用。

![TodoSuper 浅色](assets/screenshot-light.png)

![TodoSuper 深色](assets/screenshot-dark.png)

## 功能

- 自然语言快速添加：`明天下午3点交报告 #工作 !高 @30m`、`每天`、`每周三`、`2天后`、`工作日` 等
- 视图：今日 / 收件箱 / 计划 / 全部 / 已完成 / 四象限 / 看板 / 日历 / 番茄钟 / 统计
- 清单（项目）与标签、优先级（P0–P4）、到期日 + 时间、提醒、重复规则、预估时长
- 番茄钟专注计时（含休息、统计），统计页查看完成趋势
- 桌面外壳：系统托盘、全局快捷键 `Ctrl+Alt+S` 呼出置顶便签悬浮窗、到期气泡提醒
- 主题：浅色 / 深色一键切换，**原生标题栏与窗口边框随主题变色**（Windows 11 DWM caption/border/text 颜色；Win10 沉浸式暗色）
- 本地 HTTP API（`127.0.0.1` 随机端口）+ SQLite 单文件存储 + 每日自动备份（保留 7 份）
- 纯单色 SVG 图标（`fill="currentColor"`），无输入法表情符号
- uTools 插件版：主界面内嵌同一套 UI、可创建置顶便签小窗、uTools 通知提醒、11 个 AI 工具（`todo_list` / `todo_search` / `todo_get` / `todo_create` / `todo_add` / `todo_update` / `todo_complete` / `todo_reopen` / `todo_delete` / `todo_stats` / `todo_projects`）

## 运行

发行版在 `dist/`（不随仓库提交），运行 `scripts\package.ps1` 可重新生成。解压后双击 `todo-super.exe` 即可：

- `todo-super.exe` 与 `WebView2Loader.dll` **必须放在同一目录**
- 依赖系统自带的 Microsoft Edge WebView2 Runtime（Win10/11 一般已预装）
- 数据目录默认 `%APPDATA%\TodoSuper`（数据库 `todos.db`、`backups/`、`ui/`），可用环境变量 `TODO_SUPER_DATA_DIR` 覆盖，便于绿色便携使用
- 首次启动会在数据目录生成 `ui/` 与 `todos.db`；单实例运行（重复启动会唤醒已有窗口）

## 从源码构建

环境：Windows 10/11 x64、Rust stable（MSVC 或 GNU 工具链均可）、WebView2 Runtime。

```bash
cargo build --release -p todo-super
# 产物：target/release/todo-super.exe（连同 WebView2Loader.dll 一起分发）
```

`apps/ui/*` 在编译期通过 `include_str!` 嵌入 exe，改前端后需要重新 `cargo build`。

## uTools 插件版

插件工程在 [`apps/utools-plugin`](apps/utools-plugin/README.md)，要点：

- 插件内置无窗口后端 `todosuper-server.exe`，默认与桌面版共享 `%APPDATA%\TodoSuper\todos.db`，两端数据互通。
- 支持 uTools 入口指令（`TodoSuper`、`待办`、`待办清单`、`todos` 等）、悬浮便签自定义窗口、uTools 通知提醒与 11 个 AI Agent 工具。
- 打包：`powershell -ExecutionPolicy Bypass -File scripts\build-utools-plugin.ps1`，产物为 `dist\TodoSuper-utools-plugin-0.1.0.zip`（**供官方 uTools 开发者工具导入的源码包**，不是 `.upxs` 离线安装包）。
- 本地加载：安装官方「uTools 开发者工具」后导入 `apps/utools-plugin/plugin.json`，点击「安装（开发模式）」再点「打开」；正式分发需用开发者工具构建 `.upxs` 并发布到插件市场。
- 当前验证（2026-12-23，uTools 8.0.2 真机）：已在官方开发者工具里创建开发项目（应用 ID `zg19zfyx`）、导入 `apps/utools-plugin/plugin.json` 并开发模式安装。主窗口正常渲染、解析并新增自然语言任务；**修复了图标按钮点击与侧栏底部功能按钮被挤压的问题，实测主题切换、设置弹窗、便签创建/新增/勾选完成、提醒轮询调用 `utools.showNotification` 并 ACK 均正常**。主界面截图 [`docs/utools-plugin-main.png`](docs/utools-plugin-main.png)、深色主题 [`docs/utools-plugin-dark.png`](docs/utools-plugin-dark.png)、置顶便签 [`docs/utools-plugin-sticky.png`](docs/utools-plugin-sticky.png)。
- 自动化测试 16 项全部通过（`node --test apps/utools-plugin/tests/plugin.test.js`），包括真实启动无窗口后端、11 个工具全链路、提醒失败重试和本轮两个 UI 回归项。
- **真实 MCP 工具验收（2026-12-23）**：uTools 8.0.2 内置 MCP Server 实际列出全部 **11 个** `todo_*` 工具，并逐一经真实 MCP `tools/call` 调用成功：新增（自然语言与结构化）、列表/过滤、搜索、读取、更新、完成、重开、统计、清单、删除全部通过且清理了测试任务。证据：[`docs/utools-mcp-verification.md`](docs/utools-mcp-verification.md)、[`docs/utools-mcp-tools-list.json`](docs/utools-mcp-tools-list.json)、[`docs/utools-plugin-mcp-tools.png`](docs/utools-plugin-mcp-tools.png)。
- **尚未完成的部分**：Windows 原生通知气泡的目视确认、uTools 内置 AI 助手自然语言自动选择工具的体验验收、官方 `.upxs` 离线包与插件市场上架。目前是本机开发模式可用的工程源码包（配官方开发者工具可本地安装）。

## 仓库结构

```
apps/
  desktop/        Rust 桌面壳（tao + wry）：主窗、便签窗、托盘、提醒、HTTP 服务
  headless/       todosuper-server：无窗口后端（uTools 插件和测试共用）
  ui/             共享前端（原生 HTML/CSS/JS，无框架）
  utools-plugin/  uTools 8 插件工程（preload、便签窗口、AI 工具、运行时、测试）
crates/
  todo-core/      核心库：模型、SQLite Store、自然语言解析、重复规则、导入导出、HTTP API
assets/           icon.ico 与截图
packaging/        安装包内附带的使用说明
scripts/          构建/打包（package.ps1、build-utools-plugin.ps1）/图标/冒烟测试辅助脚本
```

## Roadmap

- [x] Phase 1–2：todo-core 核心库 + HTTP API + 数据持久化/备份
- [x] Phase 3：Rust 桌面壳（主窗 + 便签 + 托盘 + 全局快捷键 + 主题适配）
- [ ] Phase 4：uTools 插件版 —— 工程、11 个 AI 工具、提醒、便签窗口与 14 项自动化测试已完成；**已在官方开发者工具实机导入、开发模式安装并验证主窗口新增任务；待真机验收便签/原生通知/MCP 工具调用，并构建 `.upxs` 离线包**
- [ ] Phase 5：打包与分发（已提供免安装 zip 与一键打包脚本 `scripts/package.ps1`；安装器、自动更新、开机自启设置页待做）
- [ ] **Phase 6：桌面端内置 MCP Server（stdio/HTTP）+ Skill 清单**（uTools 侧 11 个 AI 工具已实现并通过自动化测试；独立桌面端内置 MCP 尚未实现）
  - 内置 MCP Server（stdio 与本地 SSE/HTTP 两种传输，默认仅 127.0.0.1 + token 鉴权）
  - 暴露工具：`todo.list` / `todo.create` / `todo.update` / `todo.complete` / `todo.parse_nl` / `todo.stats` 等，参数与 `/api/*` 对齐
  - 桌面端设置页开关 + 生成客户端配置片段（Claude Desktop / Cursor / uTools 等）
  - Skill 服务：提供标准 skill manifest 与说明文档，让 Agent 了解何时调用、如何用自然语言建任务
  - 可选的变更订阅（新任务/完成事件），便于 Agent 做每日回顾与主动提醒

## 许可

免费使用，MIT License。
