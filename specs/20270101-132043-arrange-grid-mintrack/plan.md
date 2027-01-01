# 设计 · 20270101-132043-arrange-grid-mintrack

对应需求 `spec.md` · 20270101-132043-arrange-grid-mintrack

## 交付边界

基线 `origin/main` 为 `1aa7f534`（PR #82），已在 `57ggfk/template-fill` 上以普通 `git merge` 合入（合并提交 `32fdb42`，未 rebase、未触碰 `main`）。工作分支 `57ggfk/template-fill`，目标 `main`，由协调器开 PR。关联 Spec 为 `specs/20270101-055324-arrange-rules/`、`specs/20270101-075524-template-fill/` 与本单元。验收范围仅限网格模式确认可用性的根因修复与回归；停止条件为全量测试、发布构建、私有桌面实窗与 Spec 检查全部通过并完成普通推送。

## 现状与选择

调用路径：视图 `src/app/view.rs` 的 `arrange_preview_panel` 以 `preview.blocked.is_none()` 控制确认；`src/app/arrange.rs` 的 `arrangement_plan` 以 `win32::arrange_size` 作为 `size_for` 传入 `plan_arrangement`；`src/templates.rs::plan_arrangement` 调用 `src/templates/arrangement.rs::arrange_rects`，网格走 `tracks`/`overlapping_tracks`，层叠走 `cascade`。

方案一：把 `read == 0` 改为按消息返回值的非零判断。不可行——`DefWindowProc` 对 `WM_GETMINMAXINFO` 的返回值恒为 0，等价于现状，且不同框架窗口过程可能返回任意值，语义不稳定。

方案二（采用）：把“是否拿到跟踪尺寸”与“消息返回什么”解耦。`SendMessageTimeoutW` 失败时置 `GetLastError`；只有超时类错误才按固定尺寸退化，正常处理或窗口过程返回非零值都采信本次填入的 `mintrack`/`maxtrack`。这样判断依据是发送是否成功，而不是一个与本消息无关的返回值。`WM_GETMINMAXINFO` 与 `SendMessageTimeoutW` 属于 Win32 常规用法，无需另做技术选型调研；项目已有 `io::Error::last_os_error()` 读取系统错误的先例。

不改动视图层判断，也不调整 `tracks`/`overlapping_tracks` 的几何规则，避免掩盖或改变既有判定矩阵。

## 增量设计

1. `src/win32/windows.rs`：`arrange_size` 在 `SendMessageTimeoutW` 返回 0 时读取 `io::Error::last_os_error()`，仅当原始错误码为超时（`122` `ERROR_TIMEOUT`）或消息被拒绝（`1460` `ERROR_MESSAGE_REFUSED`）才返回 `ArrangeSize::fixed(normal)`；其余情况按填入的 `points[3]`/`points[4]` 生成 `flexible` 限制。不改变函数签名与调用方。
2. `src/templates.rs`、`src/templates/arrangement.rs`：不改几何。补回归测试：四种网格模式在普通多窗、大窗、小窗、固定窗、最大化/最小化勾选、拥挤场景下按 Spec 矩阵判定，`blocked` 与 `ArrangeSize` 语义符合预期。
3. `src/app/menu_tests/arrange.rs`：补私有桌面实窗回归，记录四种网格模式的 `blocked`、每窗 `ArrangeSize` 与网格判定结果，并复核层叠与模板铺满不回退。
4. 文档：更新 `docs/USAGE.md`、`docs/MANUAL_TEST.md`，新增两行双语 changelog 碎片。

平台边界：仅 Windows；`GetSystemMetricsForDpi` 缺失时沿用 `GetSystemMetrics` 的既有回退。错误处理保持“拿不到跟踪尺寸就按固定尺寸处理”的保守取向，不引入新错误路径。项目原则无例外。

## 验证与回退

AC1–AC2 用单元测试直接断言 `arrange_rects` 与 `plan_arrangement` 在普通 `ArrangeSize::flexible` 与真实退化尺寸下的 `blocked`/错误。AC3 用现有层叠、模板铺满与居中回归。AC4 在私有桌面 `CreateDesktopW` 隔离环境以记事本与夹具窗复现，记录修复前后的 `blocked` 与尺寸。AC5 跑 `scripts/check-specs.ps1`、`cargo fmt --check`、`git diff --check`、`cargo test --locked` 与 `cargo build --release --locked`。回退按实现、文档逆序撤回本单元，无需迁移设置。
