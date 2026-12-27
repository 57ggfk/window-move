# 设计：全局唤出与隐藏及单实例唤回

对应需求 `spec.md` · 20261227-235050-global-toggle

## 交付边界

基线 `origin/main` = `c0f6aedbfb3a24c0a36f7c289dd873f8549b035c`，工作分支 `feat/global-toggle`，PR 目标 `main`，关联路线图 R3.1。与 PR #13（R2.4）、PR #14（路线图）并行，不修改其分支。

## 现状与选择

参考 Tauri `global-hotkey` 与 Microsoft PowerToys `HotkeyManager` 的 Windows 实现：

- Tauri `global-hotkey`（`src/platform_impl/windows/mod.rs`）用 `HWND_MESSAGE` 消息窗口接收 `WM_HOTKEY`，通过 `RegisterHotKey`/`UnregisterHotKey` 管理绑定，并在 `Drop` 中销毁窗口；本项目采用相同系统机制，但保持手写 FFI、零新增依赖。
- PowerToys `HotkeyManager`（`src/common/interop/HotkeyManager.cpp`）用全局键盘钩子拦截按键并发送抑制键避免 Win 键菜单。本项目不需要低层钩子，优先选择系统级 `RegisterHotKey` 以避免注入类风险，牺牲 Win 键组合的部分系统抑制能力。
- 单实例采用本机命名互斥体 `Local\WindowMoveSingleInstance`，重复启动通过 `WM_USER+1` 消息通知已有实例唤回；仅对当前用户会话生效。

## 增量设计

- `src/global_hotkey.rs`：解析、规范化与序列化 `ctrl+alt+space` / `off` 绑定，提供跨线程通知通道。
- `src/global_hotkey_config.rs`：读写 `%LOCALAPPDATA%\Window Move\settings.txt` 的 `toggle=` 行；缺省值为默认绑定。
- `src/win32/single_instance.rs`：互斥体、消息窗口、`WM_HOTKEY`、注册/注销、重复启动通知、鼠标屏幕定位与管理器窗口唤醒。
- `src/app/global_toggle.rs` 与 `src/app/update.rs`：订阅全局按下事件，前台切换隐藏/唤出，设置中心保存与冲突提示。
- 设置按钮放在工具栏，设置面板替换侧栏，保持工具栏 6 项原有换行验收口径。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`（58 通过）、隔离桌面测试（5 通过）、`cargo build --release --locked`、`git diff --check`。
- 真机待验：真实物理键盘触发全局快捷键、实体双屏鼠标所在屏唤出、热插拔后唤出、Windows 10 与 ARM64。
- 回退：还原本分支改动，删除 `%LOCALAPPDATA%\Window Move\settings.txt` 恢复默认绑定。

项目原则例外：无。
