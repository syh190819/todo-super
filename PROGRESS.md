# TodoSuper 开发进度 / 交接记录

更新时间：2026-12-24 17:47（北京时间）。本文件以当前代码、构建产物与测试结果为准；较早的轮次记录保留在下方，最新状态以本段和「2026-12-24 17:47 旧数据迁移、并集合并与新版启动验证」为准。

## 结论先行

**最新状态（17:47）**：经用户批准完成旧 `TodoSuperData` 到新版主数据目录 `%APPDATA%\TodoSuper` 的迁移。迁移前目标 4 个待办，旧 `dist` 两个候选中较新的库 1 个、较旧的空库 0 个；按任务 ID 并集后为 **5 个待办**（5 个 open，无 ID 冲突、无重复、无丢失），已由固定安装目录的最新版隐藏启动、经本机只读 API 确认读到全部 5 个，并正常退出。两个旧目录各 185 个文件原样保留、哈希/大小/mtime 均未变；迁移前完整备份固定在仓库外 `D:\Documents\deepseek-harness\default-workspace\todo-super-data-backups\migration-20261224-174034`。本轮是纯数据迁移 + `AGENTS.md`/`PROGRESS.md` 口径更新，**没有改代码或构建产物，也没有重跑 Rust/Node 自动化回归**；数据目录冻结口径已写入规则。

TodoSuper 是免费的 Rust 桌面待办应用（内置 MCP + Skill）；uTools 插件路线自 2026-12-24 起暂停。提醒修复（默认到期提醒、WinRT Toast + AUMID、失败保留并有限重试）已在此前轮次交付；本轮处理用户后续反馈“从快捷方式启动仍弹 Windows 保护提示”。只读核查无法证明该次蓝窗的直接触发（Defender 无拦截记录、SmartScreen 通道未启用），但分发链路有三处实改：① 运行位置从 `versions\<build>` 改为固定 `%LOCALAPPDATA%\Programs\TodoSuper`，原位白名单部署并保留旧数据/旧 versions；② 部署器、安装器、自动更新器清除所写发布文件的 `Zone.Identifier` 并读回确认；③ 部署替换运行中程序前只发 `WM_APP+2` 请求正常退出，无法确认就失败不覆盖、不强杀。当前仍为 `NotSigned` 未签名 exe；清 MotW 不等于获得受信任代码签名，不能承诺 SmartScreen 永不提示，也不以“免费根证书”或关闭系统防护冒充解决。**`dist/TodoSuper-0.1.0.upxs` 仍是 2026-12-23 18:26 官方开发者工具生成的旧版，本轮未重新操作 uTools 官方 GUI。** GitHub Release 仍不存在，线上自动更新未实测。

## 交付物（dist/ 不入 git，可重建）

- `dist/TodoSuper-0.1.0.upxs`：官方 uTools 8.0.2 开发者工具构建的**旧版**离线包（2026-12-23 18:26；2,397,324 bytes，SHA-256 `efc1399987c2e2d5b212c4f95b1166e1e94c0409a2fb0a64604cf3aef6cee0ff`），已在本机「安装」并确认生成的 `plugins/unsafe-6ebfd44c86a632de00f04ce2717ac190.asar` 包含 todo-super 插件。步骤与上架输入见 `docs/utools-offline-upxs.md`、`docs/utools-upxs-plugin-manifest.json`，截图 `docs/utools-upxs-installed.png`。**最新源码请用 `dist/TodoSuper-utools-plugin-0.1.0.zip` 在官方开发者工具重新生成 UPXS（本轮未做，见上）。**
- `dist/TodoSuper-0.1.0-win-x64.zip`：免安装绿色包（桌面 shell、todosuper-mcp.exe、update.ps1、version.txt、README.txt、docs/MCP.md、skills/todosuper/SKILL.md 等；2026-12-24 17:13 最终重建，5,627,903 bytes，SHA-256 `f18d430c78c96c13a0cf2cde6dcc50c4706386114dd2ff2377161923534dfaee`）。最终 payload 归档 `dist/TodoSuper-0.1.0-win-x64-build-20261224-171331/`；内含最终 `todo-super.exe`（9,341,776 bytes，SHA-256 `9beac4ceb2ccafdcd4d3e1f2008fbc1dc7853be2dbd0748038e2fa14320816d`）、`todosuper-mcp.exe`（5,730,981 bytes，SHA-256 `09c56b148a0291a2008e4812b501f36dea8329d22f05976407703ca2a4456467`）。桌面/开始菜单快捷方式实际指向固定 `%LOCALAPPDATA%\Programs\TodoSuper\todo-super.exe`（与 payload exe 同 SHA-256），不是 `dist` 或 `versions`。
- `dist/TodoSuper-0.1.0-Setup.zip`：每用户安装器 zip，解压双击 `Install.cmd`（2026-12-24 17:13 最终重建，5,631,945 bytes，SHA-256 `66595e477aefdab18b8a33648e22772a04e84994e213c09d5c77d4076e286e9d`），含 AUMID 快捷方式 helper。可选 `-StartWithWindows`、`-InstallDir`、`-NoLaunch`、`-NoShortcuts` 等；不需要管理员/网络。详见 `docs/INSTALL.md`。
- `dist/TodoSuper-utools-plugin-0.1.0.zip`：uTools 源码包（2026-12-24 16:27 重建，2,356,379 bytes，SHA-256 `5839b5169889a19b974593443892a99f98e0f0640230101ce373ba3ef6159c75`，导入官方开发者工具用，不是 `.upxs`）。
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

- `packaging/install.ps1`：只复制发布白名单到 `%LOCALAPPDATA%\Programs\TodoSuper`（或 `-InstallDir`），对每个已安装发布文件清 `Zone.Identifier` 并读回；创建桌面/开始菜单 `.lnk`、HKCU `Uninstall\TodoSuper`、可选 HKCU Run `--hidden`，可选启动。所有脚本为 ASCII，兼容无 BOM 的 Windows PowerShell 5.1。
- `packaging/uninstall.ps1`：只结束安装目录内进程，清理快捷方式、Run、卸载项、安装目录；仅 `-PurgeData` 删除 `%APPDATA%\TodoSuper`，默认保留待办。
- `packaging/update.ps1`：`-Mode check` 比较 GitHub latest tag 与安装目录 `version.txt`；要求新版本同时有 `TodoSuper-*-win-x64.zip` 和校验资产才 `can_apply`。`-Mode apply` 必须先取得匹配的 SHA-256，拒绝越界 zip 条目，校验包内容，等待/结束 WaitPid，备份后逐文件覆盖；每个写入文件清 `Zone.Identifier` 并读回；失败只回滚本次触碰的文件并删除新增文件。输出单行 JSON 给桌面 API。
- `crates/todo-core/src/update.rs`、`api.rs`、`apps/ui/app.js`：`GET /api/update/check`、`POST /api/update/apply` 与设置页卡片。应用拿到 `{ok:true, started:true}` 只表示更新器进程已启动；界面不实时展示下载/替换进度，真正的升级结果由脚本退出码与 stdout JSON 表示，重启后可在设置页重新查看当前版本。当前仓库 GitHub API 返回 404，检查结果为 `{ok:false,error:"No published GitHub Release was found (404)..."}`，界面友好显示，不影响使用。
- 发布步骤、校验文件生成、回滚/安全边界与限制详见 `docs/INSTALL.md`。尚未给 GitHub Release 上传任何资产。
- `scripts/package.ps1` 生成绿色包/插件源码包/Setup.zip，随后原位部署固定安装目录并更新/读回快捷方式；`scripts/test-updater.ps1` 是更新器可重复的隔离测试，`scripts/test-deploy.ps1` 覆盖固定目录部署、MOTW 清理与隔离真实进程优雅退出换包。

## 2026-12-24 17:47 旧数据迁移、并集合并与新版启动验证

- **范围与结论**：用户明确批准迁移旧 `dist\TodoSuperData` 到新版 `%APPDATA%\TodoSuper` 并更新口径。迁移前目标 4 个任务，旧候选 old1 0 个、old2 1 个；最终 **5 个任务（全部 open）**。数据改动仅有目标库的并集合并与启动新版时应用自身的正常初始化；没有修改代码、打包或发布。执行对象为真实用户数据，仅在用户本次明确授权下操作，未把真实库用于自动化测试。
- **只读盘点与选源**：工作区 `dist` 仅有两个含业务数据的候选：`dist\TodoSuper-0.1.0-win-x64\TodoSuperData`（185 files，14,656,283 bytes；tasks 0、meta 3、projects 0、focus_sessions 0；备份清单记录 `todos.db`/`todos.db-shm` 的 mtime 为 13:54:58、`todos.db-wal` 为 13:54:59、`desktop.log` 为 15:05:14）和 `dist\TodoSuper-0.1.0-win-x64-build-20261224-144740\TodoSuperData`（185 files，15,530,605 bytes；tasks 1、meta 3、projects 0、focus_sessions 0；`todos.db`/`todos.db-shm` 的 mtime 为 15:05:22、`todos.db-wal` 为 15:06:52；任务 `updated_at=2026-12-24T15:06:52`）。两库 schema 相同（19 列，含 `importance`/`urgency`），old2 更晚更新且含唯一非空任务；选 **old2** 为主迁移源，old1 为空库、其 3 个设置键在 old2 均存在且无独有任务，不产生额外数据；old2 的 3 个设置也都与 old1 同键。目标 `C:\Users\admin\AppData\Roaming\TodoSuper\todos.db` 原为 12 月 23 日旧 schema（17 列，缺 `importance`/`urgency`），有 4 个任务，故不是“新版为空”，必须走并集合并。盘点还核对了新/旧目录的文件清单、大小、时间、日志、备份与 `ui` 文件；目标 `desktop.json` 的 `data_dir` 本就指向 `%APPDATA%\TodoSuper`，其中旧 pid 11972 已不在；盘点时无 `todo-super.exe` 进程，旧 headless 进程不属于目标应用，未动它。数据库快照的 `integrity_check` 三个库均为 `ok`。
- **迁移前完整备份**：在任何写入之前，于 `todo-super-data-backups\migration-20261224-174034`（完整路径见结论）复制并逐文件核对：`old1-TodoSuper-0.1.0-win-x64`（185 files，14,656,283 bytes）、`old2-TodoSuper-0.1.0-win-x64-build-20261224-144740`（185 files，15,530,605 bytes）、`new-AppData-Roaming-TodoSuper`（301 files，42,330,255 bytes）。`manifests-before.json` 记录原路径、每文件 SHA-256、大小、mtime_ns，复制件与当时原件全部一致；另存 SQLite 一致性快照 `sqlite-consistent\old1.db`（0 任务）、`old2.db`（1 任务）、`new.db`（4 任务），均 `integrity_check=ok`。备份位于仓库外，不提交，不清删。
- **并集合并结果**：从只读的 old2 一致性备份读任务，在目标 SQLite `BEGIN IMMEDIATE` 事务中合并。`Store::open` 迁移逻辑把目标旧表的 `importance`/`urgency` 补列并按 `priority` 回填（原均 0 → 均 0）。old2 唯一任务 `fcf7deb0f84f` 与目标 4 个 ID 不重叠：插入 1，ID 重叠 0，相同 ID 完全一致去重 0，内容冲突 0。对账：**old1 0 + old2 1 + target-before 4 − 去重 0 = 5**。任务字段核对：迁移任务标题“提醒我看通知”，`status=open`、`due=2026-12-24`、`due_time=15:07`、`remind_before=null`、`reminded=0`、`priority=0`、`importance=0`、`urgency=0`、`updated_at=2026-12-24T15:06:52`，其余业务字段原样。提交后 `wal_checkpoint(TRUNCATE)` 返回 `[0,0,0]`，`migration-result.json` 存备份根。
- **设置冲突处理**：旧、新各有 keys `api_token`、`last_backup`、`theme`。按“新版优先、旧设置仅补缺”：`api_token` 保留新版值（不记录/不输出），`last_backup` 保留新版值 `2026-12-23`（**即使旧值 2026-12-24 更新也不采用**），`theme=light` 两边相同，旧独有键 0。合并后目标 `meta` 3 行、任务 5 个，主库 SHA-256 由迁移前 `1826b4fb…a5e1b` 变为 `0d2e9411bc9ed6690977c9ab1943d61127fb4b65a357082130f11d73050b8952`。随后应用自身首次正常启动时按运行时逻辑写入/更新了 `last_backup=2026-12-24`、`sticky_pos=2196,910` 并生成 `backups\todos-2026-12-24.db`（49,152 bytes）；这是启动程序自己的正常行为，不是合并脚本覆盖设置，任务字段未变。
- **迁移后校验**：只读 SQLite 校验迁移后目标 `integrity_check=['ok']`、`foreign_key_check=[]`，tasks/projects/focus/meta = **5/0/0/4**（启动前为 3 meta），5 个 ID 为 `50f198436d18`、`69a026972057`、`829f9f7e369f`、`bcaad211a0af`、`fcf7deb0f84f`；全部 open；迁移任务的提醒字段与源一致。两个旧候选各 185 文件逐一比对备份清单的 size、mtime_ns、SHA-256：`changed=0 missing=0`，旧目录保持原样只读，未删改任何文件。应用正常退出后再查目标仍 `integrity_check=ok`、FK 空、5 个 open 任务。
- **新版只读启动确认**：用固定安装 `C:\Users\admin\AppData\Local\Programs\TodoSuper\todo-super.exe`（9,341,776 bytes，SHA-256 `9beac4ceb2ccafdcd4d3e1f2008fbc1dc7853be2dbd0748038e2fa14320816d`，与最终发布基线一致）以 `--hidden` 隐藏启动；读 `%APPDATA%\TodoSuper\desktop.json` 的本次 pid/port/data_dir，调用本机 `GET /api/bootstrap`（仅读取，带本次 `x-todo-token`，不输出 token），HTTP **200**、返回 **5 个任务**，含迁移任务且标题/截止日期/时间/空提醒/false 全部匹配；`launch-verification.json` 留证据。随后只向该进程的 `TodoSuperTrayWnd` 发正常退出消息 `WM_APP+2 (0x8002)`，观察到进程退出且 `desktop.json` 被清理；验证后无 `todo-super.exe` 残留。没有用强杀或关闭 SmartScreen。GUI 前后证据：前台窗口始终为原 Microsoft Edge 窗口 `HWND 0x370E62 / pid 16752`，启动前后与退出后 HWND/pid 未变（隐藏启动未切前台；光标位置因用户正常移动而变化）。自写验证脚本前两次因 PowerShell 5.1 断言对 JSON 布尔/无 BOM 中文字面量的判断不兼容返回 1，但 API 原值正确；修脚本为 ASCII-safe 预期后第三次退出 **0**，不是应用故障。
- **文档口径与提交**：`AGENTS.md` §1、§4（旧目录归档、第 7 条主数据目录冻结）、§7（历史位置注记）、§8（现役路径与只读归档）及本记录已同步：新版现役数据固定 `%APPDATA%\TodoSuper`，两个旧库已迁移、原样保留，备份在仓库外，后续发包/升级/重装不得再换主数据目录或把旧数据当现役。本轮仅文档变更，提交为紧随此条目的文档提交，提交号与推送状态见最终交接；无代码改动，因此无新代码测试/构建。

## 2026-12-24 17:13 固定目录部署与 Mark of the Web 清理

- **用户反馈与取证边界**：用户表示从快捷方式启动仍弹 Windows 保护提示。只读复核固定目录的 exe/dll 无 `Zone.Identifier`、Defender 操作事件无对应拦截、SmartScreen 事件通道未启用；本轮未抓到弹窗直接触发，不把推断写成已证实根因。可核实的是发布 exe 的 Authenticode 状态 `NotSigned`，并且旧策略让快捷方式指向 `versions\<build>`；本机工作区为 Low 标签，外部下载的 zip 可带 MotW。
- **固定原位部署**：`packaging/deploy-runtime.ps1` 由版本子目录策略改为部署到固定 `%LOCALAPPDATA%\Programs\TodoSuper`。只复制发布白名单，源 payload 不被改；stage 与目标均 `Unblock-File` 并读回无 `Zone.Identifier`；仅备份/失败恢复本次触碰文件，保留 `TodoSuperData`、旧 versions、旧 docs、无关文件及这些文件的数据流；部署后 exe SHA-256 与发布 payload 一致。`scripts/package.ps1` 校验返回路径是固定根并重写/读回桌面、开始菜单的 target/workdir/icon/`TodoSuper.Desktop` AUMID。
- **运行中换包不静默强杀**：`apps/desktop/src/main.rs` 在托盘窗口处理 `WM_APP+2`，复用 `UserEvent::Quit` 清理路径。部署器只对安装目录内桌面进程的 `TodoSuperTrayWnd` 发消息并等退出；找不到窗口、窗口 PID 不属于目标进程、超时等均报错，不覆盖文件。旧版没有该信号时会安全失败，提示先从托盘退出再重试；这是版本升级的一次性边界。修复了 PowerShell 调用 FindWindowW 时 `$null` 被编组为空字符串导致永远找不到窗口的问题，改用 C# helper `FindTrayWindow(string lpClassName)` 传真正的 null。
- **安装器与更新器清理 MotW**：`packaging/install.ps1` 只复制发行白名单并逐文件 Unblock + 读回；`packaging/update.ps1` 对每个写入的发布文件做同样操作，复用原回滚。`packaging/desktop-readme.txt`、`README.md`、`docs/INSTALL.md`、`AGENTS.md` 同步固定目录、安全提示边界与正确定位；没有关闭系统安全功能、没有制造/安装假根证书。
- **测试与最终产物**：见下方自动化实测与 `docs/install-deploy-verification.txt`。最终 17:13 打包后的 `todo-super.exe` 9,341,776 bytes SHA-256 `9beac4ce…816d`，固定安装副本同哈希；绿色 zip 5,627,903 bytes `f18d430c…faee`，Setup zip 5,631,945 bytes `66595e47…e9d`。最终固定目录 exe/dll/MCP/update.ps1/README.txt 的 streams 仅有 `:$DATA`；两个快捷方式读回目标均为固定根、AUMID 为 `TodoSuper.Desktop`。此前 16:27/16:53 的 `versions` 部署记录保留为历史，不再代表现役安装位置，旧目录未删除。
- **自动化实测（最终包重跑）**：`cargo test --workspace --offline` 37 passed/0 failed；`node --check apps/ui/app.js` 退出0；Node 四文件 33 pass/0 failed；`test-updater.ps1` 31 断言通过（新增更新后 5 文件无 Zone.Identifier）；`test-shortcut.ps1` 15 断言通过（负例预期 stderr）；`test-deploy.ps1` 含 live 进程 36 断言全部通过；`verify-mcp.py` 对最终 payload 的 sidecar 完成 11 工具、stdio 43 + HTTP 14 = 57 断言通过、temp cleaned=true。测试夹具自清，未改真实待办库。
- **提交记录**：本轮代码、测试、验收证据、`AGENTS.md` 与使用文档提交为 `ae6f46b`（`fix: deploy from fixed install dir and clear Mark of the Web`）；本进度条目由紧随其后的文档交接提交记录。
- **未验证边界**：没有通过真实 GUI 启动并肉眼确认用户蓝窗是否消失；SmartScreen 是系统信誉/签名机制，清理本机 MotW 无法承诺对未知发布者提示 100% 消除。对陌生机器完全无提示需要受信任 Authenticode 签名与信誉积累，不是免费开源或假证书能替代的。未发布 GitHub Release；`.upxs` 仍旧；未清理任何历史 dist/versions 或用户数据。

## 2026-12-24 16:27 通知失败根因修复与运行副本部署

- **三层根因**：① UI 新建任务弹窗把空的提醒输入保存成 `remind_before=null` 且仍显式 PATCH，覆盖了后端“有日期+时间默认 0”的默认值，旧任务从未进入 `due_reminders` 调度；② 旧实现只有托盘气泡（`Shell_NotifyIconW(NIM_MODIFY)`），在托盘不可用/受限环境会静默丢失，且发送前就标记已提醒；③ 桌面/开始菜单快捷方式直接指向工作区 `dist` 中带 NTFS `Low Mandatory Level` 的 exe，进程实际以 Low Integrity（令牌 IL=0x1000）运行，WinRT `Show` 返回 `0x80073D54`；即便 Medium 进程，WinRT `Setting` getter 偶发 `0x80070490` 也会错误阻断 `Show`。此外 AUMID 必须写入开始菜单快捷方式才能满足未打包 Win32 的 Toast 要求。
- **桌面通知重写**：`apps/desktop/src/notify.rs` 用 WinRT `ToastNotificationManager::CreateToastNotifierWithId("TodoSuper.Desktop")` + `ToastText02`，进程启动调 `SetCurrentProcessExplicitAppUserModelID`。`Show` 返回 `Ok` 才是发送成功；低完整性直接返回稳定码 `TOAST_LOW_INTEGRITY`；`Setting` 显式禁用仍返回 `TOAST_DISABLED_*`，查询失败不阻断 `Show` 而由 `Show` 结果决定。`apps/desktop/src/main.rs` 的 `deliver_due_reminders(store, &mut retry, notify)` 失败保持 `reminded=0`，每任务最多 5 次尝试，失败退避 15/30/60/120 秒，之后本次进程跳过、下次启动重试；成功才 `mark_reminded`，失败批次只兜底打开主窗一次，成功且托盘不可用时也打开主窗。日志写 `reminder: due= attempted= accepted= failed= skipped= errors= ids=`、逐项失败稳定码和 `notify-test: ok=... code=...`。
- **设置页/任务弹窗**：设置新增“发送测试通知”，调用仅桌面端拦截的 `POST /api/notify/test`（需要 `x-todo-token`，不进 headless/MCP），界面显示 `{ok, code, message}`。新建/编辑任务改用“到期提醒”复选框 + 提前分钟数（0–10080 整数）；新建默认勾选 0 分钟，仅对同时有 `due` 与 `due_time` 的任务生效；取消勾选或缺少日期/时间保存为 `null`，旧任务的 `null` 不因打开编辑自动开启；快捷添加 PATCH 后失败不再静默。`apps/ui/reminders.test.js` 覆盖默认值/保存/null/范围/测试按钮接线。
- **运行副本与 AUMID**：新增 `packaging/shortcut-aumid.ps1`（通过 `IPropertyStore` 写/读快捷方式 `PKEY_AppUserModel_ID`，安装器和快捷方式脚本共用）与 `packaging/deploy-runtime.ps1`（将 payload 中 exe/loader/MCP/更新器/文档/skills 白名单复制到 `%LOCALAPPDATA%\Programs\TodoSuper\versions\<build>` 而绝不复制运行数据，目录已存在则另起后缀）。`scripts/package.ps1` 打包后自动部署新 runtime，再让桌面/开始菜单快捷方式指向该 Medium 副本；`install.ps1`、`build-installer.ps1`、`update-shortcut.ps1`、`scripts/test-shortcut.ps1` 同步支持/校验 AUMID。旧 `dist` 和旧安装目录保留，不删用户数据。
- **隔离真实进程证据**（详见 `docs/reminder-toast-verification.txt`）：新 runtime 的 `POST /api/notify/test` 返回 `{"code":"SHOWN","message":"Windows accepted the notification.","ok":true}`；临时数据里 due=2026-12-24 16:29、remind_before=0 的任务在轮询后日志为 `reminder: due=1 attempted=1 accepted=1 failed=0 skipped=0 errors=0 ids=567688f0ee9e`，SQLite `reminded=1,status=open`。默认单实例名（无 `TODO_SUPER_INSTANCE_ID`）启动成功且 `tray added=true lasterr=0`、测试通知 `code=SHOWN`。清理了本轮临时目录；删除低完整性测试在 payload 内误生成的那一个 `TodoSuperData` 夹具（仅测试进程创建），最终 payload 与 zip 均不含运行数据。为让新快捷方式可启动，先温和关闭旧低完整性进程 28068、再结束占用单实例 mutex 的旧安装残留进程 11972；没有编辑真实用户数据库。
- **最终测试（本轮重跑）**：`cargo test --workspace --offline` → 37 passed / 0 failed（core 17、reminders_api 4、two_axes 5、desktop 9、MCP 2）；`node --check apps/ui/app.js` 退出 0；`node --test apps/ui/layout.test.js apps/ui/utility-buttons.test.js apps/ui/reminders.test.js apps/utools-plugin/tests/plugin.test.js` → 33 tests / 33 pass / 0 fail；`scripts/test-updater.ps1` → 26 断言通过；`scripts/test-shortcut.ps1` → 15 断言通过（预期负例 stderr）；`verify-mcp.py --exe dist/TodoSuper-0.1.0-win-x64-build-20261224-162759/todosuper-mcp.exe --report docs/mcp-verification.json` → stdio 43 + HTTP 14（57 断言、11 工具）通过、temp_cleaned=true。包内最终 exe SHA-256 `ae549839…`，与 runtime 相同。
- **提交记录**：代码、测试、证据与文档修复提交为 `5b3f7c6`（`fix: deliver reliable native Windows toast reminders`）；本进度条目由紧随其后的文档交接提交记录，最终 HEAD 与推送状态以该提交为准。
- **未验证边界**：自动化只能证明 Windows 接受 Show 并写入 ACK；没有人工看到横幅，需用户用桌面/开始菜单快捷方式启动后点“设置 → 发送测试通知”复测。线上 GitHub Release 与官方 `.upxs` 不在本轮范围。数据提示：旧低完整性构建曾回退到各自 `dist\...\TodoSuperData`，新 Medium runtime 默认使用 `%APPDATA%\TodoSuper`；本轮未迁移/合并任何历史回退数据，避免擅动用户数据。

## 2026-12-24 收尾修复

- **提醒不再静默丢失**：`apps/desktop/src/main.rs` 保留现有 Windows 托盘气泡通知机制，但 `show_balloon` 现在返回布尔值；`deliver_due_reminders` 先调用通知，只有 `Shell_NotifyIconW(NIM_MODIFY)` 成功才 `mark_reminded`。失败（含托盘尚未注册、接口返回错误）保留未提醒状态并在下一轮重试；提醒失败时提供一个已打开的就绪页面，每轮失败只主动显示一次，避免每次轮询抢焦点。证据见 `docs/reminder-verification.txt`。真实受沙箱限制进程实测到 `tray added=false lasterr=5` 时 `due=1 accepted=0 failed=1 errors=0` 且数据库 `reminded=0 status=open`；正分支由隔离单测 `reminder_tests` 覆盖，未声称在本会话实际看到系统气泡。确实成功送达的正值系统分支尚未在真实 OS 会话观测，按用户排除项未做气泡目视确认。
- **顶栏工具按钮**：`apps/ui/index.html` / `style.css` 将番茄钟、统计按钮改为带图标与文字的 `.btn.util-btn`，激活态样式改为 `.util-btn.active`，适配多缩放/最小窗口；`apps/ui/utility-buttons.test.js` 做无浏览器几何/样式契约测试，`docs/buttons-before-*.png` 与 `docs/buttons-after-*.png` 留存修改前后对照。
- **MCP/Skill 文档**：`docs/MCP.md`、`skills/todosuper/SKILL.md` 明确数据目录解析优先级（`--data-dir`/`TODO_SUPER_DATA_DIR` → `%APPDATA%\TodoSuper` → `%LOCALAPPDATA%\TodoSuper` → 程序目录 `TodoSuperData` → 临时目录）、各端共享同一数据库的固定方法、`importance`/`urgency` 独立 0–4 及旧 `priority` 兼容规则、tools 速查/黑盒验证入口。`scripts/verify-mcp.py` 对最终打包的 `todosuper-mcp.exe` 做 stdio + HTTP 黑盒验收，报告落盘 `docs/mcp-verification.json`。
- **打包/快捷方式加固**：`scripts/package.ps1` 不再删除已有可执行/运行数据的 payload 目录，而是发布到新的带时间戳干净目录；`scripts/build-installer.ps1` 仅复制白名单发行输入，不把 `TodoSuperData`、数据库、日志扫进安装包。新增 `packaging/update-shortcut.ps1` 只创建/重定向 TodoSuper 自己的桌面与开始菜单 `.lnk` 并回读验证目标和图标，不启动/结束进程；`scripts/test-shortcut.ps1` 覆盖旧快捷方式更新、他应用快捷方式不动、缺失可执行拒绝等。`scripts/test-updater.ps1` 优先选用不带运行数据的干净构建，避免复制到正在使用的 WebView2 文件而误报。
- **本轮最终重建**：`scripts/package.ps1` 在 14:47 成功重建三个 release exe、绿色包、Setup zip、uTools 源码 zip，并更新本机桌面/开始菜单快捷方式指向最新绿色目录（非安装目录）。最终产物不含运行数据；清单见上。
- **未在本轮完成**：官方 `.upxs` 未用新打包重新生成，仍是上轮 18:26 的官方旧版；上架提交、真实 GitHub Release 的在线下载替换重启也未做（均不属于本轮可在无用户账号/无官方 GUI 操作下安全完成的自动验证）。

## 验证记录（2026-12-24 最终）

- `cargo test --workspace --offline`（设置 `TMP/TEMP` 到仓库 `.tmp/cargo-tmp`，避免系统 Temp 写入被沙箱拒绝）：**31 passed / 0 failed** —— todo-core 单元 17、reminders_api 4、two_axes 5、desktop 3（含 `reminder_tests` 2 与图标 1）、MCP transport 2。此前一次尝试仅因默认系统 Temp 不可写而链接失败，改用可写临时目录后全通过。
- `node --check apps/ui/app.js` 通过；`node --test apps/ui/layout.test.js apps/ui/utility-buttons.test.js apps/utools-plugin/tests/plugin.test.js`：**30 tests / 30 pass / 0 fail**。修正了两处时间相关的测试资产：布局契约改检查实际生效的 `.btn.util-btn.active`；uTools 重复任务集成测试改用固定未来到期日 `2099-01-01`（下一期 `2099-01-02`），不再绑定运行当天（原写成 2026-12-23 的断言在次日会误报；核心 `recur.rs` 的“逾期完成推进到未来”策略未改，已有单测覆盖）。
- `python scripts/verify-mcp.py --exe dist/TodoSuper-0.1.0-win-x64-build-20261224-144740/todosuper-mcp.exe --report docs/mcp-verification.json`：**通过**，stdio 43 条断言、11 个工具全部真实调用；HTTP 14 条断言；报告记录的 exe SHA-256 为 `09c56b14…`，临时数据清理成功。
- `powershell scripts/test-shortcut.ps1`：**12 条断言通过**，临时目录 removed；负例 stderr 是预期拒绝路径。
- `powershell scripts/test-updater.ps1`：**26 条断言全过**（同版本跳过、正常升级保留 MCP/无关文件、缺校验/坏哈希/路径穿越拒绝、复制失败回滚旧版本并清理本次新增等）。
- 打包后核对：新增绿色 zip 与 Setup zip 均包含最终 `todo-super.exe`、sidecar MCP、Skill、最新 `docs/MCP.md`；未包含 `TodoSuperData`、数据库或日志；绿色包解压目录 `...-build-20261224-144740` 为干净交付目录。旧 `dist/TodoSuper-0.1.0-win-x64/` 目录保留未删（可能属于用户运行中的数据），新产物不再写回它。

## 验证记录（2026-12-23 历史）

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
- `30b7dfa` fix: harden reminders and release packaging —— 2026-12-24 最终修复与证据：提醒仅成功送达才 ACK、失败重试；顶栏工具按钮、MCP 文档、打包/快捷方式加固、全量测试与本报告，已推送到 origin/main（后续仅追加本条基线记录）。
