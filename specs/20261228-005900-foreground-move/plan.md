# 设计：前台窗口全局移屏

对应需求 `spec.md` · 20261228-005900-foreground-move

## 交付边界

基线 `origin/main` = `a28508c7eb80b5e106f400a4155ea04b2a6ccbec`，工作分支 `feat/foreground-move`，PR 目标 `main`，关联路线图 R3.2。

## 现状与选择

沿用 R3.1 的零依赖 Win32 `RegisterHotKey` + `HWND_MESSAGE` 消息窗口，不引入低层键盘钩子。为两个绑定分配独立 hotkey ID（`TOGGLE_ID = 1`、`MOVE_FOREGROUND_ID = 2`），在 `WM_HOTKEY` 中分别投递到两条 iced 订阅，避免共享单一通道造成事件丢失或误归类。

前台窗口移动复用 `win32::move_window_to_screen` 与 `win32::capture_position`/`restore_position`：移动前记录原生位置与状态用于撤销；校验 `IsWindow`、`GetForegroundWindow`、管理器标题前缀、鼠标所在屏幕和移动后目标显示器；仅在成功后写 `last_move` 并尝试 `SetForegroundWindow` 保持前台。

## 增量设计

- `src/global_hotkey.rs`：新增 `MOVE_FOREGROUND_ID` 与 `GlobalHotKeyConfig { toggle, move_foreground }`，默认 `ctrl+alt+space` 与 `ctrl+alt+m`，双通道发送/接收。
- `src/global_hotkey_config.rs`：`settings.txt` 保留 `toggle=` 并新增 `move_foreground=`；读取缺省键回退默认值；写入两行。
- `src/win32/single_instance.rs`：分别注册/注销两个 ID，启动与运行期对冲突分别提示并停用冲突项，`WM_HOTKEY` 分流；`Drop` 释放两者。
- `src/app/foreground_move.rs` 与 `src/app/update.rs`：独立订阅前台移屏事件，执行前台窗口验证、移动到鼠标屏幕、保持前台与撤销记录；设置保存分别校验并提示。
- `src/app/view.rs`：设置中心显示两组绑定输入与保存按钮，工具栏仍为 6 项。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 真机待验：真实物理键盘两组快捷键、实体双屏鼠标所在屏移屏与前台保持、热插拔、Windows 10、ARM64、真实启动冲突负例。
- 回退：还原本分支改动，并删除 `%LOCALAPPDATA%\Window Move\settings.txt` 恢复默认绑定。

项目原则例外：无。
