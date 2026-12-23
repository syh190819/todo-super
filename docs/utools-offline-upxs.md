# uTools 官方离线安装包（.upxs）

## 交付物

- `dist/TodoSuper-0.1.0.upxs` — 由本机官方 **uTools 8.0.2 开发者工具** 的「构建离线安装包 / 打包UPXS」生成，不是改后缀的 zip。
- 生成时间：2026-12-23 18:26（Asia/Shanghai）；大小 2,397,324 字节。
- SHA-256：`efc1399987c2e2d5b212c4f95b1166e1e94c0409a2fb0a64604cf3aef6cee0ff`。
- 官方构建暂存输入：`.tmp/utools-upxs-project`（忽略目录，可由 `scripts/build-utools-plugin.ps1` 重建）；插件清单快照见 [utools-upxs-plugin-manifest.json](utools-upxs-plugin-manifest.json)。

> **版本提示（2026-12-23 19:55）**：此 `.upxs` 是 18:26 的构建。之后 UI 已做「分类与展示形式分离 + 可交互四象限/看板/日历 + 默认展示形式与记忆开关」改造并重建了绿色包/安装包/uTools 源码包，但尚未在官方开发者工具中重新打包 `.upxs`；需要新版离线包或上架时，请先刷新 `.tmp/utools-upxs-project`（运行 `scripts/build-utools-plugin.ps1 -OutputDir .tmp/utools-upxs-project`）再按下方步骤重新生成。

## 本机安装验证（已通过）

1. 把 `.upxs` 文件本体（不是路径文本）放入剪贴板。
2. `Alt+Space` 呼出 uTools，`Ctrl+V`：出现 TodoSuper 的「安装插件应用」结果。
3. 确认预览「TodoSuper待办清单 1.0.0 · 开发者 Shiyh」→「安装」→ 官方对非商店包提示无法确认安全性 →「确认风险并安装」。这是自建包预期提示。
4. 官方界面显示「安装成功 · 已安装插件应用 TodoSuper待办清单 1.0.0 · 立即使用」，截图 [utools-upxs-installed.png](utools-upxs-installed.png)。
5. 安装后 `%APPDATA%\uTools\plugins\unsafe-6ebfd44c86a632de00f04ce2717ac190.asar` 于 18:29:34 新生成，内含 `todo-super`、`lib/runtime.js`、`sticky-win.html` 与 `plugin.json`。

安装验证使用用户本机真实 uTools；没有替用户提交商店审核。上架仍需官方开发者账号在发布表单确认版本说明并提交，本轮未执行。

## 上架准备清单

- 名称：TodoSuper待办清单；版本 1.0.0；开发者 Shiyh；描述与截图可用 `docs/utools-plugin-*.png`。
- 插件已声明关键词、11 个 AI 工具、侧栏入口与随包 `todosuper-server.exe` 后端；真机已验证主界面、主题、设置、便签、提醒 ACK 与 MCP 11/11 工具。
- 商店审核通常还需要官方账号、插件图标与详情文案以及审核反馈。后台的「发布新版」页面只构建文件，真正提交是发布表单；本轮在此前页面操作中未提交任何上架请求。

## 重新构建

在官方开发者工具中打开本项目插件，进入「发布 → 离线安装包 → 打包UPXS」，选择输出目录。官方工具会按 `plugin.json` 版本生成文件。发布新版本时同步升级 `plugin.json.version` 与 `docs` 中记录。
