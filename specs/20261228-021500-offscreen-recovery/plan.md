# 设计：找回屏外窗口

对应需求 `spec.md` · 20261228-021500-offscreen-recovery

## 交付边界

基线 `origin/main` = `da04e738ebc8977a60455091abceb30ad4a21db7`，工作分支 `feat/offscreen-recovery`，PR 目标 `main`，关联路线图 R3.3。

## 现状与选择

复用 `win32::enumerate_screens`、`win32::enumerate_windows`、`win32::capture_position` / `restore_position` 和 `win32::move_window_to_screen`；通过实时 `EnumDisplayMonitors` 计算屏幕工作区。

候选判定在 `App::offscreen_candidates()` 中实时计算：可见普通窗口、非管理器、矩形与所有屏幕工作区不相交；使用 `Rect::intersects` 或新增纯函数 `is_offscreen(rect, screens)`，便于单元测试覆盖负坐标、部分跨屏、最小化与断屏场景。

工具栏新增“找回屏外窗口”按钮（工具栏 7 项，保持换行测试按实际数量更新），点击后把候选渲染在侧栏面板；点击候选通过既有 `run_command(target, Command::RecoverOffscreen)` 执行，复用窗口身份复核与 `last_move` 撤销记录。屏幕变更、刷新、目标失效时立即取消旧菜单/候选选择，避免重编号误投。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 新增纯函数单测覆盖完全屏外、部分跨屏、负坐标屏外、多屏与空屏幕边界。
- 真机待验：实体双屏拔掉副屏后的实际找回、Windows 10、ARM64、混合 DPI。
- 回退：还原本分支改动。

项目原则例外：无。
