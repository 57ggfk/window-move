# 任务与验收记录

- [x] T01 AC5 设置字段、旧配置兼容、往返和验证测试。
- [x] T02 AC1/AC2 启用状态、统一保存/注册/回滚、重建保持和禁用不触发。
- [x] T03 AC3 逐项恢复默认与现有全部恢复默认同步。
- [x] T04 AC1/AC3/AC4 设置中心控件、键盘顺序、三语和 UIA。
- [x] T05 AC1–AC5 原生快捷键隔离测试、定向测试、文档与变更片段。
- [x] T06 AC5 格式检查、差异检查、提交并普通推送。

## 核实结果

- `src/settings.rs` 为三项快捷键新增独立启用字段，缺省启用并兼容旧文件的 `toggle`/`move_foreground`/`hide_foreground`。`src/app/hotkeys.rs` 统一计算实际注册组合；禁用项不入注册表，恢复或启用继续通过 `Bindings::replace` 先注册、再写盘并在任一失败时回滚。`src/app/update.rs` 的现有全部恢复默认同步恢复启用状态。
- `src/app/recorder.rs` 与 `src/app/view.rs` 为每项增加启用/禁用和恢复默认控件，保留录制、清除、取消、重试与冲突提示；`src/app/a11y.rs` 增加稳定名称与可聚焦状态，`src/i18n.rs` 覆盖简中、繁中、英文。应用内固定快捷键不在可配置范围内。
- 非忽略定向测试（临时 `LOCALAPPDATA`/`APPDATA`）：`global_hotkey::tests::` 3、`settings::tests::` 8、`app::hotkeys::tests::default_hotkeys_and_disabled_dispatch_are_stable` 1、`app::a11y::tests::recorder_exposes_localized_focus_preview_and_registration_status` 1、`app::menu_tests::batch::recorder_` 5、`app::menu_tests::rendering::localization::keyboard_selects_appearance_without_activating_windows` 1、`app::menu_tests::rendering::localization::recorder_click_and_chord_share_a_batch` 1、`win32::hotkey_layout::recorder_uses_layout_vk_for_azerty_and_qwertz_positions` 1，共 21 通过、0 失败。
- 原生忽略测试 `app::hotkeys::tests::shortcut_native_settings_report_conflict_and_reload_the_saved_keys` 在 `CreateDesktopW` + `STARTUPINFO.lpDesktop` 后台私有桌面与临时环境目录中通过。测试使用独立仅消息窗口和非默认组合，覆盖启动冲突、重复、注册与写盘回滚、禁用不注册、禁用时改键、重新启用冲突/重试、重建保持、逐项恢复默认回滚与成功；父进程与子进程各 1 项通过。
- 未运行：全量 `cargo test`、完整隔离桌面矩阵、完整渲染矩阵（按要求留给协调器）；真实物理键盘、系统级抢键、读屏器朗读和真实默认组合的成功重注册（当前桌面已有实例占用默认键，默认映射由单测覆盖）。
- `cargo fmt --check`、`git diff --check` 均通过；提交与远端头 SHA 见 worker_done 报告。
