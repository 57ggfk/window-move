# 设计：明暗主题

对应需求 `spec.md` · 20261228-023000-theme-mode

## 交付边界

基线 `origin/main` = `e86e3ab176ed08a5804534b4d5bbcd1a5fa608f5`，工作分支 `feat/theme-mode`，PR 目标 `main`，关联路线图 R4.2。

## 现状与选择

沿用零依赖 Win32 FFI。`src/win32/theme.rs` 用 `RegOpenKeyExW` / `RegQueryValueExW` 读取 `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` 的 `AppsUseLightTheme`，返回 `Option<bool>`（读取失败回退浅色）。在 `single_instance.rs` 的消息窗口增加 `WM_SETTINGCHANGE` 处理，向独立通知通道投递系统主题变化；仅 `ThemeMode::System` 时 `App` 据此刷新。

新增 `src/theme.rs` 定义 `ThemePalette`（背景、文本、卡片、选中、边框、弱化、画布屏幕色等）及 `resolve(mode, system_dark)` 纯函数；提供 `iced::Theme` 构造（以 `iced::Theme::custom` 或内置 Light/Dark 为基底配合局部样式）与画布/列表样式参数。画布缓存键加入 `dark` 标志，避免主题切换后复用旧几何；`canvas::Image` 仅调整 opacity，不改动 `image::Handle`，保证真实缩略图不反色。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 单元测试覆盖 `resolve`、主题模式持久化往返与颜色差异。
- 真机待验：Windows 系统主题实时切换、深色下各控件可读性、Windows 10、ARM64。
- 回退：还原本分支改动，设置 `theme=system`。

项目原则例外：无。
