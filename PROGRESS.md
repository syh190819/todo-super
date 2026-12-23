# TodoSuper 开发进度 / 交接记录

更新时间：2026-12-23 19:56（北京时间）。本文件以当前代码、构建产物与测试结果为准，替代此前过时的控制台草稿。

## 结论先行

TodoSuper 的四个阶段目标（uTools 离线包、独立桌面 MCP+Skill、安装/更新/自启、重要×紧急双轴）已经实现并做了自动化/隔离验证。**uTools 官方 `.upxs` 已在本机官方开发者工具生成并安装成功；未提交上架。** 真实 GitHub Release 尚不存在，所以「发现新版本 → 实际网络下载 → 自动退出替换重启」的线上整链路还没发生；更新器的校验、替换、拒绝与回滚已用真实打包文件构造的 9.9.9 测试版本完成隔离端到端验证。按用户要求，Windows 通知气泡目视、桌面窗口逐项手测、uTools 内置 AI 自然语言选工具均不做。追加修复了桌面任务栏/托盘图标：PE 内嵌多尺寸图标资源、同时设置 `ICON_SMALL` 与 `ICON_BIG`、托盘改用同一份内嵌资源；绿色包与安装包已重建，详见下方「图标修复」。**19:55 又完成了展示形式架构改造并重建了桌面绿色包、安装包与 uTools 源码包；`dist/TodoSuper-0.1.0.upxs` 仍是 18:26 的官方工具构建（不包含这次展示形式改造），需要在官方开发者工具重新打包后才是新版离线安装包。**

## 交付物（dist/ 不入 git，可重建）

- `dist/TodoSuper-0.1.0.upxs`：官方 uTools 8.0.2 开发者工具构建的离线包（2,397,324 bytes，SHA-256 `efc1399987c2e2d5b212c4f95b1166e1e94c0409a2fb0a64604cf3aef6cee0ff`），已在真机「安装」并确认新的 `plugins/unsafe-6ebfd44c86a632de00f04ce2717ac190.asar` 包含 todo-super 插件。证据 `docs/utools-upxs-installed.png`，步骤与上架输入见 `docs/utools-offline-upxs.md`、`docs/utools-upxs-plugin-manifest.json`。
- `dist/TodoSuper-0.1.0-win-x64.zip`：免安装绿色包（桌面 shell、todosuper-mcp.exe、update.ps1、version.txt、docs/MCP.md、skills/todosuper/SKILL.md 等；19:55 重建后 5,536,323 bytes，SHA-256 `863cb90c709e82f3d2e9b1187668e0e0542666866487378ed9b6b81211c89bf9`）。包内 `todo-super.exe` 为含展示形式改造的新构建（8,879,318 bytes，SHA-256 `a3d2fe28785a389541b16abd728d78200fb2ff44759e7605de32b926415f195c`）。
- `dist/TodoSuper-0.1.0-Setup.zip`：每用户安装器 zip，解压双击 `Install.cmd`（19:55 重建后 5,538,432 bytes，SHA-256 `17b7a444d46677c49724eb5f94d12d24e1c85c4776355b8b0da2dbf0b1023b4`）。已确认 ZIP 内 `todo-super.exe` 与绿色包同为上述新构建。可选 `-StartWithWindows`、`-InstallDir`、`-NoLaunch`、`-NoShortcuts` 等；不需要管理员/网络。详见 `docs/INSTALL.md`。
- `dist/TodoSuper-utools-plugin-0.1.0.zip`：uTools 源码包（19:55 重建后 2,355,130 bytes，SHA-256 `49f2dde80cdeaaa4866b795a910ab1058e2f1c0122819715a800551a2d1ada5b`，导入开发者工具用，不是 `.upxs`）。内含新构建的 `todosuper-server.exe`（5,776,700 bytes，SHA-256 `c73ab6490961aa5d410a6d2dae6447947e38d1e0816fc3cf17a1be9ff9956782`）。
- 实际数值/哈希以当前 `dist/` 文件为准；重建会改变 zip 哈希，官方 `.upxs` 不是 `package.ps1` 重新生成的。

## 功能与实现位置

### 核心与桌面

- `crates/todo-core`：SQLite、自然语言解析、重复/提醒、四象限、番茄钟、统计、备份、导入导出、本机鉴权 HTTP API。`importance` / `urgency` 为独立的 0–4 字段，旧的 `priority` 仍兼容并迁移；四象限按双轴，自然语言 `?重要`/`!紧急`。
- `apps/desktop`：Rust tao + wry / WebView2。主窗、置顶透明便签、托盘、Ctrl+Alt+S、提醒、主题及原生标题栏适配、关闭到托盘、托盘开机自启开关（读写 HKCU Run，命令带 `--hidden` 并写入当前 exe 路径）。图标由 `scripts/gen_icon.py` 生成、`apps/desktop/build.rs` 在构建时用 `windres` 编译进 PE；运行时主窗与任务栏同时使用内嵌资源（`with_window_icon` + `with_taskbar_icon`），托盘从同一内嵌资源按系统小图标尺寸加载，不再物化临时 `icon.ico`，也不再用通用 `IDI_APPLICATION` 静默兜底。`TODO_SUPER_INSTANCE_ID` 仅作隔离验证用的单实例名后缀，正常启动仍为默认 `TodoSuperDesktop`。
- `apps/ui`：纯原生 HTML/CSS/JS；设置页在桌面模式显示「内置 MCP Server」和「自动更新」卡片。更新卡片仅在点击安装后启动更新器。
- `apps/headless`：无窗口后端 `todosuper-server.exe` 供 uTools 插件和测试使用，与桌面版共享数据目录/数据库。

### uTools 插件（Phase 4）

- `apps/utools-plugin`：入口/别名、11 个 `todo_*` AI 工具（Schema 与 preload 桥）、内嵌主 UI、置顶便签窗口、通知轮询 + ACK、隐藏保活/退出清理。uTools 8.0.2 真机逐个 MCP `tools/call` 通过并清理测试数据，记录在 `docs/utools-mcp-verification.md`、`docs/utools-mcp-tools-list.json`。
- 真实宿主过程中修复了图标按钮命中、窄高度布局、置顶便签按钮、主题同步、生产 plugin.json 的 `preload` 路径等；UI 重新构建后经真机验证并生成上面 `.upxs`。截图为 `docs/utools-plugin-*.png`。

### 独立 MCP + Skill（Phase 6）

- `apps/mcp`：`todosuper-mcp.exe`，支持 stdio 与仅回环 + token 鉴权的 HTTP；11 个工具，直接复用桌面/核心数据。文档 `docs/MCP.md`；技能 `skills/todosuper/SKILL.md`。
- 桌面设置页可以查看状态/复制客户端配置；桌面/安装包包含 sidecar 与 Skill。没有在用户真实 AI 客户端做体验验收，测试以真实 MCP 协议调用覆盖。

### 安装器、自动更新、开机自启（Phase 5）

- `packaging/install.ps1`：复制 payload 到 `%LOCALAPPDATA%\Programs\TodoSuper`（或 `-InstallDir`），创建桌面/开始菜单 `.lnk`、HKCU `Uninstall\TodoSuper`、可选 HKCU Run `--hidden`，可选启动。所有脚本为 ASCII，兼容无 BOM 的 Windows PowerShell 5.1。
- `packaging/uninstall.ps1`：只结束安装目录内进程，清理快捷方式、Run、卸载项、安装目录；仅 `-PurgeData` 删除 `%APPDATA%\TodoSuper`，默认保留待办。
- `packaging/update.ps1`：`-Mode check` 比较 GitHub latest tag 与安装目录 `version.txt`；要求新版本同时有 `TodoSuper-*-win-x64.zip` 和校验资产才 `can_apply`。`-Mode apply` 必须先取得匹配的 SHA-256，拒绝越界 zip 条目，校验包内容，等待/结束 WaitPid，备份后逐文件覆盖；失败只回滚本次触碰的文件并删除新增文件。输出单行 JSON 给桌面 API。
- `crates/todo-core/src/update.rs`、`api.rs`、`apps/ui/app.js`：`GET /api/update/check`、`POST /api/update/apply` 与设置页卡片。应用拿到 `{ok:true, started:true}` 只表示更新器进程已启动；界面不实时展示下载/替换进度，真正的升级结果由脚本退出码与 stdout JSON 表示，重启后可在设置页重新查看当前版本。当前仓库 GitHub API 返回 404，检查结果为 `{ok:false,error:"No published GitHub Release was found (404)..."}`，界面友好显示，不影响使用。
- 发布步骤、校验文件生成、回滚/安全边界与限制详见 `docs/INSTALL.md`。尚未给 GitHub Release 上传任何资产。
- `scripts/package.ps1` 生成绿色包/插件源码包/Setup.zip；`scripts/test-updater.ps1` 是更新器可重复的隔离测试。

## 验证记录（本轮最终）

- `cargo test --workspace --offline`：**29 passed / 0 failed**（新增桌面 `embedded_icon_tests::every_embedded_icon_frame_loads`：内嵌 16/20/24/32/40/48/64/128/256 各帧及默认图标都能加载）。`cargo build --release` 与 `scripts/package.ps1` 打包成功。
- `node --check apps/ui/app.js`：通过。
- `node --test apps/utools-plugin/tests/plugin.test.js`：17 pass / 0 fail。
- `powershell.exe ... scripts/test-updater.ps1`：**26 条断言全过**：同版本不更新；新版可更新；缺校验资产不提供安装；缺校验拒绝；篡改哈希拒绝；校验通过安装并保留 MCP/无关文件；复制中途目录冲突失败后恢复旧 version/README、移除本次新增文件、保留冲突旧文件；zip 路径穿越拒绝；各拒绝均不改当前版本。最后以退出码 0 收尾。
- 安装器隔离冒烟（`.tmp/installer-smoke`，现已清理）：安装 exit 0，payload 和 sidecar/Skill/update/uninstall/version.txt 齐全，注册项 0.1.0，Run 自启字符串正确；卸载 exit 0，目录、注册表与 Run 项均清除。
- 实时 GitHub check：仓库当前无 Release，返回友好 404 JSON，exit 1 属预期失败路径，没有更改安装。
- 官方 uTools `.upxs` 真机安装：通过官方开发者工具离线包预览安装并出现插件新 asar；未上架。

### 图标修复（桌面任务栏 / 托盘）

- 根因：修复前 `target/release/todo-super.exe` 的 `ExtractIconExW(exe,-1,...)` 返回 0，PE 没有图标资源；旧全 PNG 的 `.ico` 在 `LoadImageW` 显式尺寸下失败（Win32 error 1813）。旧 tao 只设置 `ICON_SMALL`，真实主窗 `WM_GETICON ICON_BIG` 为 NULL，任务栏取不到大图标；旧托盘加载失败时回退通用 Windows 图标，日志无法证明使用自定义图标。
- 修复：`assets/icon.ico` 重做为 9 个尺寸（16/20/24/32/40/48/64/128 为 32bpp DIB，256 为 PNG），`build.rs` 以 `windres` 将图标组写入 exe；主窗小图标与任务栏大图标均来自该资源；托盘用内嵌资源加载，日志写明 `source=embedded`、HICON 和请求尺寸。
- 资源/运行时证据（最终 19:21 重建的 exe，SHA-256 `6ac142cf...`）：`ExtractIconExW` 返回图标数 1、large/small 句柄非空；隔离启动最终 release 后真实主窗 `0x360fbe` 的 `WM_GETICON` 小图标、大图标、回退小图标均返回非空 HICON：32×32、32bpp、DIB 32 行、非零 alpha 1008/1024、像素摘要 `93e6c38fc3357ba5`（修复前 `ICON_BIG` 为 NULL）。运行界面任务栏实拍裁剪见 `docs/desktop-icon-taskbar-fixed.png`（蓝底白勾、活动指示条）。
- 隔离启动采用后台进程 + `SW_SHOWNOACTIVATE`：启动前/后光标均为 (1429,818)，前台窗口保持 `CabinetWClass`（PID 8968）未切走；原有已安装旧进程 PID 11972 未杀、未覆盖默认安装目录。测试用隔离进程均已停止。
- **托盘实际通知区目视未在本沙箱自动确认**：本会话启动的子进程是 Low integrity（IL RID 0x1000），`Shell_NotifyIcon(ADD)` 返回 `ERROR_ACCESS_DENIED(5)`；日志证明新托盘代码加载到内嵌 HICON（如 hicon=0x2f1042，size=16，非空），但未能以普通用户完整性把 `added=true` 截到。用户在自己正常桌面会话从新 `dist` 启动时才会实际出现在托盘，托盘图标外观属用户手工确认项；先前已安装的 PID 11972 运行旧 exe，不代表此次图标修复。

## 展示形式架构改造（2026-12-23 19:55 追加）

- **分类 vs 展示**：左侧分类决定范围（`all/today/inbox/planned/done/project/tag`），右上角展示形式决定如何呈现（`list/quadrant/board/calendar`）；每个分类的四种展示共用同一份 `state.tasks`。纯展示规则集中在 `apps/ui/layout.js`（`TodoLayout`），Node 可直接测试；`apps/ui/app.js` 的 `applyViewFilter` 只按分类取数：全部用 `/api/tasks?status=all`、已完成为 `status=done`，其余在 `bootstrap.tasks` 的 open 集合里按分类/搜索过滤。`viewToday` 不再塞入四象限或快速添加，日历/看板/四象限不再各自拉取隐藏数据。
- **各布局**：列表为纯列表；四象限用 `importance`/`urgency` 0–4、≥3 为高（`quadrantPatch` 只在跨格时把目标轴提高到至少 3 或把离开的轴压低到 2，保留另一轴的原高值）；看板改为未完成/已完成/已取消三列，`statusAction` 映射 `open→done` 用 `/complete`（重复任务照常生成下一次）、任何状态回 open 用 `/reopen`（清 `completed_at`），其余用 PATCH；日历追加无日期区，不丢无截止日期任务。拖拽目标列/格带高亮并在拖放后清除。
- **设置与导航**：`meta` 键 `default_layout`（默认 `list`）、`remember_layout`（默认 `1`）、`last_layout`。开启记忆时优先恢复上次手动选择，切分类保留当前展示；关闭后切分类回默认，手动切换仅临时生效且不写 `last_layout`；修改默认值立即应用并清 `last_layout`。设置页新增「默认展示形式」与「记住上次选择」；旧 `quadrant/board/calendar` 三个视图通过 `migrateLocation` 迁移成「全部 + 对应展示」，旧的手动选择仍可迁移。数字键改为今日/收件箱/计划/全部/已完成；番茄钟、统计是独立工具，不重置展示形式。修复了 `refresh()` 未 `await applyViewFilter()` 导致「全部」首屏/刷新可能只显示 open 任务的竞态；`apps/desktop` 与 `apps/headless` 均嵌入并写出 `layout.js`。
- **验证**：`cargo test --workspace --offline` 共 29 通过 0 失败；`node --test apps/ui/layout.test.js` 9 通过；`node --test apps/utools-plugin/tests/plugin.test.js` 17 通过。用隔离数据库、debug 版 `todosuper-server.exe` 与 headless Edge 经 CDP 做了真实浏览器端到端（报告 `.tmp/layout-e2e-report.json`，脚本 `.tmp/layout-e2e.cjs`）：**12 项断言组全部通过、浏览器运行时错误 0**，覆盖四布局含已取消/已完成/无日期任务不丢、默认展示即时生效、记忆开/关与刷新恢复、四象限拖拽只改两轴、看板三状态拖拽使用语义接口、重复任务拖到已完成生成下一次（7→8 条且截止日 12-23→12-24）。未做桌面窗口逐项手工验收（按用户要求由用户自测）。
- **重建**：19:55 `scripts/package.ps1` 重新构建 release 三个 exe 并生成新的绿色包/安装包/uTools 源码包（哈希见上）。官方 `.upxs` 没有随脚本重建，仍是 18:26 的旧 UI 构建；要分发新版 uTools 离线包需用官方开发者工具重新打包。

## 已知边界 / 不做项

- 不做（用户明确排除）：Windows 原生通知气泡目视；桌面窗口逐项手工测试（用户自行做）；uTools 内置 AI 助手的自然语言选工具。
- 不代替用户上架插件市场；不代替用户登录发布 GitHub Release。没有代码签名证书；更新器的 SHA-256 与资产同来源，只能验证传输/误传，不能防御 GitHub 账号被攻破。
- 真实 GitHub Release 下载替换重启未验；自动更新的回滚边界是复制阶段异常（测试已验证）；若重启后的新 exe 本身崩溃，脚本没有健康检查/自动降级。
- 免安装绿色包和 uTools 插件不自动更新；uTools 升级走官方 `.upxs`/市场。安装默认不自启，需 `-StartWithWindows` 或在托盘菜单勾选。
- 交接时仍有一个较早构建的桌面进程（PID 11972，从 `%LOCALAPPDATA%\Programs\TodoSuper\todo-super.exe` 启动）在运行；它不包含本轮图标修复/设置改动。没有杀它、没有覆盖默认安装目录，避免干扰用户。要体验最新构建请解压当前 `dist\` 或使用 Setup.zip。旧进程状态可能随用户操作变化。
- Windows 资源管理器壳层托盘只接受中完整性进程的图标；本项目构建脚本依赖 PATH 或 `WINDRES`/`RC_WINDRES` 指定的 windres 兼容资源编译器。`LoadImageW` 从 `.ico` 文件按显式尺寸加载在新资源上仍可能不进资源管理器路径；已验证运行时使用可执行文件内嵌资源可加载所有尺寸。

## 复现/重建

```powershell
cargo test --workspace --offline
node --check apps\ui\app.js
node --test apps\utools-plugin\tests\plugin.test.js
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\test-updater.ps1
```

环境注意：本机 cargo/rustup 在 `..\.tools\cargo`、`..\.tools\rustup`，MinGW `..\.tools\mingw\mingw64\bin`；离线构建用 `CARGO_NET_OFFLINE=true` 与 `--offline`。Node 不在系统 PATH，可用 DSH 附带路径 `C:\Users\admin\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\node\bin\node.exe`。GUI 约束：优先接口/文件和 cua-driver 后台输入；前台 GUI 需说明，禁止直接用 windows-mcp 前台点击/输入。本轮自动安装/更新验证全部用文件和子进程，不依赖 GUI 输入。

## Git 基线

- `b16327a` feat: ship local MCP + Skill and independent importance/urgency axes —— Phase 6 + 双轴已推送到 origin/main。
- `f68983f` feat: add Windows installer, verified auto-update, and startup support —— 本轮安装器/自动更新/自启、文档与进度更新，已推送到 origin/main（随后仅追加本条最终哈希记录）。远端 https://github.com/syh190819/todo-super 。`dist/` 与 `.tmp/` 被忽略，不推送安装包到 git。
- `98c900e` fix(desktop): embed app icons for taskbar and tray —— 修复任务栏/托盘图标、单实例互斥名兼容、重建最终绿色包/安装包并记录验证；后续仅追加本条文档记录。
- `2df337d` feat(ui): separate task categories from display layouts —— 分类与展示分离、设置默认展示/记忆开关、四象限/看板拖拽、日历无日期区、真实浏览器 E2E 与文档更新；已推送到 origin/main。
