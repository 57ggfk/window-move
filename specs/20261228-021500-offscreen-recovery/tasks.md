# 任务：找回屏外窗口

对应需求 `spec.md` 和设计 `plan.md` · 20261228-021500-offscreen-recovery

## 增量 1：屏外候选判定与纯函数测试

- [x] T01 [AC1, AC3] 实现 `is_offscreen` 与 `App::offscreen_candidates`，仅普通可见窗口且不与任何工作区相交时入选。
- [x] T02 [AC1, AC4] 覆盖负坐标、部分跨屏、最小化、空屏幕与断屏重编号边界的单元测试。

## 增量 2：手动找回与界面

- [x] T03 [AC2, AC3] `Command::RecoverOffscreen` 实时定位鼠标所在屏幕，移动选中候选、保持前台并记录单次撤销。
- [x] T04 [AC1–AC4] 工具栏入口与侧栏候选列表；执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `da04e738ebc8977a60455091abceb30ad4a21db7`。
- `cargo fmt --check`、`cargo test --locked -q`：62 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：实体双屏拔掉副屏后的实际找回、Windows 10、ARM64、混合 DPI。
