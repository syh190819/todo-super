# TodoSuper 开发进度 / 交接记录

更新时间：2026-12-18 17:53（北京时间，收工快照）

## 一句话状态

Rust 独立桌面版（Phase 1–3）已经能用并完成过实机验证；uTools 插件（Phase 4）目前只完成了官方文档/API 调研和架构设计，**还没有开始写插件代码**。本轮最后两项用户反馈（搜索清空/切页重置、任务重要程度直接可改 + 中文优先级语法）已写入源码并通过编译/单元测试，但**新版 UI 尚未重新做实机点击验收**。

## 本轮已完成并提交的代码

### 之前阶段（本次一并入库）
- `crates/todo-core`：SQLite 任务/清单/标签/提醒/重复规则/番茄钟统计、自然语言解析、JSON/Markdown/CSV/ICS 导入导出、HTTP API（token 鉴权、CORS）。
- `apps/desktop`：独立 Rust 桌面小应用（tao + wry / WebView2）：主窗口、置顶透明便签、托盘、全局快捷键 `Ctrl+Alt+S`、提醒、原生标题栏主题适配。
- `apps/headless`：`todosuper-server.exe`，服务共享 UI + API（随机 127.0.0.1 端口，stdout 第一行打印 `{port,token,api,url,pid,data_dir}`），**stdin 关闭即退出**；`--keep-alive` 可常驻。它就是给 uTools 插件准备的本地后端。
- `使用手册.md`：面向用户的中文使用说明。
- 桌面版近期修复（来自用户 16:00 左右两条反馈，已实机验证过旧构建）：
  1. 默认视图改为「全部」；侧栏顺序调整：全部 / 今日 / 计划 / 收件箱 / 已完成 …；自然语言快添、看板、日历、四象限视图都能用同一套快速添加框（不再只有部分视图有）。
  2. 每 30 秒自动刷新不再冲掉输入框草稿：`state.quickDraft` + 重渲染后恢复焦点/选区；正在输入、弹窗打开、输入法 composition 时暂停自动刷新。
  3. 全部/看板/四象限等界面全部换成单色 SVG 图标，不再依赖 emoji 字体；新增 `ICON_PATHS` / `svgIcon()`。
  4. 深色/浅色主题同步到 WebView 外框、标题栏和图标配色；Windows 窗口关闭时最小化到托盘（可在托盘退出）。
  5. 任务列表支持排序/重排等既有能力；保留之前页面的撤销提示、番茄钟、统计等。

### 收工前这一轮（最新，约 17:50–17:52）
- **搜索框**
  - `index.html`：新增 `#search-clear` 清空按钮（有内容才显示，无内容 `hidden`）。
  - `app.js`：`syncSearchUI()` / `clearSearch()`；点击 × 或聚焦搜索框按 `Esc` 可清空并立即重取当前视图；切换左侧视图、按 `1–5` 快捷键、点击标签、桌面便签唤醒的快速添加/跳转、手动刷新（按钮 / F5，含 `refresh()`）都会清空搜索。
  - 修复搜索原先只在部分视图生效的问题：新增 `filterBySearch()`，在视图自有过滤之后统一做大小写不敏感匹配（标题 / 备注 / 标签 / 清单名），全部、已完成、今日、四象限、看板、日历等视图一致。
  - 每 30 秒自动刷新仍保留当前搜索与草稿。
- **重要程度（优先级）**
  - 任务卡片标题前的优先级徽标改为内联 `<select class="prio-flag">`，默认显示「不重要」，点击即可在 不重要 / 低 / 中 / 高 / 紧急 之间切换，保存时 PATCH `/api/tasks/{id}` `{priority}` 并刷新；0 不再隐藏。
  - 编辑弹窗字段由「优先级」改名为「重要程度」，选项统一为「不重要 / 低 / 中 / 高 / 紧急」；四象限副标题注明「重要 = 高 / 紧急」。
  - `crates/todo-core/src/nl.rs`：快速添加现在真正支持界面提示里一直宣传的 `!低 !中 !高 !急`（含全角 `！`），并保留裸感叹号 `!`(中) `!!`(高) `!!!`(紧急) 的旧行为；新增 2 个单元测试。
  - `style.css`：新增优先级下拉与搜索清空按钮的样式（含暗色适配基础）。

### 验证情况
- `node --check apps/ui/app.js` 通过。
- `cargo test -p todo-core --offline`：5 passed, 0 failed（含新增的中文优先级测试）。
- `cargo build --release -p todo-super -p todosuper-server --offline` 成功（target/release 下两个 exe 均为 17:52 新产物）。
- **未完成**：新构建尚未复制进 `dist/`，也没有重新启动桌面程序做点击验证。

## 本机环境备忘（仅这台机器需要）

- 工作目录：`D:\Documents\deepseek-harness\default-workspace\todo-super`；远端：`https://github.com/syh190819/todo-super.git`。
- Rust 工具链与依赖不在系统 PATH：`RUSTUP_HOME=..\.tools\rustup`，`CARGO_HOME=..\.tools\cargo`，PATH 加 `..\.tools\cargo\bin` 和 `..\.tools\mingw\mingw64\bin`；本机可加 `--offline` 构建。`.cargo/config.toml` 等机器配置被 `.gitignore` 忽略（换电脑重新 `cargo build --release` 即可，联网拉依赖）。
- 运行产物：`target/release/todo-super.exe`（需与 `WebView2Loader.dll` 同目录）、`target/release/todosuper-server.exe`。`dist/`、`target/`、`notes/`、`.tmp/` 不进 Git。
- 桌面数据默认 `%APPDATA%\TodoSuper`（`todos.db`、`backups/`、`ui/`），环境变量 `TODO_SUPER_DATA_DIR` 可覆盖；冒烟测试用 `.tmp/ui-test-data`，不要动用户数据目录 `dist/TodoSuper-0.1.0-win-x64/TodoSuperData`，本次修复前已备份至 `.tmp/user-data-backup-1659`。
- 本会话受控桌面以 Low Integrity 运行 Rust 进程，导致托盘/计划任务注册受限（lasterr=5）；这是本会话环境限制，普通双击运行需在目标机另行确认。`windows-mcp` 的 `Snapshot(use_ui_tree=true)` 会把 DSH 整页无障碍树带出来，非常大，应改用轻量 screenshot 或避免整树抓取。

## 下一步：Phase 4 uTools 插件（可从零开始实现）

已查证官方文档（2026-12 在线版）要点：
- `plugin.json`：`main`（html 相对路径，必需）、`logo`（必需）、`preload`（CommonJS，Node.js v20.19.1）、`features[{code,cmds,description?,icon?}]`（至少 1 个 feature、1 条功能指令，最多 5 条/功能）、`tools{name:{description,inputSchema,outputSchema?}}`（AI Agent 工具，必须先声明再用 `utools.registerTool(name, handler)` 注册）。指令支持中文/拼音；匹配指令类型 regex/over/img/files/window。
- 主界面 preload 可用 Node 原生模块（fs/child_process 等）与 Electron 渲染 API、uTools API。向页面暴露 `window.services`/自定义命名空间，但不要直接暴露 `child_process` 等原始对象。
- 自定义窗口：`utools.createBrowserWindow(urlOrRelPath, opts, cb)`，基于 Electron BrowserWindow；透明置顶小窗典型配置 `frame:false, transparent:true, alwaysOnTop:true, skipTrailing?, skipTaskbar:true, hasShadow:false, show:false`，回调里 `win.show(); win.setAlwaysOnTop(true,'screen-saver')`；主界面→子窗用 `win.webContents.send()`，子窗→父窗用 `utools.sendToParent(channel,data)`；自定义窗口 preload 用 `ipcRenderer.on`。官方提醒：不要让 `onPluginOut` 关闭自定义窗口；uTools 主窗口隐藏后插件进程可能约 3 分钟后被回收。

推荐实现方案（尚未编码）：
1. 新建 `plugins/utools/`（如 `plugins/utools/plugin.json`、`logo.png`、`preload.js`、`index.html`、`sticky.html`、`assets/`、可执行后端 `bin/todosuper-server.exe` 或安装时复制）。
2. `preload.js`：用 `child_process.spawn` 启动随插件分发的 `todosuper-server.exe`，保持 stdin pipe；读取 stdout 第一行 JSON 得到 `api / token / url / data_dir`；通过 `window.todoSuperHost` 暴露 `getInfo()` 等最小接口。插件退出/进程结束时子进程自动退出（或显式 kill）。uTools 端与桌面版共享同一数据目录与 token 约定：`TODO_SUPER_DATA_DIR` 可指定单独 uTools 数据目录，或直接共用默认数据实现互通。
3. 主窗口：加载 uTools 插件本地 `index.html`，或直接重定向/嵌入 `http://127.0.0.1:{port}/?api=http://127.0.0.1:{port}&token=...`（共享 UI 已支持 `?api=&token=` 取数）。最简单是 preload 起后端后 `location.replace(info.url + '&view=all')` 或 `<iframe>`；注意本地页面与 http 混合内容/跨域（API 已允许 `Access-Control-Allow-Origin: *`，token 走 `x-todo-token` 或 query）。
4. 悬浮便签：`utools.createBrowserWindow` 加载 `/sticky.html?api=...&token=...`（共享 UI 内嵌 sticky 页面，已有独立便签 HTML）或插件本地 sticky 页；透明置顶、无边框、可拖动；主窗通过 IPC/HTTP 同步显示/隐藏。托盘/全局热键属于 uTools 宿主能力，桌面独立版已有。
5. 提醒/番茄钟：uTools 端可直接用核心 `/api/*` 数据；提醒可用 `utools.showNotification` 或插件 `schedule` API（查 `api-reference/events`、`schedule` 文档），或依赖核心里已有提醒字段由宿主轮询。
6. AI/MCP：`plugin.json.tools` + preload `utools.registerTool()` 声明 `todo_list / todo_create / todo_update / todo_complete / todo_parse / todo_stats` 等，handler 用 Node `http` 调本地 `/api/*`。新版 uTools 8 官方另有 MCP 集成文档（`/docs/development/mcp.html`），待实现前再核对。
7. 打包：把 `todosuper-server.exe` + WebView2 无关的插件目录打包为 `.upx`（uTools 开发者工具上传/打包）或本地目录加载；`todosuper-server` 已无 GUI 依赖，体积约 5.5 MB。

完成后做 Phase 5（安装包/开机自启/自动更新）与 Phase 6（独立版 MCP/Skill）。注意本轮收工时间紧，uTools 实机加载、截屏验收均未做，不能写成已交付。

## 下一版产品方向（用户 17:58 确认，待实现）

- 用户觉得用 `?` 表示**重要程度**、用 `!` 表示**紧急程度**的方向不错。这对应艾森豪威尔四象限的两条独立轴：重要性（例如 `?` / `??` / `???` 或 1–4 级）与紧急性（`!` / `!!` / `!!!` 或 1–4 级），而不是现在单一 `priority` 同时承担两件事。
- 当前代码状态：数据库/API/UI 仍只有单个 `priority` 字段（0–4）；`!低 !中 !高 !急` 和裸 `! !! !!!` 在 394035f 中仍映射到这个 `priority`；四象限目前是「优先级 ≥ 3 视为重要，到期/逾期或高优先级视为紧急」的近似。尚未实现双轴模型，也没有改 schema。
- 恢复开发时建议：先加 `importance`/`urgency` 字段与迁移（保留旧 `priority` 兼容或按规则回填），再定义快捷添加语法（`?` 系列=重要，`!` 系列=紧急），最后让四象限直接读两轴、任务卡片分别展示并可编辑；需同步更新使用手册并回归旧的 `!高` 等语法或给出迁移说明。

## 已知待办 / 待确认

- 新版 UI（搜索清空 + 重要程度下拉 + `!高` 解析）尚需重新启动桌面端实机点测并重新打包 `dist/TodoSuper-0.1.0-win-x64.zip`。
- 使用手册中优先级字段名称、搜索行为可同步更新为「重要程度」「刷新/切换视图会清空搜索，Esc/× 也可清空」。
- 之前 uTools 图标调研阶段对「uTools 官方 Todo 插件」的公开对比资料未完全查清，若需要再做竞品差异表。
