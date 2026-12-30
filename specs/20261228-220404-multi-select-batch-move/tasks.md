# 任务：R5.5 多选与批量移屏

对应需求 `spec.md` 和设计 `plan.md` · 20261228-220404-multi-select-batch-move

## 增量 1：纯计算与 Win32 执行边界

- [x] T01 [AC1, AC2, AC5, AC6] `src/batch.rs` 实现选择集合、批量移屏/模板计划、布局快照与两遍匹配占用，补确定性单测。
- [x] T02 [AC5] `src/win32/batch.rs` 统一捕获 before 快照、逐窗身份复核与首个失败报告。

## 增量 2：两种视图、预览流程与回归

- [x] T03 [AC1–AC4, AC7] 接入 `Ctrl` 状态、两种视图选择同步、批量侧栏、预览/确认/取消、`Esc` 与屏幕变化取消预览，补齐三语文案。
- [x] T04 [AC5, AC6] 补交互回归测试与 ignored 桌面测试，更新文档与 changelog 碎片，执行格式、测试、Release 构建与 diff 检查。

## 增量 3：列表 Shift 连续扩选

- [x] T05 [AC8] 新增 `RangeSelection` 纯状态与红绿单测，覆盖锚点连续扩缩、反向收缩、Ctrl+Shift 追加/收缩、跨屏可见顺序、筛选顺序、锚点失效与 Reveal 滚动。
- [x] T06 [AC8, AC9] 接入输入层同批修饰键路由、列表拖拽保留多选与窗口消失刷新，补单测与隔离桌面批量回归。
- [x] T07 [AC8, AC9] 补三语/深浅色/窄窗前后截图矩阵，更新使用说明与双语 changelog；全部测试与子进程使用独立临时 `LOCALAPPDATA`。

## 证据

- 基线：`origin/main` = `40e1f876ca7c64933fdb61265200250b4e0facdc`。
- `cargo fmt --check`：通过。
- `cargo test --locked -q`：111 passed, 12 ignored。
- `cargo test --locked -q -- --ignored --test-threads=1`：12 passed（真实桌面，专用 STATIC 窗口）。
- `cargo build --release --locked`：通过（`Finished release profile [optimized]`）。
- `git diff --check`：通过，无输出。
- 未执行 `scripts/check-specs.ps1`：该脚本不在 `origin/main` 中。
