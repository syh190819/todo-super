TodoSuper 0.1.0 免安装版（Windows x64）
==========================================

启动：双击 todo-super.exe
注意：todo-super.exe 与 WebView2Loader.dll 必须保持在同一个文件夹里。

系统要求
- Windows 10 / 11 64 位
- Microsoft Edge WebView2 Runtime（系统一般已自带；若提示缺失请安装 WebView2）

数据存放位置（自动选择第一个“可写得进去”的目录）
1. 默认：%APPDATA%\TodoSuper （todos.db、backups\、ui\）
2. 如果默认位置不可写（受限账户、沙盒启动器等）：%LOCALAPPDATA%\TodoSuper
3. 再不行：程序所在目录下的 TodoSuperData\（绿色便携，随文件夹走）
4. 最后兜底：%TEMP%\TodoSuperData
- 想固定位置：设置环境变量 TODO_SUPER_DATA_DIR 指向任意可写文件夹后再启动
- 实际用了哪个目录，可看该目录下 desktop.log 的启动记录
- 每天首次启动会自动备份数据库到 backups\，保留最近 7 份
- 与 uTools 后端共用同一个数据库文件（uTools 插件版见仓库 apps/utools-plugin/README.md）

常用操作
- 添加任务支持自然语言：例如“明天下午3点交报告 #工作 !高 @30m”、“每天 8:00 跑步”、“每周三开会”
- 右下角或侧栏“便签”按钮、全局快捷键 Ctrl+Alt+S：呼出置顶便签悬浮窗
- 左下角“主题”按钮：切换浅色/深色（标题栏与窗口边框会同步变色），选择会自动记住
- 正常情况下点主窗口的 X 只是隐藏到托盘，程序继续后台常驻（提醒、全局快捷键照常工作）
- 托盘图标：左键单击恢复窗口，右键打开菜单（新建任务/便签/开机自启/退出）
- Windows 11 新出现的托盘图标默认收在任务栏右下角的“^”折叠区里，把它拖到任务栏上即可一直显示
- 如果资源管理器(taskmgr)重启，程序会自动重新注册托盘图标
- 受限启动环境（低完整性/沙盒启动器）里系统可能拒绝注册托盘图标：程序会自动改为普通窗口模式，点 X 直接退出，到期提醒会直接弹出主窗口；数据目录也会自动回退到本文件夹下的 TodoSuperData\。要获得完整托盘/开机自启体验，请在资源管理器中直接双击 todo-super.exe。

安装、卸载、开机自启与自动更新
- 安装版：解压 TodoSuper-0.1.0-Setup.zip，双击 Install.cmd。无需管理员权限，默认装到 %LOCALAPPDATA%\Programs\TodoSuper；加 -StartWithWindows 可在登录后自启为托盘。卸载从 Windows 设置进入，不会删待办数据。
- 绿色版不会自动更新。安装版请在应用左下角「设置 → 自动更新」检查 GitHub 稳定发布；下载、SHA-256 校验、备份、替换与失败回滚由同目录 update.ps1 完成。当前若仓库尚无 Release 会显示友好提示，不影响使用。
- 详细参数、发布更新资产（win-x64.zip + SHA256SUMS.txt）、回滚边界见仓库 docs/INSTALL.md。自动更新不替代 uTools 插件升级，也不代替数据备份。

AI 助手接入（内置 MCP，仅安装版/发布包）
- 同目录 todosuper-mcp.exe 是本地 MCP Server，支持 stdio 与仅回环 token 鉴权的 HTTP；技能说明在 skills\todosuper\SKILL.md，工具参数见 docs\MCP.md。
- 在 TodoSuper「设置 → 内置 MCP Server」可复制客户端配置；连接后 AI 可以查询、搜索、新增、修改、完成、重开、删除待办、看统计与清单。工具调用的确认、授权范围由你的 MCP 客户端决定。

版本：0.1.0
