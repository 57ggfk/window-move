# 任务：事项 37 所选窗口隐藏与安全恢复

对应需求 `spec.md` 和设计 `plan.md` · 20261229-230000-hidden-window-safe-restore

## 增量 1：安全账本与 Win32 隐藏/恢复原语

- [x] T01 [AC4, AC5] 实现 `src/hidden.rs` 账本、身份复核、部分失败报告、崩溃标记与原子持久化。
- [x] T02 [AC4, AC5] 实现 `src/win32/hidden.rs` 隐藏、原状态捕获、原屏回退与恢复验证。
- [x] T03 [AC1] 新增前台隐藏全局快捷键与设置持久化、冲突保护。

## 增量 2：UI、托盘、三语文案与回归

- [x] T04 [AC1, AC2] 接入两视图右键菜单、多选批量隐藏、隐藏计数浮层与状态栏撤销提示。
- [x] T05 [AC3, AC5] 接入托盘隐藏子菜单、正常退出自动恢复与异常崩溃恢复入口。
- [x] T06 [AC1–AC6] 三语文案、隔离真窗回归、前后截图与验证版、文档与提交。

## 证据

- 基线：`origin/main` = `9c49c6519a7c5a1a17de8a369f26893f4920b593`。
- 单元/交互回归：`hidden::tests`、`app::hidden::tests`、`app::menu_tests::batch`、`app::menu_tests::batch_select`、`win32::tray::tests`、`i18n::tests`。
- 隔离真窗回归：`app::menu_tests::hidden::desktop_hidden_windows_survive_identity_checks_exit_and_partial_failure`（ignored，使用测试自有 STATIC 窗口与隔离 `LOCALAPPDATA`；覆盖隐藏、隐藏态身份读取、篡改/复用拒绝、精确恢复、撤销、指定屏恢复、正常退出恢复、崩溃标记和批量部分失败）。
- 截图：`target/ui-shots-hidden37/hidden-panel-*.png`（`WM_UI_SHOTS=target/ui-shots-hidden37 cargo test --locked app::menu_tests::rendering::render_manager_fixtures -- --ignored` 生成合成 fixture 后转换为 PNG；不接触真实窗口）。
- 构建：`cargo build --release --locked` 产出 `target/release/window-move.exe`。
