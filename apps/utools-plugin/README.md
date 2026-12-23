# TodoSuper · uTools 插件版

这是 TodoSuper 的 uTools 8 插件工程（Windows x64）。它复用桌面版的 Rust 核心和整套 UI：插件里的 `preload.js` 会启动随包分发的 `bin/todosuper-server.exe`（无窗口的本地 HTTP 服务），再把页面嵌入 uTools 插件窗口。uTools 侧只负责宿主能力（入口、窗口、通知、AI 工具注册），业务逻辑、SQLite 数据和界面都和桌面版共用。

## 功能

- **完整待办界面**：与桌面版同一套 `apps/ui`（编译期已嵌入 `todosuper-server.exe`），包含全部 / 今日 / 计划 / 收件箱 / 已完成、四象限、看板、日历、清单与标签、搜索、统计、番茄钟、导入导出等。
- **悬浮便签**：在页面里通过 `postMessage({type:'ts-toggle-sticky'})` 或主界面按钮，经 preload 调 `utools.createBrowserWindow('sticky-win.html', …)` 创建透明置顶小窗；小窗内用 iframe 加载共享的 `sticky.html`，可隐藏、重新打开，并与主界面共用同一后端。
- **提醒**：后台每 30 秒请求 `/api/reminders/due?within=0`；到期任务通过 `utools.showNotification` 弹出，成功后才 ACK，失败下次重试。uTools 只把插件隐藏（`onPluginOut(false)`）时后台继续运行；真正退出插件（`onPluginOut(true)`）时结束后台进程。
- **11 个 AI Agent 工具**：在 `plugin.json.tools` 中声明，由 preload 调 `utools.registerTool(name, handler)` 注册，处理器走本地 HTTP API。`todo_list`、`todo_search`、`todo_get`、`todo_create`、`todo_add`（自然语言）、`todo_update`、`todo_complete`、`todo_reopen`、`todo_delete`、`todo_stats`、`todo_projects`。错误以 `{ok:false,error}` 返回给 Agent。
- **数据共享**：默认不设置 `TODO_SUPER_DATA_DIR`，后端按与桌面版相同的规则解析数据目录（通常是 `%APPDATA%\TodoSuper\todos.db`）；在 uTools 里新增的任务，桌面版直接可见，反之亦然。可用环境变量 `TODO_SUPER_DATA_DIR` 指向其他目录。

## 目录

```
plugin.json          清单：入口、功能指令、11 个 AI 工具声明
index.html           插件主页面（加载状态 / 错误重试 / iframe 承载共享 UI）
preload.js           uTools 桥接：启动后端、注册工具、便签窗口、通知
sticky-win.html      便签自定义窗口外壳
sticky-preload.js    便签窗口 preload
lib/runtime.js       纯 Node 运行时：子进程管理、HTTP 客户端、提醒轮询
lib/tools.js         11 个工具的 handler 与本地 HTTP client
logo.png             256×256 插件图标（与桌面版同源生成）
bin/todosuper-server.exe   构建时由脚本放入（不提交到 Git）
tests/plugin.test.js 自动化集成测试（node:test）
```

## 构建与打包（开发源码包）

在仓库根目录：

```powershell
# 1. 编译无窗口后端
cargo build --release -p todosuper-server

# 2. 把后端放进插件 bin/，并生成 dist\TodoSuper-utools-plugin-0.1.0.zip
powershell -ExecutionPolicy Bypass -File scripts\build-utools-plugin.ps1
```

也可以运行一键脚本 `scripts\package.ps1`：它会依次构建 `todo-super` 和 `todosuper-server`，重新打桌面免安装 zip，再调用上面的脚本生成 uTools 插件源码包。

生成的 zip 是**给官方开发者工具导入的工程源码包**，不是可直接双击安装的 `.upxs`。`.upxs` 只能由官方「uTools 开发者工具」构建并签名。

## 在 uTools 8 里本地加载

1. 在 uTools 插件市场安装官方 **uTools 开发者工具**。
2. 打开开发者工具 → 新建项目，然后「导入源码工程」，选择本目录的 `apps/utools-plugin/plugin.json` 文件（不是整个目录）。
3. 在开发者工具里点击「安装（开发模式）」，再点击「打开」；主界面会先显示“正在启动待办后台…”，就绪后出现 TodoSuper。
4. 在 uTools 主输入框输入 `TodoSuper`、`待办`、`待办清单`、`todos` 等指令即可打开；输入 `工具 AI Agent` 或通过 uTools 的 AI 功能即可看到 11 个 `todo_*` 工具。
5. 正式分发时，用开发者工具的“构建离线安装包”生成 `.upxs` 再交给用户本地安装。

> 提示：uTools 开发者工具要求修改 `preload.js` 后完全退出插件再运行才会重新加载。若开发者工具里出现 “找不到后台程序”，请先执行上面的构建脚本，确认 `bin\todosuper-server.exe` 存在。

## 测试

```powershell
node --test apps/utools-plugin/tests/plugin.test.js
```

测试不依赖真实 uTools：用真实 `todosuper-server.exe` 进程验证清单完整性、启动与隔离数据目录、假 uTools 注册全部工具、工具全链路（list/search/get/create/add/update/complete+重复任务/reopen/reminders+失败重试/delete/stop）、便签 URL 与提醒文案构造。当前结果：**14 项全部通过**（2026-12-23）。Rust 工作区 `cargo test --workspace`：核心 9 项全部通过。

## 已验证与待验证

- 已验证（自动化）：后端进程启动/退出、11 个工具注册与调用、提醒 ACK 与失败重试、清单/logo 检查。
- 已验证（静态）：`node --check` preload/index/sticky；Rust 两套二进制 release 构建成功。
- 已验证（真实 uTools 8.0.2，2026-12-23）：在官方 uTools 开发者工具里创建开发项目（应用 ID `zg19zfyx`）、导入 `plugin.json`、安装开发模式并打开主窗口；输入 `写周报 明天 !高 #工作 @30m` 后成功创建任务，界面正确显示高优先级、明天到期、`#工作` 标签和 30 分钟预估。实机截图：[`docs/utools-plugin-running.png`](../../docs/utools-plugin-running.png)。
- 待真机手测：悬浮便签窗口 `utools.createBrowserWindow`、uTools 原生通知，以及 11 个 `todo_*` 工具在 uTools 宿主内的注册和调用（这些目前仅有自动化测试覆盖）。
- 未做：官方开发者工具构建的 `.upxs` 离线包、uTools 商店上架、自动更新、独立桌面端内置 MCP Server。
