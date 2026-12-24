# TodoSuper Windows 安装、开机自启、卸载与自动更新

适用版本：0.1.0（Windows 10/11 x64）。所有脚本都不需要管理员权限，安装过程不联网、不收集遥测。

## 1. 交付产物

`scripts\package.ps1` 会在 `dist\` 重新生成：

| 产物 | 用途 |
| --- | --- |
| `TodoSuper-<版本>-Setup.zip` | **安装器包**。解压后运行 `Install.cmd`，安装到当前用户目录。 |
| `TodoSuper-<版本>-win-x64.zip` | 免安装绿色包，也是自动更新器唯一接受的更新资产格式。 |
| `TodoSuper-0.1.0.upxs` | uTools 官方开发者工具构建出的离线插件包，见 [utools-offline-upxs.md](utools-offline-upxs.md)。 |
| `TodoSuper-utools-plugin-<版本>.zip` | uTools 插件源码包（导入官方开发者工具用，不是 `.upxs`）。 |

`dist\` 不进入 git。当前没有 Authenticode 代码签名证书，Windows SmartScreen 可能对陌生来源或未签名程序给出“未知发布者 / Windows 已保护你的电脑”提示。清理 Mark of the Web（`Zone.Identifier`）只能去掉本机的“来自 Internet”标记，不等于获得数字签名或 SmartScreen 信誉，也不能保证提示一定消失；免费开源不免除这一提示。请保留系统安全防护，不要把全局关闭 SmartScreen 当安装步骤。

**固定安装目录与不信任标记**：若打包工作区（或其父目录）带 NTFS Low 完整性标签，直接从 `dist` 启动的进程会被 Windows 以低完整性运行，原生 Toast 会被拒绝，数据还会回退到 exe 同目录。浏览器下载到本机的 zip/exe 还可能带有 `Zone.Identifier`（Mark of the Web），Windows 会对它显示安全警告或交给 SmartScreen 检查。因此 `scripts\package.ps1` 正常流程会调用 `packaging\deploy-runtime.ps1`，将 release 白名单原位部署到固定 `%LOCALAPPDATA%\Programs\TodoSuper\`（不再创建或指向 `versions\<build>`），并逐文件清理发布文件（含 docs、skills 文本）的 `Zone.Identifier`、读回确认；桌面/开始菜单快捷方式指向固定根 exe 并写入 `TodoSuper.Desktop` AUMID。部署前如有安装目录内进程，只向带新退出信号的桌面进程发正常退出请求并等待；不能确认或超时就报错，不覆盖运行中文件、不强杀。发布白名单之外的用户文件、旧 `TodoSuperData`、旧 `versions` 与历史 `dist` 保留，不做迁移。`dist` 只作发布归档，不要当日常运行目录。绿色版不含这一现场清理步骤，且仍需 WebView2 Runtime；若下载的绿色 zip 带标记，解压后的 exe 仍可能被 Windows 警告，这是未签名分发的边界。

## 2. 安装（每用户，无需管理员）

1. 解压 `TodoSuper-0.1.0-Setup.zip` 到任意文件夹。
2. 双击 `Install.cmd`。它调用 `install.ps1`，把程序复制到 `%LOCALAPPDATA%\Programs\TodoSuper`，创建桌面/开始菜单快捷方式，写入当前用户的「应用和功能」卸载项，然后启动 TodoSuper。
3. 若 Edge WebView2 Runtime 缺失，请先安装微软官方 WebView2 Runtime。

可选参数（命令行或 `Install.cmd` 后面追加）：

```powershell
Install.cmd                                  # 默认安装、创建快捷方式并启动
Install.cmd -StartWithWindows                # 同时开启登录后自启（托盘模式，--hidden）
Install.cmd -InstallDir "D:\Apps\TodoSuper"  # 自定义安装目录
Install.cmd -NoLaunch -NoShortcuts            # 只复制文件，不启动、不建快捷方式
```

脚本选项完整列表见 `install.ps1` 头部参数。安装到默认目录之外的副本也会写入同一个卸载注册表项，后装者覆盖前者。

## 3. 数据、备份与卸载

- 默认数据目录 `%APPDATA%\TodoSuper`（`todos.db`、`backups\`、`ui\`）。若不可写会依次回退到 `%LOCALAPPDATA%\TodoSuper`、程序同目录 `TodoSuperData\`、`%TEMP%\TodoSuperData`。可用 `TODO_SUPER_DATA_DIR` 固定。
- **安装、更新、卸载都不会删除待办数据**。卸载脚本只有显式加 `-PurgeData` 才会删除 `%APPDATA%\TodoSuper`；若实际数据在回退目录，需要手动删除该目录。
- 卸载：Windows 设置 → 应用 → 已安装的应用 → TodoSuper → 卸载；或运行安装目录里的 `uninstall.ps1`（静默加 `-Quiet -NoPause`）。会结束安装目录内的 TodoSuper 进程，移除两个快捷方式、开机自启注册表值和卸载项，再删除安装目录。
- 升级不会清掉安装目录里与待办无关的旧文件；卸载只删安装目录，不触碰 `%APPDATA%`。

## 4. 开机自启

- 安装时传 `-StartWithWindows`：写 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 的 `TodoSuper` 值，内容为 `"<安装目录>\todo-super.exe" --hidden`，登录后直接驻留托盘。
- 已安装后也可在桌面端托盘图标右键菜单勾选/取消「开机自启」；它读写同一个注册表值，并把当前运行程序的实际路径写入自启命令（自定义安装目录同样适用）。
- 不传 `-StartWithWindows` 的安装不会主动开启自启；重装时也不会删除你已有的自启选择。

## 5. 自动更新

入口：桌面版左下角「设置」→「自动更新」，或 `GET /api/update/check`、`POST /api/update/apply`（本机鉴权 API）。uTools 插件和免安装 zip 不在自动更新范围内；uTools 版本通过官方 `.upxs` 升级。

流程：

1. `packaging/update.ps1 -Mode check` 读取安装目录 `version.txt`，请求公开仓库 GitHub `releases/latest`。
2. 只有 tag 语义版本 **大于** 当前版本，且同时存在 `TodoSuper-*-win-x64.zip` 与校验文件（`SHA256SUMS*.txt` / `SHA256(s).txt` / `TodoSuper-*.zip.sha256`）时，界面才显示「下载并安装更新」。
3. 用户确认后应用启动同目录的 `update.ps1 -Mode apply -InstallDir <目录> -WaitPid <应用PID>` 并退出。脚本下载安装 zip 和校验文件，**必须**找到该 zip 的 SHA-256 条目且匹配，否则拒绝；还会拒绝包含 `..`、绝对路径等越界条目的压缩包，并检查包内存在 `todo-super.exe`、`todosuper-mcp.exe`、`update.ps1`。
4. 通过校验后等待旧进程退出（超时则强制结束），把整个安装目录备份到临时目录，逐文件覆盖；每个写入的发布文件都调用 `Unblock-File` 并读回确认没有 `Zone.Identifier`。覆盖中途失败会恢复所有本次已触碰的旧文件，并删除本次新增的文件；可能遗留空目录。成功后清理临时目录并可选重启新版本。
5. 网络失败、404、缺少 `version.txt`、同目录没有 `update.ps1` 等情况返回 `{ "ok": false, "error": "..." }`，当前安装不变。应用收到的只是「更新程序已启动」，真正安装结果由 `update.ps1` 的 stdout JSON 表示，界面不实时展示下载进度。

### 发布一个可更新的版本

1. 修改 `apps/desktop/Cargo.toml` 的版本号，运行 `scripts\package.ps1` 生成 `dist\TodoSuper-<新版本>-win-x64.zip` 等信息。
2. 生成校验文件并随 Release 一起上传（文件名中必须有 `SHA256SUMS.txt` 或 `TodoSuper-*.zip.sha256` 等匹配名字）：

```powershell
$zip = 'dist\TodoSuper-0.1.0-win-x64.zip'
$name = Split-Path $zip -Leaf
((Get-FileHash $zip -Algorithm SHA256).Hash.ToLower() + "  $name") | Set-Content dist\SHA256SUMS.txt -Encoding ascii
```

3. 在 `syh190819/todo-super` 创建 GitHub Release，tag 用 `v<版本>`（例如 `v0.1.0`），上传 `win-x64.zip` 与 `SHA256SUMS.txt`。`Setup.zip` 不是更新资产。
4. 安全边界：当前仅用与 Release 同一 HTTPS 来源的 SHA-256 校验传输完整性和误传；没有独立代码签名。如果 GitHub Release 账号被攻破，攻击者可以同时替换 zip 与校验文件。校验失败、缺校验、校验文件缺失都会拒绝更新。

### 本地验证

```powershell
# 不联网的端到端测试：使用真实打包出的程序文件作底包，构造 9.9.9 测试版本
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-updater.ps1
```

脚本覆盖 31 条断言：同版本不提示、新版本可更新、缺校验资产不可更新、缺校验拒绝、篡改哈希拒绝、校验通过后替换成功并保留 MCP/无关文件、复制中途失败回滚（旧版本/README 恢复、新增文件移除、冲突旧文件保留）、zip 路径穿越拒绝，以及更新前夹具带 `Zone.Identifier` 时更新后 exe/dll/MCP/README/update.ps1 的标记均已清除。测试结束清理 `.tmp\updater-tests`，不会启动或重启真实应用。

固定目录安装/部署回归在 `scripts\test-deploy.ps1`（默认全部使用 `.tmp\deploy-tests` 夹具，不动真实安装目录与真实数据）：

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts\test-deploy.ps1
```

覆盖 36 条断言：固定目录幂等部署与白名单、部署/安装时清 `Zone.Identifier`、源 payload 不被修改、旧文件/旧版本/遗留数据与其数据流不被改动、安装器不带入运行数据、隔离真实进程收到正常退出请求后换包且新文件无标记。`-SkipLiveProcess` 只用于无桌面会话；`-KeepWork` 仅为诊断保留 `.tmp\deploy-tests`。证据见 [install-deploy-verification.txt](install-deploy-verification.txt)。

当前仓库尚无 GitHub Release，因此实时检查会得到 `No published GitHub Release was found (404)` 的友好提示（`ok:false`），不会假装已有更新。真实网络下载→退出→替换→重启的整链路尚未在发布 Release 后验收；脚本的在位替换与回滚已通过上述隔离测试。

## 6. 开发与打包命令

```powershell
cargo test --workspace --offline
node --check apps\ui\app.js
node --test apps\utools-plugin\tests\plugin.test.js
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\test-updater.ps1
```

`scripts\package.ps1` 依次编译桌面版、MCP 与无窗口后端，向新的干净 payload 目录复制 WebView2Loader、`packaging\update.ps1`、`version.txt`、MCP/Skill 与 README，生成绿色 zip、插件源码 zip、安装器 zip，并运行 `build-utools-plugin.ps1`。未加 `-NoShortcuts` 时随后调用 `deploy-runtime.ps1` 原位更新固定 `%LOCALAPPDATA%\Programs\TodoSuper`（只部署白名单、清 MotW、保留旧数据/旧版本），再以 `update-shortcut.ps1` 写入/读回快捷方式与 AUMID。已有 `.upxs` 是官方开发者工具产物，不由该脚本重新生成，见 [utools-offline-upxs.md](utools-offline-upxs.md)。

自动化脚本故意全部保持 ASCII，以便 Windows PowerShell 5.1 在没有 UTF-8 BOM 时正确解析；修改脚本后请保持这一点。桌面端更新卡片中的中文在 `apps/ui/app.js` 内。
