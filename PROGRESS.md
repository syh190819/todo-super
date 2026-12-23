# TodoSuper 开发进度 / 交接记录

更新时间：2026-12-23（北京时间）

## 一句话状态

- **独立 Rust 桌面版**：已可用。核心库、桌面壳、共享 UI、主题、托盘、全局热键、提醒、悬浮便签、番茄钟、导入导出均已实现；最新 release 重新构建通过。
- **uTools 8 插件工程**：代码已完成并通过 14 项自动化集成测试 + 11 个 AI 工具全链路、提醒/重试等测试。**2026-12-23 已在官方 uTools 开发者工具（uTools 8.0.2 真机）创建项目 `zg19zfyx`、导入源码、安装（开发模式）并打开主窗口，实测自然语言新增任务成功**（`写周报 明天 !高 #工作 @30m` → 高 / 明天 / #工作 / 30m）。**尚未生成官方 `.upxs` 离线安装包，也未上架插件市场；便签、原生通知、真实宿主 MCP 工具调用待逐项手测。**
- 最新验证：`cargo test --workspace` 通过（todo-core 5 项 + 集成 4 项，共 9 项）；`node --test apps/utools-plugin/tests/plugin.test.js` 14/14 通过；`cargo build --release -p todo-super` 成功。

## 已完成

### 桌面版（Phase 1–3）
- `crates/todo-core`：SQLite 任务/清单/标签/提醒/重复规则/番茄钟统计、自然语言解析、JSON/Markdown/CSV/ICS 导入导出、HTTP API（token 鉴权、CORS），新增 `/api/reminders/due` 与 `POST /api/tasks/{id}/reminder/ack`。
- `apps/desktop`：tao + wry / WebView2 桌面壳，主窗口、透明置顶便签、托盘、全局快捷键 `Ctrl+Alt+S`、提醒、原生标题栏主题适配、关闭到托盘。
- `apps/ui`：前端无框架；SVG 图标；搜索清空、视图切换重置搜索；重要程度内联下拉；30 秒自动刷新保留草稿；看板/四象限/日历/番茄钟/统计等视图。
- `apps/headless`：`todosuper-server.exe`，共享 UI + API，随机 127.0.0.1 端口，stdout 第一行打印 `{port,token,api,url,pid,data_dir}`，stdin 关闭即退出。

### uTools 插件（Phase 4 工程部分）
目录 `apps/utools-plugin/`：
- `plugin.json`：入口 `TodoSuper`/`TodoSuper待办`/`待办清单`/`待办`/`todos`；声明 11 个 AI 工具及 JSON Schema。
- `preload.js`：启动随包分发的无窗口后端、`registerTool` 注册工具、`utools.createBrowserWindow` 创建置顶便签、`utools.showNotification` 提醒；隐藏插件时保活，kill 时停止后端。
- `lib/runtime.js`：纯 Node 子进程管理（stdout ready 解析、超时、最多 5 次自动重启）、HTTP 客户端、30 秒提醒轮询 + ACK 失败重试。
- `lib/tools.js`：`todo_list/search/get/create/add/update/complete/reopen/delete/stats/projects` 11 个 handler，全部走本地 HTTP。
- `index.html`：启动/加载/错误重试界面，iframe 承载共享 UI。
- `sticky-win.html` + `sticky-preload.js`：透明置顶无边框便签窗口外壳。
- `tests/plugin.test.js`：真实无窗口后端集成测试 14 项。
- 文档：`apps/utools-plugin/README.md`（功能、目录、构建、在本机开发者工具导入步骤、已验证/待验证声明）。
- 打包：`scripts/build-utools-plugin.ps1` 生成 `dist/TodoSuper-utools-plugin-0.1.0.zip`（**源码包，供开发者工具导入；不是 `.upxs`**）；`scripts/package.ps1` 一键重建桌面 zip + 插件源码包；`packaging/desktop-readme.txt`。
- `.gitignore` 忽略 `/apps/utools-plugin/bin/`（由脚本从 `target/release` 复制）。

## 验证记录（2026-12-23）

- `node --test apps/utools-plugin/tests/plugin.test.js`：14 pass / 0 fail（真实启动 `todosuper-server.exe`、隔离数据目录、注册工具、CRUD、重复任务、提醒失败重试、退出）。
- `cargo test --workspace`：9 pass / 0 fail。
- `cargo build --release -p todo-super`：成功；`target/release/todo-super.exe`、`todosuper-server.exe` 约 11:06 重新构建。
- 尚未做：真实 uTools 窗口内导入/点击便签/原生通知/`utools.registerTool` 的真实宿主调用；官方 `.upxs` 构建。

### 真实 uTools 宿主验收（2026-12-23，uTools 8.0.2）

- 官方「uTools 开发者工具」已从插件市场安装并打开；在开发者工具里新建项目（名称 `TodoSuper 待办清单`、描述、开发者 `Shiyh`、平台 Win/macOS/Linux，应用 ID `zg19zfyx`），状态转为「待发布」。
- 导入源码工程 `apps/utools-plugin/plugin.json` → 点「安装（开发模式）」（列表项出现 `dev` 徽标、操作变为「卸载（开发模式）」）→ 点「打开」，TodoSuper 主窗口在 uTools 内正常打开，共享 UI 完整渲染（全部 / 今日 / 收件箱 / 计划 / 已完成 / 四象限 / 看板 / 日历 / 番茄钟 / 统计）。
- 在主输入框输入 `写周报 明天 !高 #工作 @30m` 回车：新增成功，卡片显示「高」优先级下拉、明天到期、`#工作` 标签、30 分钟预估；左侧「全部 1 / 今日 1 / 收件箱 1 / 计划 1」和标签「工作 1」同步更新。实机截图存 `docs/utools-plugin-running.png`。
- 仍未手测：悬浮便签按钮/`utools.createBrowserWindow`、uTools 原生通知、11 个 `todo_*` 工具在 uTools 宿主里的注册与调用（自动化测试已覆盖逻辑）；未做 `.upxs` 打包/发布。
- 本机 uTools 自动化备忘（仅环境记录）：Alt+Space 显示位置跟随鼠标；窗口可见后用 `mcp__windows-mcp__Click` 绝对坐标点击，中英文输入用 `SendKeys`/unicode `SendInput`，文件选择框可用 `mcp__windows-mcp__Shortcut("enter")` 提交；uTools 隐藏/失焦后再操作前需重新显示并重新取窗口矩形。

## 本机环境备忘（仅这台机器）

- 工作目录 `D:\Documents\deepseek-harness\default-workspace\todo-super`；远端 `https://github.com/syh190819/todo-super.git`。
- Rust 工具链不在系统 PATH：`RUSTUP_HOME=..\.tools\rustup`、`CARGO_HOME=..\.tools\cargo`、PATH 前置 `..\.tools\cargo\bin` 与 `..\.tools\mingw\mingw64\bin`；用 `x86_64-pc-windows-gnu` 工具链，`cargo.exe` 用 `..\.tools\cargo\bin\cargo.exe`（系统默认 `cargo` 是 MSVC 缺少 link.exe）。
- Cargo 依赖经 `.cargo/config.toml` 指向本机 `http://127.0.0.1:18443/index/`；构建前启动 `python scripts/serve_mirror.py 18443`（后台任务）。沙盒下 `%TEMP%` 不可写，cargo/gcc 需设 `TEMP=TMP=TMPDIR=todo-super\.tmp\cargo-tmp`，否则 dlldtool/rustc 报 Permission denied。
- `dist/`、`target/`、`.tmp/`、`.cargo/`、`scripts/env.sh`、`scripts/serve_mirror.py`、`scripts/fetch_crates.py` 均被 `.gitignore` 忽略，不提交。
- 桌面数据默认 `%APPDATA%\TodoSuper`（`todos.db`、`backups/`、`ui/`），环境变量 `TODO_SUPER_DATA_DIR` 覆盖。uTools 插件默认共享同一数据目录；测试用 `.tmp/utools-test-*`。
- 本机 uTools 8.0.2 正在运行（`%LOCALAPPDATA%\Programs\utools\uTools.exe`）；插件市场搜不到已安装的「uTools 开发者工具」。uTools UI 自动化只能坐标点击（mcp__windows-mcp__Screenshot 1920×617 归一化，物理坐标≈×2.333；uTools 搜索框物理坐标约 [1280,449]）。搜索输入用 SendKeys/剪贴板粘贴成功，但本次未能成功安装开发者工具。
- 控制台输出 mcp__windows-mcp 截图很大；Done 之后不要用 Snapshot 整树。

## 下一步（按优先级）

1. **继续真机手测 uTools 插件**：主窗口加载 + 新增任务已验证；还差便签窗口位置/透明/置顶、原生通知、MCP 工具实际调用（可在开发者工具打开「MCP 工具测试」），修复发现的宿主差异（如 `createBrowserWindow` 的 preload 路径、`stickyWin` 返回对象、`webPreferences.preload` 相对路径、`showNotification` 实际表现）。
2. 用开发者工具生成 `.upxs` 离线安装包并放进 `dist/`。
3. 若继续产品化：安装器/自动更新、独立桌面端内置 MCP Server + Skill（Phase 6）、重要程度 `?` 与紧急程度 `!` 双轴模型（用户 12-18 确认，尚未实现，目前仍是单 priority）。
4. 竞品对比（uTools 官方 Todo 功能差异）可作为后续文档，不影响现有工程。

## 已知待办 / 待确认

- 真实 uTools 宿主的主窗口与新增任务已验收；便签、原生通知、MCP 工具调用与 `.upxs` 仍未验收（见上）。
- 插件二进制路径写死 `bin/todosuper-server.exe`（Windows x64）；macOS/Linux 需按平台重命名/重编译后端。
- `uTools` 隐藏后约 3 分钟插件进程可能被回收；当前靠 onPluginOut(isKill) 停止后端，若宿主在回收前不调用 isKill，子进程依赖 stdin 关闭自动退出（todosuper-server 已实现 stdin 关闭退出）。
- README 中“uTools 侧 11 个 AI 工具已可用”应理解为工程实现 + 自动化测试通过，真实宿主尚待验证。
