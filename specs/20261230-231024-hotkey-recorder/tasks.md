# 任务与验收记录

- [x] AC2、AC4 先复现同批输入问题并记录失败。
- [x] AC1、AC2、AC3 三语录制、键帽、键盘导航、清除、取消、UIA。
- [x] AC4、AC5 区分注册与配置，查重、重试、回滚及原生消息会话隔离。
- [x] AC1–AC5 更新操作说明并验证旧配置、默认值、重启、冲突和布局。
- [x] 记录 cargo fmt --check、git diff --check、cargo test --locked 与独立桌面结果。

## 核实结果

- 修前，src/app/menu_tests/batch.rs 的 recorder_captures_find_in_the_activation_batch 单测失败，Enter 和 Ctrl+F 同批仅产生 SaveHotKey。修后该用例及鼠标同批录制、修饰键预览、重复输入、IME、失焦、Tab 与清除回归通过。全量回归曾暴露清除失败时焦点回跳，已修复并复测 close_choices_follow_tab_in_the_same_input_batch。
- src/app/input.rs 的 InputLayer::record_key 和 src/app/recorder.rs 的 App::update_recorder 负责同步拦截和提交。src/app/hotkeys.rs 的 App::global_hotkey 根据 Bindings::keys 查找当前动作。src/win32/single_instance.rs 的 Bindings::start_recording、finish_recording 令异步旧消息失效，并在结束时移除本窗口队列内待处理的 WM_HOTKEY。独立 Show 可正常唤回。
- 合入 origin/main 65cf0e2 后于 25003c5 复测。cargo fmt --check、git diff --check、git diff --check origin/main...HEAD 通过。cargo test --locked 为 269 通过、0 失败、66 忽略。测试和子进程使用临时 LOCALAPPDATA 和 APPDATA。
- 用 CreateDesktopW 和 CreateProcessW 的 lpDesktop 运行 cargo test --locked --no-run 生成的测试程序。参数为 --ignored --test-threads=1 --nocapture desktop_ shortcut_native ignore_settings_center_lists choice_persistence --skip desktop_move_to_cursor_uses_the_pointer_screen。独立桌面 54 通过、0 失败、1 未跑。src/app/menu_tests/movement.rs 的鼠标定位用例调用 SetCursorPos，留给独立输入环境。
- 真实 RegisterHotKey 冲突、含 Win 的组合注册、写入失败回滚、重试、清除、旧配置与重建 App 后重载通过。恢复默认走 apply_defaults 成功路径。录制期间以合成按键、窗口消息及注册 ID 验证自有与其他绑定、过期消息和夹具窗口状态。系统仅加载 HKL 0x08040804，AZERTY 和 QWERTZ 采用模拟映射。
- cargo test --locked render_recorder_fixtures -- --ignored 单独通过 1 项，生成 48 张 tiny-skia 合成图，覆盖简中、繁中、英文，浅色与深色，480×320 和 1080×760，100%、125%、150%、200%。抽查包括未生效、重试、长键帽、未设置及录制焦点。src/app/a11y.rs 的逻辑树断言核对稳定 ID、名称、焦点与可用性。
- 共复跑 66 个忽略项中的 55 个。另 11 个包含上述指针定位、8 个其他截图、托盘图标和联网请求用例。实体键盘与其他真实布局、系统抢键、完整进程重启、物理多 DPI 及读屏仍需专用环境验证。
