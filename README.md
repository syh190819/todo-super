# TodoSuper

一款用 **Rust** 写的免费 Todo 应用（tao + wry / WebView2，单 exe 约 8.5 MB），同时提供 **uTools 8 插件版**（复用同一套 Rust 后端与 UI，并把 11 个待办工具注册给 uTools AI Agent）。
目标：把 uTools 官方 Todo 的好用之处全部做到，并且原生支持 Agent 调用。

![TodoSuper 浅色](assets/screenshot-light.png)

![TodoSuper 深色](assets/screenshot-dark.png)

## 功能

- 自然语言快速添加：`明天下午3点交报告 #工作 !高 @30m`、`每天`、`每周三`、`2天后`、`工作日` 等
- **分类与展示分离**：左侧只选任务范围（今日 / 收件箱 / 计划 / 全部 / 已完成 / 清单 / 标签）；每个分类都可在顶部切换 **列表 / 四象限 / 看板 / 日历**，四种展示始终呈现同一批任务，不因切换布局而丢失已完成、已取消或无日期任务。番茄钟与统计是独立工具页。
- **重要 × 紧急双轴**：每项任务有独立的 `importance` / `urgency`（0–4）。四象限以 ≥3 为高：重要且紧急 / 重要不紧急 / 紧急不重要 / 都不紧急；从卡片横向拖到另一象限只调整两轴，保留目标轴上已有的高等级。旧的单优先级输入仍兼容并迁移；自然语言用 `?重要` / `!紧急` 等标记
- **可交互看板与设置**：看板按未完成 / 已完成 / 已取消三列，跨列拖拽走 `complete` / `reopen` / PATCH 语义（重复任务完成后照常生成下一次）；日历额外显示无日期区。设置可指定默认展示形式，并决定是否记住上次选择；关闭记忆时切到别的展示只临时生效，进入任意分类回到默认。
- 清单（项目）与标签、旧优先级（P0–P4）兼容、到期日 + 时间、提醒、重复规则、预估时长
- 番茄钟专注计时（含休息、统计），统计页查看完成趋势
- 桌面外壳：系统托盘、全局快捷键 `Ctrl+Alt+S` 呼出置顶便签悬浮窗、Windows 原生 Toast 到期提醒
- **提醒更可靠**：新任务填写截止日期和时间后默认在截止时提醒，弹窗和快捷添加都可设置提前分钟或关闭；设置页可“发送测试通知”，失败会显示原因码并写入 `desktop.log`。发送失败最多退避重试 5 次（15/30/60/120 秒），仍未接受则保持未提醒并在下次启动重试；只有 Windows 接受通知才标记已提醒。请从桌面/开始菜单的 TodoSuper 快捷方式启动：安装器/更新器会写入通知应用身份（`TodoSuper.Desktop`）；本机打包脚本会把 release 白名单原位部署到普通固定目录 `%LOCALAPPDATA%\Programs\TodoSuper\`（保留旧数据/旧版本，清理发布文件 MotW），避免直接运行带低完整性标签的工作区 `dist` exe 被 Windows 拒绝通知
- 主题：浅色 / 深色一键切换，**原生标题栏与窗口边框随主题变色**（Windows 11 DWM caption/border/text 颜色；Win10 沉浸式暗色）
- 本地 HTTP API（`127.0.0.1` 随机端口）+ SQLite 单文件存储 + 每日自动备份（保留 7 份）
- 纯单色 SVG 图标（`fill="currentColor"`），无输入法表情符号
- uTools 插件版：主界面内嵌同一套 UI、可创建置顶便签小窗、uTools 通知提醒、11 个 AI 工具（`todo_list` / `todo_search` / `todo_get` / `todo_create` / `todo_add` / `todo_update` / `todo_complete` / `todo_reopen` / `todo_delete` / `todo_stats` / `todo_projects`）
- **桌面端内置 MCP Server**（`todosuper-mcp.exe`，stdio + 仅回环 token 鉴权的 HTTP）与 Agent Skill（`skills/todosuper/SKILL.md`）；在桌面设置页可复制客户端配置，11 个工具直接操作本地待办，无需 uTools
- Windows 每用户安装器（Setup.zip）、应用内自动更新（GitHub Releases、强制 SHA-256、失败回滚）与开机自启（安装参数或托盘菜单）

## 运行

发行版在 `dist/`（不随仓库提交），运行 `scripts\package.ps1` 可重新生成。正式打包把 release 白名单原位部署到固定 `%LOCALAPPDATA%\Programs\TodoSuper\`，清理发布文件的 `Zone.Identifier`（Mark of the Web），并写桌面/开始菜单快捷方式指向固定根与 `TodoSuper.Desktop` AUMID。旧 `TodoSuperData`、旧 `versions\<build>` 与无关文件保留；不再生成新版本子目录，也不强杀无法确认的进程。安装版解压 `TodoSuper-0.1.0-Setup.zip` 后运行 `Install.cmd`（安装器同样只部署白名单并清发布文件 MotW；绿色版可在普通目录解压运行）。

> **Windows 安全提示边界**：本项目免费开源且当前未购买 Authenticode 代码签名证书。清理“来自 Internet”标记只能解决本机 MotW 标记；Windows SmartScreen/“未知发布者”仍可能提示，尤其对从网络下载的绿色包。请勿全局关闭 Defender/SmartScreen，也不要相信“免费证书”能冒充受信任发行者；需确认文件来源与 SHA-256。详见 [docs/INSTALL.md](docs/INSTALL.md)：

- `todo-super.exe` 与 `WebView2Loader.dll` **必须放在同一目录**
- 依赖系统自带的 Microsoft Edge WebView2 Runtime（Win10/11 一般已预装）
- 数据目录默认 `%APPDATA%\TodoSuper`（数据库 `todos.db`、`backups/`、`ui/`），可用环境变量 `TODO_SUPER_DATA_DIR` 覆盖，便于绿色便携使用
- 首次启动会在数据目录生成 `ui/` 与 `todos.db`；单实例运行（重复启动会唤醒已有窗口）
- 安装版支持登录后 `--hidden` 自启与设置页「自动更新」；免安装 zip 不内置自动更新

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
- 打包：`powershell -ExecutionPolicy Bypass -File scripts\build-utools-plugin.ps1` 生成 `dist\TodoSuper-utools-plugin-0.1.0.zip`（源码包，19:55 已随展示形式改造重建）；正式离线包 `dist\TodoSuper-0.1.0.upxs` 由官方 uTools 开发者工具 8.0.2 在本机构建并于真机安装成功（仍是 18:26 的旧 UI 构建，重新打包步骤见 [docs/utools-offline-upxs.md](docs/utools-offline-upxs.md)；上架前材料见 [docs/utools-upxs-plugin-manifest.json](docs/utools-upxs-plugin-manifest.json)）。
- 本地加载：也可以在官方「uTools 开发者工具」导入 `apps/utools-plugin/plugin.json` 后用开发模式打开。`.upxs` 已做离线安装验证并准备好上架信息，但**没有提交到插件市场**（需要开发者账号本人操作）。
- 当前验证（2026-12-23，uTools 8.0.2 真机）：已在官方开发者工具里创建开发项目（应用 ID `zg19zfyx`）、导入 `apps/utools-plugin/plugin.json` 并开发模式安装。主窗口正常渲染、解析并新增自然语言任务；**修复了图标按钮点击与侧栏底部功能按钮被挤压的问题，实测主题切换、设置弹窗、便签创建/新增/勾选完成、提醒轮询调用 `utools.showNotification` 并 ACK 均正常**。主界面截图 [`docs/utools-plugin-main.png`](docs/utools-plugin-main.png)、深色主题 [`docs/utools-plugin-dark.png`](docs/utools-plugin-dark.png)、置顶便签 [`docs/utools-plugin-sticky.png`](docs/utools-plugin-sticky.png)。
- 自动化测试 17 项全部通过（`node --test apps/utools-plugin/tests/plugin.test.js`），包括真实启动无窗口后端、11 个工具全链路、提醒失败重试、双轴解析与 UI 回归项。
- **真实 MCP 工具验收（2026-12-23）**：uTools 8.0.2 内置 MCP Server 实际列出全部 **11 个** `todo_*` 工具，并逐一经真实 MCP `tools/call` 调用成功：新增（自然语言与结构化）、列表/过滤、搜索、读取、更新、完成、重开、统计、清单、删除全部通过且清理了测试任务。证据：[`docs/utools-mcp-verification.md`](docs/utools-mcp-verification.md)、[`docs/utools-mcp-tools-list.json`](docs/utools-mcp-tools-list.json)、[`docs/utools-plugin-mcp-tools.png`](docs/utools-plugin-mcp-tools.png)。
- **明确未做/未验收**：Windows 原生 Toast 的实际目视到达确认（隔离进程只能确认 Windows `Show` 返回成功，不能代替肉眼看到横幅）、uTools 内置 AI 助手自然语言自动选工具的体验、桌面窗口逐项手工验收（由用户自行测试）。上架提交留给仓库所有者用官方账号完成。

## 仓库结构

```
apps/
  desktop/        Rust 桌面壳（tao + wry）：主窗、便签窗、托盘、提醒、HTTP 服务
  headless/       todosuper-server：无窗口后端（uTools 插件和测试共用）
  ui/             共享前端（原生 HTML/CSS/JS，无框架）
  utools-plugin/  uTools 8 插件工程（preload、便签窗口、AI 工具、运行时、测试）
  mcp/            独立 MCP Server（stdio / loopback HTTP）
crates/
  todo-core/      核心库：模型、SQLite Store、自然语言解析、重复规则、导入导出、HTTP API
assets/           icon.ico 与截图
packaging/        安装/卸载/更新脚本与桌面使用说明
scripts/          构建/打包（package.ps1、build-utools-plugin.ps1、build-installer.ps1）/更新测试等
skills/           Agent Skill：todosuper
docs/             安装更新、MCP、uTools 离线包验证与截图
```

## Roadmap

- [x] Phase 1–2：todo-core 核心库 + HTTP API + 数据持久化/备份
- [x] Phase 3：Rust 桌面壳（主窗 + 便签 + 托盘 + 全局快捷键 + 主题适配）
- [x] Phase 4：uTools 插件版 —— 11 个 AI 工具真机逐个经 MCP 调用成功；置顶便签、提醒 ACK、主题；官方 `.upxs` 已构建并离线安装验证（市场提交由用户账号完成）
- [x] Phase 5：发行与分发 —— 一键打包、每用户安装器、卸载、开机自启、应用内自动更新（SHA-256 + 失败回滚；真实 Release 端到端待发布后验收）
- [x] Phase 6：桌面端内置 MCP Server（stdio + loopback HTTP token 鉴权）+ Skill + 设置页配置片段
- [x] 双轴升级：独立的重要程度与紧急程度（0–4），兼容旧 priority 数据

## 许可

免费使用，MIT License。
