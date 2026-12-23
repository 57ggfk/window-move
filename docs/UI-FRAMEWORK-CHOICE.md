# Rust UI 框架选型

## 背景

手写 Win32 GDI 绘制的原型在 M4/M5 阶段暴露出维护性问题：
- 缩略图（DWM Thumbnail）在普通绘制路径下不合成，卡片空白
- 列表无滚动条、文本/图标/响应式排版需要自己实现
- 复杂交互（搜索框、分组、右键菜单、响应式堆叠）在 GDI 下逐个手写成本高

## 主流 Rust GUI 框架对比

| 框架 | 模型 | Windows 依赖 | 适合场景 | 对本项目的取舍 |
|---|---|---|---|---|
| **Tauri 2** | Rust 后端 + 系统 WebView2 + HTML/CSS/JS | WebView2 Runtime（本机已装 159.x） | 复杂数据 UI、表格/卡片、复用 Web 前端 | 可复用 `web/index.html` 原型，但最终改为纯 Rust 方案 |
| egui / eframe | 立即模式，纯 Rust 自绘 | 无 | 内部工具、调试面板、快速原型 | 需重写全部 UI；中文/IME、复杂文本排版和滚动容器弱于 Web |
| iced | Elm MVU，纯 Rust retained | 无 | 纯 Rust 桌面应用、长期演进 | **最终采用**：`tiny-skia` 渲染器解决缩放卡顿，原生滚动/输入/卡片/画布齐全 |
| Slint | 声明式 `.slint` DSL | 无（Skia/FemtoVG） | 嵌入式、轻量原生应用 | 许可需确认（GPLv3/商业），且仍需重写 UI |
| Dioxus | RSX + 信号，Web/桌面/移动 | 桌面端用 WebView | React 心智全 Rust | 与 Tauri 同为 WebView，但适合从零写 RSX，不能直接复用现成 HTML |
| GPUI | GPU 自绘（Zed） | 无 | 高密度编辑器类界面 | API 变动快、组件库少，改造成本过高 |

## 选型结论：iced 0.14（tiny-skia）

理由：
1. **纯 Rust 无 WebView2 依赖**：Win32 核心与 UI 同进程，避免 IPC 与运行时依赖。
2. **缩放重绘性能**：`wgpu` 下窗口缩放约 1.7–1.8s，切到 `tiny-skia` + canvas 缓存后 1–8ms。
3. **控件齐备**：原生 scrollable、text_input、toggler、image、canvas 覆盖滚动条、检索、二元切换与布局视图。
4. **真实缩略图**：`PrintWindow(PW_RENDERFULLCONTENT)` 抓图转 RGBA 交给 `image` 控件，失败窗口保留占位。

## 当前实现

- `src/win32.rs`：屏幕/窗口枚举、移动、窗口操作、布局几何、检索、`PrintWindow` 抓图。
- `src/main.rs`：iced 列表视图（按屏幕分组、缩略图/选中高亮/检索）+ 布局视图 + 固定右侧操作面板。
- 工具栏：列表/布局二元切换、缩略图尺寸、自动/竖屏方向、检索、本工具置顶、刷新。
- CLI 与烟测脚本继续作为回归保障。

## 风险与限制

- 管理员权限窗口仍需以管理员身份运行才能控制。
- 抓图失败、全黑或最小化的窗口使用记事本风格占位图，优先显示应用图标。
- 负坐标和混合 DPI 多屏仍需真机验证。结构和测试范围见[项目复盘](PROJECT-REVIEW.md)。
