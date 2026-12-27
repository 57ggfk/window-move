# 设计：桌面变化与窗口监听

对应需求 `spec.md` · 20261228-024900-window-watch

## 交付边界

基线 `origin/main` = `097b72255a076c3152c2b578888c077549b69158`，工作分支 `feat/window-watch`，PR 目标 `main`，关联路线图 R5.1。

## 现状与选择

现有 `tracking::watch_windows` 每 150ms 只轮询已知 `handles` 的 `WindowPlacement`，不发现新窗口也不感知屏幕集合变化。扩展为 `DesktopSnapshot` 纯函数比较：记录 `Vec<Screen>` 与 `Vec<(WindowTarget, Option<WindowPlacement>)>`，产出 `DesktopChange::{None, ScreensChanged, Windows(Vec<usize>)}`。后台线程每 150ms 枚举实时屏幕与窗口，并将变化转为 `Message::DesktopScreensChanged(Vec<Screen>)` 与 `Message::DesktopWindowsChanged(Vec<usize>)`；`App` 收到屏幕变化取消菜单与屏外面板并 `refresh()`，收到窗口变化时仅同步受影响的窗口与预览。

为避免重复枚举开销，后台线程保持上一次屏幕与窗口集合，并将 `WindowInfo` 的矩形/状态/屏幕与实时 `WindowPlacement` 同时比较；新增或消失窗口触发一次全量 `refresh()`，仅位置/状态变化触发单窗 `sync_window` + `request_previews(Some(hwnd))`。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 单元测试覆盖 `DesktopSnapshot` 的新建/关闭/恢复/屏幕变化/无变化判定。
- 真机待验：真实新建/关闭/隐藏恢复窗口、显示器插拔、缩放和滚动性能对照、Windows 10、ARM64。
- 回退：还原本分支改动。

项目原则例外：无。
