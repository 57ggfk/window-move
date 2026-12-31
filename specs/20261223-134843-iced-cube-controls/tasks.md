# 增量任务

[需求](spec.md) · [设计](plan.md) · 已完成（历史任务记录，2026-12-31 核对）

- [x] T01 [AC1] 先验证交互可靠性修复，建立回归基线。
- [x] T02 [AC1] 接入分段选择，测试初始模式、重复切换与查询保留。
- [x] T03 [AC2] 接入列表菜单，按屏幕生成移动目标，复用操作消息。
- [x] T04 [AC3] 测试取消、切换目标、失效保护和清理。
- [x] T05 [AC1–AC3] 验证构建、桌面烟测和发布文档，列出未覆盖项目。

## 现状与证据（2026-12-31 核对）

- T01 的交互可靠性已由[窗口交互可靠性 Spec](../20261223-125834-window-interactions/spec.md)及其回归覆盖。
- T02 的分段选择由 `src/app/view.rs` 接入 `iced_cube::toggle_group`，视图/选择/检索保留和三语状态由 `src/app/view_tests.rs` 与渲染回归覆盖。
- T03/T04 的列表与布局菜单、共享命令和失效保护见 `src/app/menu.rs`、`src/app/commands.rs` 及 `src/app/menu_tests.rs` 下的定向测试；后续目标身份和取消约束继续由相关 Spec 保持。
- T05 的构建、安装包和独立桌面烟测由 [Release workflow](../../.github/workflows/release.yml)、[scripts/smoke-full.ps1](../../scripts/smoke-full.ps1)及[Windows 桌面验收](../../docs/MANUAL_TEST.md)承接。
- 当前正式依赖为 `iced-cube = "=0.0.28"`，启用 `toggle-group`、`context-menu`、`toolbar`、`button`、`input`、`switch`、`select`、`radio`；后续扩展见[布局右键菜单](../20261225-212056-layout-context-menu/spec.md)和[布局模板迁入右键菜单](../20261231-123356-layout-context-menu/spec.md)。
