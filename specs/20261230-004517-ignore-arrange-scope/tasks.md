# 任务：事项 38 忽略管理规则与快速排列范围

对应需求 `spec.md` 和设计 `plan.md` · 20261230-004517-ignore-arrange-scope

## 增量 1：忽略管理规则

- [x] T01 [AC1–AC3] 迁移并重命名规则模块、配置键与匹配测试，保留旧 `exclude_rules=` 兼容。
- [x] T02 [AC2–AC3] 接入设置中心规则列表/逐条取消与右键「更多操作」忽略窗口/应用，并验证模型统一过滤和隐藏恢复不受影响。

## 增量 2：快速排列范围与预览

- [x] T03 [AC4] 实现当前屏幕/已选窗口纯规划，移除前六截断，输出参与与跳过原因。
- [x] T04 [AC5] 接入预览状态、目标屏幕选择、确认前重校验、整组执行/撤销与部分失败反馈。
- [x] T05 [AC1–AC6] 补齐三语文案、文档、渲染截图、隔离真窗回归、格式检查与 release 构建，独立提交。

## 证据

- 基线：`origin/main` = `9c49c6519a7c5a1a17de8a369f26893f4920b593`；事项 37 头 `3d95ebf`。
- 自动回归：`cargo test --locked --no-fail-fast`（隔离临时 `LOCALAPPDATA` / `APPDATA`）共 258 项，212 通过、46 忽略、0 失败；覆盖旧 `exclude_rules=` 迁移、`window:` 规则、忽略过滤、设置中心逐条取消、当前屏幕/已选窗口规划、超过六个窗口、跳过原因、目标屏切换、预览过期拒绝与快捷键阻断。
- 隔离真窗回归（`--ignored --test-threads=1`）：10 项全部通过，包括 `desktop_ignore_keeps_windows_visible_and_scopes_preview_and_undo`、`ignore_settings_center_lists_removes_and_persists_normalized_rules`、事项 37 `desktop_hidden_windows_survive_identity_checks_exit_and_partial_failure`、批量移动/模板/撤销、布局最小化条忽略规则及抓取规则复核。
- 截图：`target/ui-shots-ignore38/arrange-current-preview-1080x760.png`、`arrange-selected-preview-1080x760.png`、`ignore-settings-1080x1600.png`、`ignore-context-1080x760.png`（已检查渲染，修正目标屏按钮占位符）。
- 可运行程序：`target/release/window-move.exe`（`cargo build --release --locked` 通过；`scripts/smoke-full.ps1` 隔离配置下全部通过，含两种 GUI 启动方式）。
- 质量检查：`cargo fmt --all -- --check`、`git diff --check`、`cargo check --locked --all-targets` 均通过。
