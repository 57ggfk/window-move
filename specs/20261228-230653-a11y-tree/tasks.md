# 任务：R6 基础无障碍树

对应需求 `spec.md` 和设计 `plan.md` · 20261228-230653-a11y-tree

## 增量 1：逻辑树

- [x] T01 [AC1–AC4] 实现 `A11yNode`、App 快照构建、视图/搜索/屏幕/窗口/操作按钮/菜单映射与三语命名。
- [x] T02 [AC1–AC3, AC6] 补单元测试，验证层级、名称、角色、稳定标识、状态和布局复用逻辑窗口项。

## 增量 2：UIA 桥与交付

- [x] T03 [AC4, AC5] 接入 `windows` UIA Provider、HWND subclass、`WM_GETOBJECT` 与结构变更事件。
- [x] T04 [AC5, AC6] 更新 Roadmap、Usage 与 changelog，执行格式、测试、Release 构建和 diff 检查，提交推送并开 PR。

## 证据

- 基线：`origin/main` = `6cfda5bd1872a3f811c8989dff1a48851bf5b1da`。
- `cargo fmt --check`：通过。
- `cargo test --locked -q`：118 passed, 12 ignored。
- `cargo test --locked -q -- --ignored --test-threads=1`：12 passed（真实桌面，专用 STATIC 窗口）。
- `cargo build --release --locked`：通过（`Finished release profile [optimized]`）。
- `git diff --check`：通过，无输出。
- 外部 .NET UIAutomation 客户端真机遍历通过：读取到根、视图切换、搜索框、屏幕分组、窗口项、工具栏和操作面板，共 30 个 UIA 子节点（含系统标题栏）。UIA Viewer / Inspect 未执行；PR 的 Untested 段落如实列出。
