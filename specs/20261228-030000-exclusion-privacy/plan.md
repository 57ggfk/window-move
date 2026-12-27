# 设计：排除规则与预览隐私

对应需求 `spec.md` · 20261228-030000-exclusion-privacy

## 交付边界

基线 `origin/main` = `942eefe24c428dd397c499a47d8b5b0339806471`，工作分支 `feat/exclusion-privacy`，PR 目标 `main`，关联路线图 R5.2。

## 现状与选择

在 `src/exclusion.rs` 定义 `ExclusionRule` 与 `is_excluded(win, &rules)` 纯函数；`Settings` 已有 `exclude_rules: Vec<String>`，从既有格式解析，新增 `privacy_mode: bool` 字段与 `privacy_mode=` 行。

`App::refresh()` 与 `tracking::watch_desktop()` 统一使用 `win32::enumerate_windows_excluding(0, &screens, &rules)`，避免被排除窗口进入模型。`App::request_previews()` 在隐私模式下直接清空缓存并返回 `Task::none()`；`PreviewCache` 不受理迟到预览。设置中心提供排除规则输入框与隐私模式切换按钮。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 单元测试覆盖规则解析、程序/标题匹配、大小写不敏感、无效规则忽略与隐私缓存清理。
- 真机待验：真实排除窗口与隐私模式切换、Windows 10、ARM64。
- 回退：还原本分支改动，并清空 `settings.txt` 的 `exclude_rules=` 与 `privacy_mode=`。

项目原则例外：无。
