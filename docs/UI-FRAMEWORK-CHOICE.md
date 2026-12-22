# Rust UI 框架选型

## 背景

手写 Win32 GDI 绘制的原型在 M4/M5 阶段暴露出维护性问题：
- 缩略图（DWM Thumbnail）在普通绘制路径下不合成，卡片空白
- 列表无滚动条、文本/图标/响应式排版需要自己实现
- 复杂交互（搜索框、分组、右键菜单、响应式堆叠）在 GDI 下逐个手写成本高

## 主流 Rust GUI 框架对比

| 框架 | 模型 | Windows 依赖 | 适合场景 | 对本项目的取舍 |
|---|---|---|---|---|
| **Tauri 2** | Rust 后端 + 系统 WebView2 + HTML/CSS/JS | WebView2 Runtime（本机已装 159.x） | 复杂数据 UI、表格/卡片、复用 Web 前端 | **首选**：可直接复用现成的 `web/index.html` 交互原型，Rust 负责 Win32 枚举/移动/操作，IPC 通信 |
| egui / eframe | 立即模式，纯 Rust 自绘 | 无 | 内部工具、调试面板、快速原型 | 需重写全部 UI；中文/IME、复杂文本排版和滚动容器弱于 Web |
| iced | Elm MVU，纯 Rust retained | 无 | 纯 Rust 桌面应用、长期演进 | 架构清晰但需重写 UI；复杂列表/缩略图/卡片生态较薄 |
| Slint | 声明式 `.slint` DSL | 无（Skia/FemtoVG） | 嵌入式、轻量原生应用 | 许可需确认（GPLv3/商业），且仍需重写 UI |
| Dioxus | RSX + 信号，Web/桌面/移动 | 桌面端用 WebView | React 心智全 Rust | 与 Tauri 同为 WebView，但适合从零写 RSX，不能直接复用现成 HTML |
| GPUI | GPU 自绘（Zed） | 无 | 高密度编辑器类界面 | API 变动快、组件库少，改造成本过高 |

## 选型结论：Tauri 2

理由：
1. **复用现有 Web 原型**：`web/index.html` 已实现分组/不分组、大/小/紧凑缩略图、关键字检索、布局视图横竖响应式、右键菜单、搜索弱化+匹配置顶，直接作为生产 UI 基础。
2. **Rust 负责原生能力**：`EnumDisplayMonitors`、`EnumWindows`、`SetWindowPos`、`ShowWindow`、`PrintWindow` 缩略图等继续在 Rust 端，WebView 只做展示与交互。
3. **本机依赖齐全**：WebView2 Runtime 159.x + VS C++ Build Tools 17.14 + cargo 1.100.1。
4. **打包体积小**：Tauri 2 不走 Electron，安装包小、内存占用低。

## 改造方案

- 保留 Win32 核心模块（`src/win32.rs` 或抽离 M0-M5 的枚举/移动/操作逻辑），作为 Rust 后端库。
- 新增 Tauri 命令：
  - `list_screens()` → 屏幕列表（id、名称、主屏、矩形、分辨率、DPI/缩放）
  - `list_windows()` → 窗口列表（hwnd、程序名、标题、屏幕、矩形、状态、置顶）
  - `move_to_screen(hwnd, screen_id)`、`move_window(hwnd, x, y)`
  - `window_action(hwnd, action)`（minimize/restore/maximize/topmost/close）
  - `window_thumbnail(hwnd)` → 用 `PrintWindow` 抓 PNG/JPEG 缩略图（base64 或 data URL）
- 前端直接加载 `web/index.html`，把模拟数据替换为 `invoke(...)` 真实数据；保留响应式、检索、分组、右键菜单。
- 保留现有 CLI `list`/`move` 与烟测脚本作为回归保障。

## 风险与限制

- 首次构建需下载 Tauri 依赖（crates.io / node 工具链），耗时较长。
- 管理员权限窗口仍需以管理员身份运行才能控制。
- WebView2 是 Windows 10/11 自带/可再分发组件；本机已安装。
