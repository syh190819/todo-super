# TodoSuper 开发进度 / 交接记录

更新时间：2026-12-23（北京时间）

## 一句话状态

- **独立 Rust 桌面版**：已可用。核心库、桌面壳、共享 UI、主题、托盘、全局热键、提醒、悬浮便签、番茄钟、导入导出均已实现；同日重新构建并打包通过（最新 UI 修复已进包，但该修复后未再单独手测桌面窗口）。
- **uTools 8 插件工程**：工程与自动化测试完成，并在官方 uTools 8.0.2 真机以开发模式验收了主窗口、自然语言新增、主题切换、设置弹窗、置顶便签创建/新增/勾选完成、提醒轮询调用 `utools.showNotification` 并 ACK，以及 **11/11 个 AI/MCP 工具在真实宿主 MCP Server 中注册并被成功调用**。**尚未生成官方 `.upxs` 离线安装包，也未上架插件市场；本地可通过官方开发者工具导入源码并安装（开发模式）。**
- 最新验证：`cargo test --workspace` 9 项通过；`node --test apps/utools-plugin/tests/plugin.test.js` 16/16 通过；`cargo build --release -p todo-super -p todosuper-server` 成功；免安装包与插件源码包已重建。

## 已完成

### 桌面版（Phase 1–3）

- `crates/todo-core`：SQLite 任务/清单/标签/提醒/重复规则/番茄钟统计、自然语言解析、JSON/Markdown/CSV/ICS 导入导出、HTTP API（token 鉴权、CORS）；含 `/api/reminders/due` 与 `POST /api/tasks/{id}/reminder/ack`。
- `apps/desktop`：tao + wry / WebView2 桌面壳，主窗口、透明置顶便签、托盘、全局快捷键 `Ctrl+Alt+S`、提醒、原生标题栏主题适配、关闭到托盘。
- `apps/ui`：纯原生前端、内联 SVG 图标；搜索清空、视图切换重置搜索、重要程度内联下拉、30 秒自动刷新保留草稿；看板/四象限/日历/番茄钟/统计等视图；主题切换与原生标题栏/窗口边框主题适配。
- `apps/headless`：`todosuper-server.exe`，共享 UI + API，随机 `127.0.0.1` 端口，stdout 第一行打印 `{port,token,api,url,pid,data_dir}`，stdin 关闭即退出。

### uTools 插件（Phase 4 工程部分）

目录 `apps/utools-plugin/`：

- `plugin.json`：入口 `TodoSuper`/`TodoSuper待办`/`待办清单`/`待办`/`todos`；声明 11 个 AI 工具及 JSON Schema。
- `preload.js`：启动随包分发的无窗口后端、把主 iframe URL 标记 `embed=utools`、`registerTool` 注册工具、`utools.createBrowserWindow` 创建置顶便签（兼容 uTools 把 Event 传给回调而其返回值为窗口对象的行为）、`utools.showNotification` 提醒；隐藏插件时保活，kill 时停止后端。
- `lib/runtime.js`：纯 Node 子进程管理（stdout ready 解析、超时、最多 5 次自动重启）、HTTP 客户端、30 秒提醒轮询 + ACK 失败重试。
- `lib/tools.js`：`todo_list/search/get/create/add/update/complete/reopen/delete/stats/projects` 11 个 handler，全部走本地 HTTP。
- `index.html`：启动/加载/错误重试界面，iframe 承载共享 UI。
- `sticky-win.html` + `sticky-preload.js` + `lib/sticky.js`：透明置顶无边框便签窗口外壳，内嵌共享 `sticky.html`。
- `tests/plugin.test.js`：真实无窗口后端集成测试 + 清单/静态回归，共 16 项。
- 文档：`apps/utools-plugin/README.md`（功能、目录、构建、导入步骤、已验证/待验证声明）。
- 打包：`scripts/build-utools-plugin.ps1` 生成 `dist/TodoSuper-utools-plugin-0.1.0.zip`（**源码包，供开发者工具导入；不是 `.upxs`**）；`scripts/package.ps1` 一键重建桌面 zip + 插件源码包并复制最新后端到插件 `bin/`。
- `.gitignore` 忽略 `/apps/utools-plugin/bin/`、`.tmp/`、`target/`、`dist/` 等构建/测试产物。

### 本轮修复（真机发现）

- **图标按钮点不动**：SVG 图标重做后，点击事件目标是 `<svg>`/`<path>` 而非按钮本身；`apps/ui/app.js` 中 `btn-new-project`、`btn-settings`、`btn-theme`、`btn-refresh`、`btn-sticky` 全部改为 `e.target.closest('#...')`。
- **uTools 802×818 窗口里侧栏底部按钮被挤出可视区**：`apps/ui/style.css` 改为 `.sidebar { overflow: hidden }`、`#nav { flex:1 1 auto; min-height:0; overflow-y:auto }`、`.side-foot { flex:none }`，仅导航区滚动，便签/主题/设置按钮固定在底部。回归测试已补。
- **主页面未带 `embed=utools`，便签按钮直接发出无宿主接收的 IPC**：`preload.js` 新增 `mainFrameUrl(info)`，`getState()` 返回带 `embed=utools` 的 URL；补对应单测。
- **便签窗口回调拿不到期望对象**：`ensureSticky` 兼容 `utools.createBrowserWindow` 返回窗口对象但回调首参为 Event 的情况，保留宿主返回窗口引用并发送 `init`。真机创建、置顶、透明、输入、勾选已验证。

## 验证记录（2026-12-23）

### 自动化

- `node --test apps/utools-plugin/tests/plugin.test.js`：**16 pass / 0 fail**（真实启动 `todosuper-server.exe`、隔离数据目录、注册工具、11 工具全链路、重复任务、提醒失败重试、停止；以及 `embed=utools` URL 与图标按钮/侧栏布局静态回归）。
- `cargo test --workspace`：**9 pass / 0 fail**。
- `cargo build --release --offline -p todo-super -p todosuper-server`：成功（仅 dead_code/unused 警告）。最新 `target/release/todo-super.exe` 约 8.5 MB，`todosuper-server.exe` 约 5.5 MB。
- `scripts/package.ps1`（使用仓库根 `.tools` 工具链、离线）成功生成：
  - `dist/TodoSuper-0.1.0-win-x64.zip` — 3,101,052 bytes，SHA256 `5FEFDAD38E601F6E96AC9FD9EDA98B0A3B88FE5D2D0B080CB1F382A867CA8DED`；解压包含 `todo-super.exe`、`WebView2Loader.dll`、`README.txt`。
  - `dist/TodoSuper-utools-plugin-0.1.0.zip` — 2,262,462 bytes，SHA256 `8FB07A0DF3E071B1EDB4F0399E7572EC95AFC50CFB7452693513525245B125F0`；解压包含插件源码与 `bin/todosuper-server.exe`，不含测试数据/调试日志。
  - `dist/` 在 `.gitignore` 中，不从 Git 拉取；每次 `scripts/package.ps1` 可重建（哈希会随构建时间变化）。

### 真实 uTools 宿主验收（uTools 8.0.2，官方 uTools 开发者工具）

- 官方开发者工具从插件市场安装并打开；新建开发项目（名称 `TodoSuper 待办清单`、开发者 `Shiyh`、应用 ID `zg19zfyx`）。导入 `apps/utools-plugin/plugin.json` →「安装（开发模式）」→「打开」。
- **主界面与新增**：共享 UI 完整渲染；输入 `写周报 明天 !高 #工作 @30m` 回车后新增成功，卡片显示高优先级、明天到期、`#工作`、30 分钟预估。早期截图 `docs/utools-plugin-running.png`。
- **修复后复测**：在 802×818 的 uTools 插件窗口，底部三个 SVG 按钮完整可见且可点。点击主题按钮成功切到深色并弹 toast；点击设置打开模态；再点便签成功创建独立窗口。截图：`docs/utools-plugin-main.png`（浅色修复后）、`docs/utools-plugin-dark.png`（深色）、`docs/utools-plugin-sticky.png`（便签）。
- **便签全链路**：`utools.createBrowserWindow('sticky-win.html', …)` 成功创建 340×430 独立置顶窗，边角透明显示桌面，标题「待办便签」，无任务时显示空态；在便签输入 `uTools便签验收任务 今天 #验收` 回车即出现在便签列表；点击勾选框后从便签消失，API 查到 `status=done`、`completed_at` 与标签已落库。说明 uTools 宿主窗口 → sticky preload → iframe → 共享 UI → Rust 后端真正联通。
- **提醒**：创建 3 条当天到期、提前 0 分钟的测试任务，观察后端 `/api/reminders/due?within=0` 被轮询后，插件回调 `utools.showNotification` 完成并 ACK 成功，最终 3 条均 `reminded=true`（失败重试后全部 ACK，无重复提醒），随后清理测试任务。**未目视确认 Windows 通知气泡最终展示**（本机通知设置可能隐藏）；可确认的是真实宿主进程中调用与 ACK 链路已执行。`showNotification(body, clickFeatureCode)` 参数与官方文档一致，`clickFeatureCode='todo'` 对应 `plugin.json.feature.code`。
- **真实宿主 MCP 验收（2026-12-23 13:30–13:36）**：重新在开发者工具点「安装（开发模式）」后，uTools 内置 MCP Server（`http://127.0.0.1:3501/mcp`）的 `tools/list` 返回全部 11 个 `utools_plugin_dev_z6192fyx_todo_*` 工具。随后通过真实 MCP `tools/call` 逐个调用：`todo_add` 自然语言新增、`todo_list`（含 tag/due_on 过滤）、`todo_search`、`todo_update`、`todo_get`、`todo_complete`、`todo_reopen`、`todo_create`（结构化）、`todo_stats`、`todo_projects`、`todo_delete`；两次新建的验收任务均删除，最终只剩原有「写周报」。完整记录见 `docs/utools-mcp-verification.md`，真实工具声明导出 `docs/utools-mcp-tools-list.json`，开发者工具「MCP 工具测试」页面截图 `docs/utools-plugin-mcp-tools.png`。uTools 界面中开发者工具该页同样列出全部 11 个工具。
- **尚未完成**：`.upxs` 离线安装包与商店上架；让 uTools 内置 AI 助手以自然语言自动选择并调用工具（插件侧工具注册与真实 MCP 调用已经验证，AI 的选工具行为属于宿主/模型）；桌面版最新修复后的二次实机交互；正式 Windows 通知气泡目视确认。

## 本机环境与操作备忘（仅这台机器）

- 工作目录 `D:\Documents\deepseek-harness\default-workspace\todo-super`；远端 `https://github.com/syh190819/todo-super.git`。
- 工具链在 `D:\Documents\deepseek-harness\default-workspace\.tools`：`RUSTUP_HOME=.tools\rustup`、`CARGO_HOME=.tools\cargo`、PATH 前置 `.tools\cargo\bin` 与 `.tools\mingw\mingw64\bin`；使用 `x86_64-pc-windows-gnu`。系统默认 `cargo` 可能指向缺少 link.exe 的 MSVC。
- Cargo 依赖经 `.cargo/config.toml` 指向本机镜像 `http://127.0.0.1:18443/index/`；构建前启动 `scripts/serve_mirror.py 18443` 或使用 `CARGO_NET_OFFLINE=true`。`TEMP/TMP/TMPDIR` 指向可写的 `.tmp\cargo-tmp`，避免 `%TEMP%` 权限问题。
- `.tmp/`、`target/`、`dist/`、`.cargo/`、`scripts/env.sh`、`scripts/serve_mirror.py`、`scripts/fetch_crates.py` 都被忽略，不提交。
- 桌面数据默认 `%APPDATA%\TodoSuper`（`todos.db`、`backups/`、`ui/`），环境变量 `TODO_SUPER_DATA_DIR` 覆盖。uTools 开发模式插件默认把数据放在 `apps/utools-plugin/bin/TodoSuperData`；如需与桌面共享，注意设置 `TODO_SUPER_DATA_DIR` 或统一数据目录。测试用 `.tmp/utools-test-*`。
- 本机 uTools 8.0.2 路径 `%LOCALAPPDATA%\Programs\utools\uTools.exe`。重启后开发模式安装可能消失，需在开发者工具里重新安装（开发模式）再打开。替换 `bin/todosuper-server.exe` 前必须结束所有 uTools 与 `todosuper-server` 进程，否则文件被占用；`package.ps1` 会自动处理。
- uTools 窗口隐藏可用 Alt+Space 切换；Alt+Space 是系统全局热键，可让它在鼠标所在屏出现。坐标点击用物理坐标（GetWindowRect，DPI-aware）；中文输入用 unicode `SendInput`，不要用 mcp Type 输中文。纯截图/取色用 PIL `ImageGrab.grab(all_screens=True)` 再按窗口 rect 裁剪，比 PrintWindow 更真实。辅助脚本在 `.tmp/`（不提交）。Done。

## 下一步（按优先级）

1. 在 uTools 开发者工具里「构建离线安装包」生成 `.upxs`，放入 `dist/` 并在本机安装验证；之后才谈上架插件市场（需要官方工具/账号，当前未完成）。
2. 独立桌面端内置 MCP Server（stdio/HTTP）+ Skill（Phase 6）；安装器/自动更新/开机自启；重要程度 `?` 与紧急程度 `!` 双轴模型（用户已确认方向，尚未实现）。
3. 可选：正式 Windows 通知气泡目视确认；uTools 内置 AI 助手自然语言选工具的体验验收；产品化文档/竞品对比。

## 已知限制 / 待确认

- 插件内后端路径为 `bin/todosuper-server.exe`（Windows x64）；macOS/Linux 需按平台编译/重命名后端。
- uTools 隐藏后约 3 分钟插件进程可能被回收；当前在 `onPluginOut(isKill)` 停止后端，且后端实现 stdin 关闭自动退出作为兜底。
- 原生通知是否显示受 Windows 通知设置影响；代码只保证 `showNotification` 被调用后 ACK，避免重复提醒。若系统不显示气泡，应用内到点标记与便签仍可用。
- 免安装 zip 未做代码签名；Windows SmartScreen 可能提示未知发布者。需要用户点击「更多信息 → 仍要运行」。
- README/插件 README 中关于“已验证”的范围以本文件为准：真实宿主已验证主流程、便签、主题/设置按钮、提醒 ACK，以及 11/11 个 MCP 工具被真实 MCP Server 列出并调用成功；不包含 `.upxs`、商店上架，也不等同于验证了 uTools 内置 AI 助手自动选择工具的体验。
