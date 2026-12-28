# 任务：窗口布局模板与快速排列

对应需求 `spec.md` 和设计 `plan.md` · 20261228-191030-layout-templates

## 增量 1：纯计算与 Win32 操作边界

- [x] T01 [AC1, AC2, AC6] `src/templates.rs` 定义模板、窗口选取与矩形计算，补确定性单测。
- [x] T02 [AC2, AC3] `src/win32/templates.rs` 逐窗身份复核、before 快照与逐窗 `SetWindowPos`，补批量撤销记录与失败回滚边界。

## 增量 2：两视图入口、三语与回归

- [x] T03 [AC3–AC5] 接入菜单子菜单、侧栏和工具栏；补齐简中/繁中/英文词条与三语完整性测试。
- [x] T04 [AC1–AC6] 补 ignored 桌面测试，更新文档与发布碎片，执行格式、测试、烟测、Release 构建和 Spec 校验。

## 证据

- 基线：`origin/main` = `849b09dab376dcb5d4da7dd8026488d29ec325c5`。
- 待执行后记录实际命令与结果。
