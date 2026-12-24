# TodoSuper 工程开发规则（AGENTS.md）

生效日期：2026-12-24（Asia/Shanghai）。适用于本仓库根目录及全部子目录。任何 agent 接手本工程，先读本文件、`PROGRESS.md`、`README.md`；若修改涉及构建、安装、更新或 MCP，再读对应文档。项目规则优先于个人习惯；代码、脚本和可复现实测优先于历史说明，发现文档与现役行为冲突要报告并同步文档。

## 1. 项目定位与当前方向

- TodoSuper 是免费的本地待办应用：Rust 核心 + 桌面壳，Windows 桌面端优先。桌面本体是 `todo-super.exe`；MCP Server 是独立的 `todosuper-mcp.exe` + `skills/todosuper/SKILL.md`，**不依赖 uTools、不依赖联网或付费服务**即可直接操作本地待办。
- **本机现役用户数据（2026-12-24 17:47 迁移完成）**：固定为 `%APPDATA%\TodoSuper`（`todos.db` 及同目录 WAL/SHM、`backups\`、`ui\` 等）；旧 `dist` 下 `TodoSuperData` 已迁入并原样保留为只读历史归档，完整备份在仓库外 `..\todo-super-data-backups\migration-20261224-174034`。后续发包、升级、重装不得更改该主数据目录，不得把旧 `dist` 数据再当作现役数据源。
- **自 2026-12-24 起，uTools 插件开发暂停；是否恢复由用户决定。** 除用户明确要求维护插件或生成发布物外，不主动改插件功能、不操作 uTools 官方开发者工具、不提交插件市场。`README.md` / `PROGRESS.md` 中 uTools 已完成能力的记录属于历史与现状资料，不代表当前继续推进该路线。
- 当前投入顺序：Rust 桌面本体与内置 MCP/Skill 的稳定性、可用性、数据和分发质量优先。重要程度 `importance` 与紧急程度 `urgency` 是独立双轴（各 0–4），旧单轴 `priority` 只做兼容，不能把双轴重新合并成单优先级模型。

## 2. 目录地图

| 路径 | 职责与注意点 |
|---|---|
| `apps/desktop/` | Rust 桌面壳（tao + wry/WebView2）：主窗、置顶便签、托盘、提醒、本机 HTTP API、自动更新入口；`src/main.rs`、`build.rs`（windres 编入图标）。 |
| `apps/headless/` | 无窗口后端 `todosuper-server`，供 uTools 插件与测试使用，和桌面端复用同一 `todo-core` 与数据目录规则。 |
| `apps/mcp/` | 独立 `todosuper-mcp`：stdio 与本机回环 HTTP；集成测试 `tests/transport.rs`。 |
| `crates/todo-core/` | 核心库：模型、SQLite Store、自然语言解析、重复规则、双轴、统计、备份、更新逻辑、本机 API；`src/paths.rs` 解析数据目录。 |
| `apps/ui/` | 共享原生前端 `index.html`、`app.js`、`layout.js`、`style.css`、`sticky.html` 及测试。`apps/desktop/src/main.rs` 与 `apps/headless/src/main.rs` 通过 `include_str!` 在**编译期**嵌入这些文件；改 UI 后必须重新构建（发包时重新运行 `scripts\package.ps1`），改 `dist\` 内副本无效。 |
| `apps/utools-plugin/` | uTools 8 插件源码（`plugin.json`、`preload.js`、`lib/`、测试等）；当前暂停，勿当作主线主动开发。 |
| `packaging/` | `install.ps1`、`uninstall.ps1`、`update.ps1`、`update-shortcut.ps1`、`deploy-runtime.ps1`（把 release 白名单原位部署到固定 `%LOCALAPPDATA%\Programs\TodoSuper`，清除发布文件的 `Zone.Identifier`，安全停止运行中的 TodoSuper 并保留数据/旧文件）、`shortcut-aumid.ps1`（写/读 PKEY_AppUserModel_ID）、`Install.cmd`、`desktop-readme.txt`：每用户安装/卸载、应用内更新器、快捷方式维护。 |
| `scripts/` | `package.ps1` 总打包；`build-installer.ps1`、`build-utools-plugin.ps1` 子步骤；`verify-mcp.py` 黑盒验收；`test-updater.ps1`、`test-shortcut.ps1`、`test-deploy.ps1` 隔离回归。其余工具脚本不是发布主链。 |
| `skills/todosuper/SKILL.md` | 随桌面包发布的 Agent Skill，说明 11 个 MCP 工具用法与数据边界。 |
| `docs/` | `MCP.md`、`INSTALL.md`、`utools-offline-upxs.md` 等说明，以及验证报告与截图证据（如 `docs/mcp-verification.json`、`docs/reminder-verification.txt`、`docs/install-deploy-verification.txt`、`docs/buttons-before-*.png`、`docs/buttons-after-*.png`）。 |
| `dist/` | 本地产物目录，**被 `.gitignore` 忽略，不入 git**。含绿色包、Setup、uTools 源码 zip 与历史目录；详见第 4 节。 |
| `assets/`、`notes/` | 图标/截图素材、历史笔记（`notes/` 被忽略）；都不是运行时数据的存放处。 |

工程没有 `package.json`（前端为原生 HTML/CSS/JS，不需要 Node 包管理器）；Rust workspace 由根 `Cargo.toml` 管理，成员为 `crates/todo-core`、`apps/desktop`、`apps/headless`、`apps/mcp`。

## 3. 构建与测试

环境：Windows 10/11 x64、Rust stable（GNU 或 MSVC 工具链均可，见 `README.md`）、WebView2 Runtime；测试另需 Node、Python 3、Windows PowerShell。以下命令在仓库根目录执行。

### 3.1 已知环境坑与可用环境

- **临时目录坑**：受限环境里默认 `%LOCALAPPDATA%\Temp` 可能不可写，cargo 链接会失败：`Cannot create temporary file in C:\Users\admin\AppData\Local\Temp\: Permission denied`。构建/测试前必须把 `TMP` 和 `TEMP` 指到有写权限的目录（推荐 `.tmp\cargo-tmp`）。**MSVC/Windows 工具链要求 `TMP`/`TEMP` 是 Windows 盘符绝对路径**，如 `D:\...\todo-super\.tmp\cargo-tmp`；不要把 MSYS/Git Bash 风格的 `/d/...` 传给 MSVC 的 `link.exe`/`cl.exe`。本机 2026-12-24 最近一轮全量验证实际使用 `x86_64-pc-windows-gnu`（rustc 1.100.1），未在 MSVC 下复验；切换工具链时不要照搬本机 `.tools\mingw` 的 PATH。
- **本机工具位置**：cargo/rustup/MinGW 位于仓库上一级 `..\.tools\cargo`、`..\.tools\rustup`、`..\.tools\mingw\mingw64\bin`，不在仓库内也不能提交；`.cargo/config.toml`、`.tools/`、`scripts/env.sh` 是机器相关且被忽略的本地文件。Node 不在系统 PATH，本机实际可用 `C:\Users\admin\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\node\bin\node.exe`（v24.22.3）；本机内置 Python 为 `C:\Users\admin\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe`（3.12.14）。其他机器用 PATH 中真实的 `cargo`、`node`、`python` 即可，不要把这些宿主路径写死进仓库脚本。
- 本机 PowerShell 可先执行以下环境准备（`Resolve-Path` 会得到 Windows 盘符绝对路径，路径随仓库所在盘符变化；若工具已在 PATH 且 Temp 可写，可省略对应行）：

```powershell
$env:CARGO_HOME   = (Resolve-Path '..\.tools\cargo').Path
$env:RUSTUP_HOME  = (Resolve-Path '..\.tools\rustup').Path
$env:PATH         = "$(Join-Path $env:CARGO_HOME 'bin');$((Resolve-Path '..\.tools\mingw\mingw64\bin').Path);$env:PATH"
New-Item -ItemType Directory -Force .tmp\cargo-tmp | Out-Null
$env:TMP  = (Resolve-Path '.tmp\cargo-tmp').Path
$env:TEMP = $env:TMP
```

### 3.2 构建命令

```powershell
# 单个桌面 release；产物在 target\release\todo-super.exe，必须与 WebView2Loader.dll 同目录分发
cargo build --release -p todo-super

# 正式发布统一走总脚本：会构建 todo-super、todosuper-server、todosuper-mcp 三套 release 并打包
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\package.ps1
```

不要直接复制 `target\release\*.exe` 当发行包；正式包还包含 `WebView2Loader.dll`、`todosuper-mcp.exe`、`update.ps1`、`version.txt`、`docs\MCP.md`、`skills\todosuper\SKILL.md` 等清单内容。

### 3.3 测试套件与通过标准（2026-12-24 最终基线）

```powershell
# Rust workspace：37 passed / 0 failed（core 17、reminders_api 4、two_axes 5、desktop 9（含 WinRT 通知/提醒重试）、MCP 集成 2）
cargo test --workspace --offline

# 混合 Node 测试：需先有可用的 node；本机可用 $node = 'C:\Users\admin\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\node\bin\node.exe'
node --check apps\ui\app.js
node --test apps\ui\layout.test.js apps\ui\utility-buttons.test.js apps\ui\reminders.test.js apps\utools-plugin\tests\plugin.test.js
# 当前基线：33 tests / 33 pass / 0 fail；第一项是语法检查

# 安装器/更新器隔离回归（只用临时夹具和本地打包文件，不联网，不改真实安装/数据）
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-updater.ps1
# 当前基线：31 条断言全部通过（含更新后 exe/dll/mcp/README/update.ps1 无 Zone.Identifier）
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-shortcut.ps1
# 当前基线：15 条断言通过（含 AUMID 写读校验）；负例的预期 stderr 不等于测试失败
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-deploy.ps1
# 当前基线：36 条断言全部通过；含固定目录安装/部署、MOTW 清理、旧数据保留及隔离真实进程优雅退出换包
```

脚本级 PowerShell 测试用 `powershell.exe`（Windows PowerShell 5.1）；这些 `.ps1` 当前为 ASCII 且兼容无 BOM 的 Windows PowerShell 5.1，改动时保持该兼容性，除非同步验证。

通过标准：相关命令退出码为 0，所有测试和断言通过；改代码后至少跑受影响的 Rust/Node 套件及 `node --check apps\ui\app.js`，发包前跑全部上述套件与 MCP 黑盒。当前数量是基线不是永久硬编码：增减测试时更新基线与 `PROGRESS.md`，不能删/弱化断言来换通过。真实 Windows 通知的目视确认、桌面窗口逐项手测等人工项不能由自动化通过替代，按第 7、11 节标注。

## 4. 发包流程与 `dist` 纪律

1. 确认工作树只含本次要发布的变更、测试全绿；需升版本时改 `apps/desktop/Cargo.toml` 的 `version`（`package.ps1`/`build-installer.ps1` 从它取版本，`build-utools-plugin.ps1` 从 `apps/headless/Cargo.toml` 取插件源码包版本）。构建/打包前先按 3.1 设置 `TMP/TEMP` 与工具环境。
2. 在仓库根目录运行 `powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\package.ps1`。正式发布**不得加 `-NoShortcuts`**。脚本依次编译三个 Rust release 包，向新的干净目录发布绿色 payload 并生成 zip，然后调用 `build-utools-plugin.ps1`、`build-installer.ps1`、`packaging/update-shortcut.ps1`。
3. **固定安装目录 + 快捷方式强制要求**：工作区目录在本机带 `Low Mandatory Level` 标签，从 `dist` 直接启动会被 Windows 降为低完整性，WinRT Toast 返回 `0x80073D54` 且数据目录回退到程序目录；浏览器下载的 zip 若带 Mark of the Web（`Zone.Identifier`），解压出的未签名 exe 还可能触发 Windows SmartScreen/安全警告。正常打包时 `package.ps1` 调用 `packaging\deploy-runtime.ps1 -PayloadDir <publishDir>`，把发布白名单原位复制到普通 `%LOCALAPPDATA%\Programs\TodoSuper`（不带运行数据、保留 `TodoSuperData`/旧 `versions`/其它旧文件；逐文件清 `Zone.Identifier` 并读回；读回 exe SHA-256）。有安装目录内进程时，仅对带新 `WM_APP+2` 优雅退出信号的当前桌面进程发退出请求并等它退出；无法确认或超时则报错，不覆盖正在运行的文件，不迁移/删除数据。随后 `update-shortcut.ps1 -ExePath "$env:LOCALAPPDATA%\Programs\TodoSuper\todo-super.exe"` 写桌面/开始菜单快捷方式、目标/工作目录/图标与 `TodoSuper.Desktop` AUMID 并回读。快捷方式必须指向固定安装根，不是 `dist` 或 `versions\<build>`。若手工重定向：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File packaging\update-shortcut.ps1 -ExePath "$env:LOCALAPPDATA\Programs\TodoSuper\todo-super.exe"
```

该脚本只创建/重定向 TodoSuper 自己的两个 `.lnk`，不启动或结束进程；它要求同目录存在 `WebView2Loader.dll`，读回不一致会抛错。快捷方式回归用 `scripts\test-shortcut.ps1`。

4. `dist\` 当前产物（版本占位以实际为准，`dist/` 不入 git）：
   - `TodoSuper-<版本>-win-x64-build-<时间戳>\`：本次干净绿色 payload 归档；若普通名 `TodoSuper-<版本>-win-x64\` 尚不存在则首次使用普通名。打包后的运行位置是固定 `%LOCALAPPDATA%\Programs\TodoSuper`（原位白名单部署，不带数据），快捷方式指向固定根；不要把 payload 当日常运行目录。`versions\` 是历史策略产物，只保留不清理。
   - `TodoSuper-<版本>-win-x64.zip`：免安装绿色包，也是自动更新器唯一接受的更新资产格式。当前 0.1.0 为 17:13 最终构建（`dist\TodoSuper-0.1.0-win-x64-build-20261224-171331\`，5,627,903 bytes，SHA-256 `f18d430c78c96c13a0cf2cde6dcc50c4706386114dd2ff2377161923534dfaee`）；最终 exe 9,341,776 bytes，SHA-256 `9beac4ceb2ccafdcd4d3e1f2008fbc1dc7853be2dbd0748038e2fa14320816d`，固定安装目录 exe 同哈希。payload 根目录只应有 exe/mcp/loader/update/version/README/docs/skills，不得有 `TodoSuperData`。17:13 重打包只因收尾更新了 `packaging\desktop-readme.txt` 并按原计划更新 `packaging\update.ps1`；最终 exe/dll/MCP 字节未变。
   - `TodoSuper-<版本>-Setup.zip`：每用户安装器包（解压后 `Install.cmd`，默认装到 `%LOCALAPPDATA%\Programs\TodoSuper`），**不是**更新器资产。当前 5,631,945 bytes，SHA-256 `66595e477aefdab18b8a33648e22772a04e84994e213c09d5c77d4076e286e9d`。
   - `TodoSuper-utools-plugin-<版本>.zip`：uTools 插件**源码包**（含 headless 后端，供官方开发者工具导入），不是 `.upxs`。当前 2,356,379 bytes，SHA-256 `5839b5169889a19b974593443892a99f98e0f0640230101ce373ba3ef6159c75`。
   - `TodoSuper-0.1.0.upxs`：**旧官方构建，禁止当最新版分发**。它由 uTools 官方开发者工具在 2026-12-23 18:26 生成（2,397,324 字节），不包含之后的展示改造、提醒修复与本轮调整；`package.ps1` 不生成也不会刷新 `.upxs`。不得把它改名/伪装成最新包，不得把源码 zip 改后缀冒充官方包。只有在用户明确恢复 uTools 工作并授权官方 GUI/账号操作时，才按 `docs/utools-offline-upxs.md` 重新生成并更新记录。
5. **旧构建目录只累积，不得擅自清**：`package.ps1` 永不删除已存在的普通 payload 目录或旧时间戳目录，因为其中可能有旧版 exe、历史 `TodoSuperData`/数据库、日志或 WebView2 锁；它只新建带时间戳的干净目录。`dist` 里已有多个历史目录（如 `-build-20261224-142432`、`-build-20261224-144740`）；其中两个旧 `TodoSuperData` 已于 2026-12-24 17:47 迁入 `%APPDATA%\TodoSuper` 并原样保留为只读历史归档（完整备份见 §1、§8），不再代表用户现役数据，也不得再被运行版或测试当作活动数据。删除/覆盖/移动任何旧目录前必须先向用户说明并取得明确确认；不得用通配删除或强杀进程解决锁定。`scripts\test-updater.ps1` 已优先选择不含 `TodoSuperData` 的干净最新构建，避免复制运行中文件。
6. 发包后的产物核对至少包括：新 exe、sidecar、Skill、文档存在；新 zip 不含 `TodoSuperData`、`*.db`、日志/备份；绿色包/安装包的最终哈希与大小写入 `PROGRESS.md`。发布到 GitHub Release 时只把绿色 `win-x64.zip` 与匹配的 `SHA256SUMS.txt` 作为更新资产，步骤见 `docs/INSTALL.md`；仓库当前尚无线上 Release，不能把离线隔离更新测试说成“线上更新已验证”。
7. **主数据目录冻结**：自 2026-12-24 17:47 起，本机现役用户库固定为 `%APPDATA%\TodoSuper`。后续发包、安装、更新、重装只更换运行文件，不得更改默认主数据目录或把现役读写重定向到 `dist`、安装目录、`versions` 或旧 `TodoSuperData`。两个旧 `dist\...\TodoSuperData` 已完整迁移并原样保留为只读历史副本（各 185 个文件；完整备份见 §1、§8），不得删除、覆盖或当回归夹具；如未来需要再次迁移或重建数据，必须先取得用户明确批准并完成带时间戳的完整备份。

## 5. MCP 验证与工具

- 独立 MCP 与 Skill 位于 `apps/mcp/` 与 `skills/todosuper/SKILL.md`，不依赖 uTools。11 个工具固定为：`todo_list`、`todo_search`、`todo_get`、`todo_create`、`todo_add`、`todo_update`、`todo_complete`、`todo_reopen`、`todo_delete`、`todo_stats`、`todo_projects`。改工具清单、Schema、注释或行为时同步更新 `docs/MCP.md`、Skill、`scripts/verify-mcp.py` 的预期集合与测试。
- 传输：stdio 为默认推荐（不监听端口）；HTTP 只允许回环地址并要求 token。协议、字段、权限与数据目录说明以 `docs/MCP.md` 为准。`todo_update` 改 `status` 不等于 `todo_complete`（后者负责重复任务生成下一期）；数据工具以本机 SQLite 为准，注意 `structuredContent` 约定。
- **隔离是硬要求**：任何 MCP 黑盒、手工或自动化测试都必须使用临时 `--data-dir <临时目录>` 或 `TODO_SUPER_DATA_DIR=<临时目录>`；`scripts/verify-mcp.py` 自行创建唯一临时目录并在 `finally` 清理。禁止把测试指向默认 `%APPDATA%\TodoSuper`、`%LOCALAPPDATA%\TodoSuper`、程序目录的 `TodoSuperData` 或任何真实用户数据库，禁止为测试删除真实任务。清理只删除本次测试创建的临时路径。
- 验证命令（Rust 集成 + 对最终打包 exe 的协议黑盒）：

```powershell
cargo test -p todosuper-mcp --offline
$payload = 'dist\TodoSuper-0.1.0-win-x64-build-20261224-171331'   # 最新干净构建；重新打包后改成本次 publishDir
python scripts\verify-mcp.py --exe "$payload\todosuper-mcp.exe" --report docs\mcp-verification.json
```

`scripts\verify-mcp.py` 退出码 0 才通过；stdio 真正调用全部 11 个工具，HTTP 验证健康检查/鉴权/协议协商/真实调用。当前基线：11 工具、stdio 43 条断言、HTTP 14 条断言，共 57 条，`temp_cleaned=true`。报告写入 `docs/mcp-verification.json`（含被测 exe SHA-256、调用与断言清单，临时数据清理），该报告是仓库文件，重新验证后随变更记录/提交。HTTP token 等同真实数据访问权：测试用临时 token，不把 token、PAT 或用户真实配置写进仓库、文档、报告或截图。

## 6. UI 改动纪律

- 共享主界面与便签的 UI 源在 `apps/ui/`；`apps/desktop` 和 `apps/headless` 都通过 `include_str!` 编译期嵌入 `index.html`、`app.js`、`layout.js`、`style.css`、`sticky.html`。`apps/utools-plugin/index.html`、`sticky-win.html` 是 uTools 宿主包装/独立便签壳，不要复制业务 UI 或改它们来替代 `apps/ui/` 修复。改完必须重新 `cargo build`/发包；只改 `dist` 或 `target` 无效。前端测试和证据放 `apps/ui/*.test.js`、`docs/`。
- **改前复现、改后同视角复验**：动手前在受影响视图/主题/窗口尺寸与缩放下截图复现并留存（`docs/`）；改后在同一视角复验，并覆盖多个窗口尺寸与 Windows 缩放（如 100%/125%/150%）检查工具栏、顶栏、侧栏、最小窗口是否有截断、重叠、不可点。现有样例：`docs/buttons-before-1196x800-dsf1.png` 与对应的 `docs/buttons-after-1196x800-dsf1.png`，after 证据还覆盖 `1024x720`、`900x640`、`980x640` 及最小窗口/缩放；在 `PROGRESS.md` 写明验证的尺寸、缩放、方法与结论。改前截图不得被“after”覆盖；不要只凭 CSS 静态推断几何已正确。
- 自动化至少跑 `node --check apps\ui\app.js`、`node --test apps\ui\layout.test.js apps\ui\utility-buttons.test.js apps\ui\reminders.test.js apps\utools-plugin\tests\plugin.test.js`；涉及结构/样式契约时新增或更新 `apps/ui/utility-buttons.test.js` 等回归。桌面窗口的逐项手测由用户负责，agent 不声称已经手测全部窗口。
- **分类与展示分离不可破坏**：左侧分类只决定任务范围（`all`、`today`、`inbox`、`planned`、`done`、`project`、`tag`）；同一范围有四种展示 `list`、`quadrant`、`board`、`calendar`，共用同一份任务集合，切换展示不能丢已完成、已取消或无日期任务。纯展示规则集中在 `apps/ui/layout.js` 的 `TodoLayout`（`CATEGORY_VIEWS`、`LAYOUTS`、布局选择、拖拽语义等）；不要让四象限/看板/日历各自请求隐藏数据集，不要把展示形式改回旧式独立视图。番茄钟 `focus` 与统计 `stats` 是独立工具页，不是任务展示形式。保持设置 `default_layout`、`remember_layout`、`last_layout` 的既有语义：`remember_layout` 默认开启；开启时手动切换会写入 `last_layout` 并在重启/切分类后保留，关闭时手动切换只在当前会话生效、切分类回到 `default_layout`；修改默认布局会清空 `last_layout` 并立即应用。四象限使用独立的 `importance`/`urgency` 两轴（≥3 为高），拖拽跨象限走 `quadrantPatch`：只把目标象限需要的轴抬到 ≥3、把不需要的轴压到 ≤2，保留正向轴已有的高值；看板跨列走 `statusAction` 的 `complete`/`reopen`/PATCH 语义，重复任务完成必须照常生成下一期。

## 7. 通知 / 提醒已知边界

- **2026-12-24 气泡实测未弹的根因（只读取证；当时数据位置为历史记录）**：用户最新版当时实际数据在 `dist\TodoSuper-0.1.0-win-x64-build-20261224-144740\TodoSuperData\`（该旧库已于 2026-12-24 17:47 迁入 `%APPDATA%\TodoSuper`，旧目录原样只读保留，见 §1、§8），任务“提醒我看通知”（旧标题“测试桌面通知”） `due_time=15:07, remind_before=NULL, reminded=0, status=open`；`due_reminders` SQL 要求 `remind_before IS NOT NULL`，所以它从未进入提醒调度，日志也没有 `reminder:` 行。运行进程同时处于低完整性（IL=0x1000 LOW）且历史日志有 `tray added=false lasterr=5`，这是次要客观因素，不能再说用户正常桌面环境只是“受限会话导致没弹”。旧版 UI 新建弹窗把空提醒输入保存为 `null` 且仍显式发送，覆盖了后端“有日期+时间默认 0”的默认值，这是普通用户也会踩到的交互缺陷。
- **当前桌面提醒路径**：`apps/desktop/src/notify.rs` 用 WinRT `ToastNotificationManager::CreateToastNotifierWithId("TodoSuper.Desktop")` + `ToastText02` XML；`main()` 启动时调 `SetCurrentProcessExplicitAppUserModelID`。`packaging/shortcut-aumid.ps1` 用 `IPropertyStore` 写/读快捷方式 `PKEY_AppUserModel_ID`；`update-shortcut.ps1` 与 `install.ps1` 创建快捷方式后必须读写校验，`build-installer.ps1` 必须把 helper 打进安装包。没有带该 AUMID 的开始菜单快捷方式时，WinRT Toast 对未打包 Win32 应用会报 `TOAST_DISABLED_FOR_APP` 或 `TOAST_SHOW_FAILED_*`。
- **2026-12-24 16:27 实测根因补充**：除 UI 空提醒保存为 null 外，快捷方式曾直接指向 `dist` 下的 Low 标签 exe，进程以 Low Integrity 运行（令牌 IL=0x1000），WinRT Toast 报 `0x80073D54`；另 `Setting` 查询偶发 `0x80070490` 不应阻断 `Show`。现 `notify.rs` 对低完整性直接返回稳定码 `TOAST_LOW_INTEGRITY`；`Setting=Enabled/Disabled*` 仍判失败，查询错误则继续调用 `Show` 由其决定。运行副本由 `deploy-runtime.ps1` 复制到 Medium 目录后启动；`Show` 被 Windows 接受且日志 `accepted` 才 ACK。
- **2026-12-24 16:53 SmartScreen / MotW 边界**：用户反馈从快捷方式启动仍见 Windows 保护提示。只读核查当前 `%LOCALAPPDATA%\Programs\TodoSuper` 的 exe/dll 无 `Zone.Identifier`、Defender 无拦截图、SmartScreen 事件通道未启用，无法证明本次蓝窗的直接触发；本机新构建的 exe/dll 也无 MotW，外层面 zip 可被浏览器打上 MotW。现 `deploy-runtime.ps1` 固定原位安装并从 stage 与目标双清发布文件 MotW；`install.ps1`、`update.ps1` 同样清更新文件 MotW 且只动发布白名单，不动用户数据。仍为未签名 exe（`Get-AuthenticodeSignature` 为 `NotSigned`）；清理 MotW 不等于获得数字签名/信誉，用户需复测实际是否还弹。不自建“免费根证书”欺骗系统；自签名证书仅本机可被指定信任，但他人首次安装仍会警告，不解决对外分发。不要承诺 100% 消除 SmartScreen。
- **发送、ACK 与有限重试**：`deliver_due_reminders(store, &mut retry, notify)` 的 `notify` 返回 `Result<(), String>`；只调用 `notify::send_toast`，只有 `ToastNotifier.Show` 返回 `Ok` 后才 `mark_reminded`。失败/未接受必须保持 `reminded=0`；`ReminderRetry` 每任务最多 5 次尝试，失败后退避 15/30/60/120 秒，之后在当前进程跳过（`gave_up_until_restart`），数据库仍未提醒，下次启动重新获得预算；成功才清空重试记录。日志摘要为 `reminder: due= attempted= accepted= failed= skipped= errors= ids=`，每个失败另有 `reminder: id= error= attempts= action=retry_in=Ns|gave_up_until_restart`，`error` 含稳定原因码与说明。失败批次只 `ShowMain` 一次（`reminder_fallback_open`），无失败时复位；若 `accepted>0` 且 `TRAY_OK=false` 也显示主窗口兜底。不要回退成先标记再发送、忽略具体错误码或无限每 15 秒重试刷屏。
- **测试入口与 UI 语义**：设置页“桌面提醒 → 发送测试通知”调用仅桌面端拦截的 `POST /api/notify/test`（需 `x-todo-token`，不进入 todo-core/headless/MCP），返回 `{ok, code, message}` 并把 `notify-test: ok=... code=...` 写日志。失败码包括 `TOAST_LOW_INTEGRITY`、`TOAST_DISABLED_FOR_APP`、`TOAST_DISABLED_FOR_USER`、`TOAST_DISABLED_BY_POLICY`、`TOAST_CREATE_NOTIFIER_FAILED_*`、`TOAST_XML_INVALID`、`TOAST_SHOW_FAILED_0x...` 等。任务弹窗使用“到期提醒”复选框 + 提前分钟数；新任务默认开启（0 分钟），只对同时有 `due` 和 `due_time` 的保存生效，关闭或缺少日期/时间保存为 `null`；分钟数须为 0–10080 整数。旧任务原本 `remind_before=null` 保持关闭，不因打开编辑而自动开启。
- **取证边界**：单测 `reminder_tests` 覆盖失败退避、成功才 ACK、有限重试后仍 pending、重启后恢复；`notify::tests` 覆盖低完整性阈值、XML 转义/截断/时间文案；隔离真实进程测试通知与到期提醒（Show 接受、日志 accepted=1、DB reminded=1）写入 `docs/reminder-toast-verification.txt`。`docs/reminder-verification.txt` 保留的是旧托盘气泡时代受限会话的失败证据（`Shell_NotifyIcon(ADD)` 返回 ERROR_ACCESS_DENIED(5)、`added=false lasterr=5`），不代表当前 WinRT 路径。WinRT `Show` 返回成功只能说明 Windows 接受请求，不等于肉眼看到横幅；真实目视由用户复测，报告必须把“单测/隔离进程日志显示 Show 接受”和“真实桌面目视送达”分开写。不要恢复旧的 `Shell_NotifyIconW(NIM_MODIFY)` 气泡路径作为桌面提醒主通道。

## 8. 数据与安全

- **本机现役数据位置与冻结口径（2026-12-24 17:47 迁移完成）**：用户真实数据固定为 `%APPDATA%\TodoSuper`（`todos.db` 及同目录 WAL/SHM、`backups\`、`ui\`、`desktop.json`/日志等），迁移后由最新安装版正常启动确认 API 返回 5 个任务。旧 `dist\TodoSuper-0.1.0-win-x64\TodoSuperData`（空库）与 `dist\TodoSuper-0.1.0-win-x64-build-20261224-144740\TodoSuperData`（1 个任务）均已迁入、原样保留不改；迁移前完整备份固定在仓库外 `D:\Documents\deepseek-harness\default-workspace\todo-super-data-backups\migration-20261224-174034`，旧目录与备份均为只读归档，不是现役数据源。后续发包不得更换主数据目录（§4 第 7 条）。`--data-dir` / `TODO_SUPER_DATA_DIR` 及解析器的回退分支只服务测试、隔离或通用运行时容错，不是把真实数据切到 `dist`、安装目录或临时目录的授权。**严禁删除、覆盖、迁移、重建或写入用户真实数据库/备份/安装目录来跑测试**；不要强杀用户正在用的 TodoSuper 进程或覆盖锁定中的 exe/WebView2 数据。安装/更新/卸载默认保留数据，`-PurgeData` 之类破坏性操作不是开发测试手段。
- 所有自动化测试只用隔离临时目录/临时数据库，并在 `finally` 清理自己创建的临时路径；清理前核对绝对路径只属于测试夹具，不对 `dist`、`%APPDATA%`、`%LOCALAPPDATA%` 或整个工作区做通配递归删除。测试创建的任务不写入真实库；`scripts/verify-mcp.py` 已按此实现。
- 发行物只收白名单：不得把 `TodoSuperData`、`*.db`、`*.db-wal`、`*.db-shm`、日志、备份、cookie/WebView2 缓存、本地工具链或测试夹具打进 zip/安装器/提交。`scripts\package.ps1` 新目录机制与 `scripts\build-installer.ps1` 白名单不可绕过。`dist/`、`target/`、`.tmp/`、`.cache/`、`.smoke-data/`、`.tools/`、`.cargo/` 等本地产物/配置已被 `.gitignore` 忽略，不要强制 `git add -f`。
- 凭据与密钥不入仓、不入文档、不进截图/聊天：GitHub token 存本机 credential store，只通过本机 helper；MCP HTTP token 只用于本机临时验证，不复用/泄露真实 token，不写进 `docs/mcp-verification.json` 或日志。项目不引入付费依赖；任何账号登录/发布/上架/付费操作交用户本人，不能绕过。

## 9. Git 工作流与交接

- 提交粒度按可独立理解的变更拆分：一个提交只解决一件事，代码与其测试/必要文档/证据一起提交；纯文档记录或基线更新可单独提交。提交前 `git status --short`、检查 `git diff --cached --stat`，**只暂存本轮自己产生的文件**（优先 `git add <具体路径>...`，不要盲目 `git add -A` 把别人/用户改动或生成物带入）。不提交密钥、运行数据库、`dist/`、`target/`、截图临时目录；不重写已推送历史/强推。
- 远端 `origin` 为 `https://github.com/syh190819/todo-super.git`，默认分支 `main`。推送统一走本机既有 gh-push helper（在仓库根目录）：

```bash
bash C:/Users/admin/.dsh/gh-push.sh
# 等价可带参数：gh-push.sh [remote] [branch]，默认 origin / 当前分支
```

  该脚本在本机用已保存的凭据和本地转发代理推当前分支；不要把 PAT 写入仓库/文档或要求用户手动粘贴。推送失败时保留本地提交、报告具体失败与未推送状态；不要改远端地址、不要全局关闭 TLS 校验、不要泄露凭据，也不要绕过既有 helper 自行拼代理或改安全配置。
- **`PROGRESS.md` 必须同步更新**：每次功能/修复/发包/验证/方向变化后更新顶部更新时间与结论，记录改了什么、真实命令结果、产物哈希、未验证边界、提交号；历史轮次保留不删改事实。README/使用手册/`docs/INSTALL.md`/`docs/MCP.md`/Skill 在行为或命令变化时同步；不要留在过期口径。只做文档任务也按用户当次范围提交对应文档，不顺手改代码。提交后确认工作树干净、HEAD 与 `origin/main` 对齐，并在最终报告给出提交号与推送状态。

## 10. GUI 纪律与审批

- 优先级：① 接口、MCP、文件队列/脚本等结构化自动化；② 其次 cua-driver 后台输入（不抢鼠标、不切换前台）；③ 只有 cua-driver 明确返回 `background_unavailable`，或目标是提权窗口被 UIPI 阻断且已先向用户说明原因，才允许回退前台 GUI。**禁止直接用 windows-mcp 的 Click、Type、Move、MultiEdit、MultiSelect、Scroll、Shortcut、App 等前台点击/输入/移动类工具。**
- 每次 GUI 操作前后记录光标位置与前台窗口（标题或 HWND）作为证据；多对话 GUI 任务必须串行，不得并行抢占前台、鼠标或键盘。尽量用接口/临时目录验证，不操作真实桌面数据或 uTools 开发者工具（后者当前暂停且需用户明确授权）。涉及发布上架、登录、账号、付费、真实 GitHub Release、清理用户旧构建/数据或其他需用户批准的动作，先停下在回复中说明需要什么批准/信息，不绕过也不默默代替。

## 11. 汇报格式与真实性口径

- 结论先行；分项说明“完成情况 / 实际验证与测试结果 / 提交号 / 卡点与未验证边界”。开头注明本轮实际已读哪些 `AGENTS.md`（全局 `C:\Users\admin\.dsh\AGENTS.md` 与工程根 `AGENTS.md`，或缺失时回退读了哪些项目记忆/规则文件），并点明关键约束；未读不得声称已遵循。若规则或数据冲突，先报告。
- 术语分清：**已核实**＝本轮直接运行的命令/测试输出或直接读到的代码、文件、产物；**仅声称**＝文档/历史记录/上轮总结提到但本轮未重跑，须标明来源；**需用户手测**＝真实桌面气泡目视、桌面窗口逐项体验、uTools 官方账号上架、真实用户环境人工验收等。无证据写“未验证/未运行”，不得把文档声称升级为本轮已验证，不得把失败说成通过。报告具体命令、退出码/通过数量、提交哈希与未做项；测试失败先调查，不能靠删除断言换绿。

---

维护：项目方向、脚本入口、工具清单或验证基线变化时同步更新本文件，保持路径/命令真实存在。若本文件与用户当次明确指令冲突，以用户当次指令为准并在汇报中注明破例点；若与子目录规则冲突，以本根规则为准并报告。
