# TodoSuper

一款用 **Rust** 写的免费桌面 Todo 应用（tao + wry / WebView2，单 exe 约 8.5 MB），同时计划提供 uTools 插件版本。
目标：把 uTools 官方 Todo 的好用之处全部做到，并且原生支持 Agent 调用（MCP / Skill）。

![TodoSuper 浅色](assets/screenshot-light.png)

![TodoSuper 深色](assets/screenshot-dark.png)

## 功能

- 自然语言快速添加：`明天下午3点交报告 #工作 !高 @30m`、`每天`、`每周三`、`2天后`、`工作日` 等
- 视图：今日 / 收件箱 / 计划 / 全部 / 已完成 / 四象限 / 看板 / 日历 / 番茄钟 / 统计
- 清单（项目）与标签、优先级（P0–P4）、到期日 + 时间、提醒、重复规则、预估时长
- 番茄钟专注计时（含休息、统计），统计页查看完成趋势
- 桌面外壳：系统托盘、全局快捷键 `Ctrl+Alt+S` 呼出置顶便签悬浮窗、到期气泡提醒
- 主题：浅色 / 深色一键切换，**原生标题栏与窗口边框随主题变色**（Windows 11 DWM caption/border/text 颜色；Win10 沉浸式暗色）
- 本地 HTTP API（`127.0.0.1` 随机端口）+ SQLite 单文件存储 + 每日自动备份（保留 7 份）
- 纯单色 SVG 图标（`fill="currentColor"`），无输入法表情符号

## 运行

发行版在 `dist/`（不随仓库提交），解压后双击 `todo-super.exe` 即可：

- `todo-super.exe` 与 `WebView2Loader.dll` **必须放在同一目录**
- 依赖系统自带的 Microsoft Edge WebView2 Runtime（Win10/11 一般已预装）
- 数据目录默认 `%APPDATA%\TodoSuper`（数据库 `todos.db`、`backups/`、`ui/`），可用环境变量 `TODO_SUPER_DATA_DIR` 覆盖，便于绿色便携使用
- 首次启动会在数据目录生成 `ui/` 与 `todos.db`；单实例运行（重复启动会唤醒已有窗口）

## 从源码构建

环境：Windows 10/11 x64、Rust stable（MSVC 或 GNU 工具链均可）、WebView2 Runtime。

```bash
cargo build --release -p todo-super
# 产物：target/release/todo-super.exe（连同 WebView2Loader.dll 一起分发）
```

`apps/ui/*` 在编译期通过 `include_str!` 嵌入 exe，改前端后需要重新 `cargo build`。

## 仓库结构

```
apps/
  desktop/        Rust 桌面壳（tao + wry）：主窗、便签窗、托盘、提醒、HTTP 服务
  ui/             共享前端（原生 HTML/CSS/JS，无框架）
crates/
  todo-core/      核心库：模型、SQLite Store、自然语言解析、重复规则、导入导出、HTTP API
assets/           icon.ico 与截图
scripts/          构建/图标/冒烟测试辅助脚本
```

## Roadmap

- [x] Phase 1–2：todo-core 核心库 + HTTP API + 数据持久化/备份
- [x] Phase 3：Rust 桌面壳（主窗 + 便签 + 托盘 + 全局快捷键 + 主题适配）
- [ ] Phase 4：uTools 插件版（直接复用同一套 `apps/ui` 与 API，支持 uTools 内嵌/独立两种模式）
- [ ] Phase 5：打包与分发（安装包、自动更新、开机自启）
- [ ] **Phase 6：原生 Agent 接入（MCP + Skill）**
  - 内置 MCP Server（stdio 与本地 SSE/HTTP 两种传输，默认仅 127.0.0.1 + token 鉴权）
  - 暴露工具：`todo.list` / `todo.create` / `todo.update` / `todo.complete` / `todo.parse_nl` / `todo.stats` 等，参数与 `/api/*` 对齐
  - 桌面端设置页开关 + 生成客户端配置片段（Claude Desktop / Cursor / uTools 等）
  - Skill 服务：提供标准 skill manifest 与说明文档，让 Agent 了解何时调用、如何用自然语言建任务
  - 可选的变更订阅（新任务/完成事件），便于 Agent 做每日回顾与主动提醒

## 许可

免费使用，MIT License。
