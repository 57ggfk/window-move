# 事项 57 · 布局视图工具栏最大化后刷新目标缩略图

## 已核实的起点

- 基线 `ff96ed5dd41e3d14afc57eec45225e9f7d2d9734`（`origin/main`，含 43–52）。
- 工具栏动作路径：`src/app/view.rs:250–258` 的布局视图侧栏按钮发送 `Message::Run(target, Command::Action(..))`，经 `src/app/update.rs:456` 进入 `src/app/commands.rs:39–70` 的 `run_command`，再由 `src/app/commands.rs:260–275` 的 `perform_action` 执行 `ShowWindow(SW_MAXIMIZE/SW_RESTORE)`、同步前台、回读 `window_placement`、同步 Z 序并调用 `sync_window`。
- 窗口状态更新与预览落点：`src/app/tracking.rs:374–466` 的 `apply_placement` 先更新 `rect/state/screen/topmost`；`changed` 为真且 `external=false`（本地工具栏动作）时，只有 `dragging` 或 `changed && external` 才调用 `previews.defer`，否则立即 `request_previews(Some(hwnd))`。
- 预览失效与异步交付：`src/app/preview.rs:553–735` 的 `request_previews_with` 在 `PreviewSource`（PID、尺寸、状态、屏幕）变化时移除旧请求和旧帧，随后立即派发抓取；`src/win32/capture.rs:210–235` 在 `PrintWindow` 前后比对 `Frame::read`（窗口矩形、DPI 绘制边界与 DWM 可见边框），不一致返回 `None`；`Preview::capture` 失败时回退为 `captured=false` 的图标帧；`preview_ready` 接受该结果并落盘，普通来源没有 `retire_at`，`check_previews` 只重试 settling 中的窗口。
- 外部变化（最大化按钮、Win+Up、拖动等）经 watcher 的 `desktop_changed → apply_placement(external=true)` 走 `defer`，等待 `QUIET_PERIOD=175 ms` 后再只重抓目标窗口；本地工具栏最大化/还原绕过了这一稳定性等待，会在系统最大化/还原动画期间立即抓取，且 App 已把最终 placement 写入 `windows`，watcher 随后看到 `changed=false` 不会补抓或重试。结果可能是失败占位长期残留，或抓到动画中的旧尺寸/不完整帧。

## 行为约束

1. **立即失效**：本地最大化/还原等改变窗口状态的放置变化，必须立即让旧 `PreviewSource` 的请求与帧失效，不保留旧尺寸或旧状态缩略图。
2. **稳定后定向重抓**：状态变化（以及已有的外部变化和拖动路径）复用现有 `PreviewCache::defer` + `CheckPreviews` 的静默机制：只为受影响目标登记 settling 并置 recheck，`QUIET_PERIOD` 后由 watcher 触发仅针对该 HWND 的 `Refresh::Automatic` 抓取。不得升级成全量刷新，不得重抓无关窗口。
3. **不阻塞布局更新**：窗口状态、矩形、屏幕、Z 序、前台与布局卡片几何立即按真实回读更新；预览占位可在等待期间显示，但不得继续展示旧尺寸画面。
4. **异步交付仍严格校验**：`PreviewReady` 继续校验 generation、来源、`PreviewSource` 与窗口身份；旧代次、旧尺寸或已消失目标的迟到帧必须被拒绝，不能覆盖新帧，也不能影响其他窗口的 settling。
5. **按来源区分**：普通/磨砂预览遵循上述稳定后重抓；完全隐藏与紧凑图标继续只走图标路径且不触发 `PrintWindow`；置顶切换不改变 rect/state，不得触发抓图；最小化继续立即撤帧并走图标路径；从最小化恢复与从最大化还原同样等待稳定后抓取。
6. **失败与权限回退**：抓取失败、隐私模式切换、显示保护撤销、目标消失或最小化时沿用现有清理与占位回退，不残留旧尺寸内容，也不留下无法收敛的无限重试。

## 验收

- 合成回归：`sync_window` 最大化/还原立即移除旧帧与旧请求、登记目标窗口 settling，其他窗口的请求代次不变；`check_previews` 在静默期后仅为目标窗口生成新请求；旧代次/旧尺寸 `PreviewReady` 被拒绝；Glass 走目标化重建，Hidden 不增加 `PrintWindow`；置顶不触发抓取；跨屏只刷新目标。
- 隔离私有桌面回归（`CreateDesktopW` + `STARTUPINFO.lpDesktop`，临时 `LOCALAPPDATA`/`APPDATA`）：布局视图选中窗口经 `Message::Run` 执行最大化、还原、置顶、完全隐藏、最小化与失败回退，核对最终帧为 `captured`、尺寸与窗口新矩形对应、无旧尺寸残留、抓取仅发生在目标窗口，迟到帧仍被拒绝。
- 仅运行与最大化/预览刷新直接相关的测试、`cargo fmt --check` 与 `git diff --check`；不跑全量 `cargo test` 和全量桌面/渲染矩阵。
