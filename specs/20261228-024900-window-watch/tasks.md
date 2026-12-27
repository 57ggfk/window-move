# 任务：桌面变化与窗口监听

对应需求 `spec.md` 和设计 `plan.md` · 20261228-024900-window-watch

## 增量 1：快照差异与纯函数测试

- [x] T01 [AC1–AC3] 实现 `DesktopSnapshot` 与差异判定，区分屏幕变化、窗口集合变化与单窗位置/状态变化。
- [x] T02 [AC1–AC3] 单元测试覆盖新建、关闭、隐藏再恢复、屏幕插拔与无变化。

## 增量 2：后台监听与 App 同步

- [x] T03 [AC1, AC2, AC4] 后台线程枚举实时屏幕/窗口并派发差异消息；App 取消旧菜单与屏外面板，仅重抓受影响预览。
- [x] T04 [AC1–AC4] 执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `097b72255a076c3152c2b578888c077549b69158`。
- `cargo fmt --check`、`cargo test --locked -q`：70 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：真机显示器插拔与性能对照、Windows 10、ARM64。
