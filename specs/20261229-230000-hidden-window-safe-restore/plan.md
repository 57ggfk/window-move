# 设计：事项 37 所选窗口隐藏与安全恢复

## 方案

1. `src/hidden.rs`（纯逻辑 + 序列化）：定义 `HiddenWindow` 身份记录、`HiddenStore`（按 hwnd 索引、逐项持久化、恢复资格判定、部分失败报告、崩溃标记状态）、持久化到 `%LOCALAPPDATA%\Window Move\hidden_windows.txt`（临时文件 + 原子替换）。身份复核以 hwnd + pid + 标题 + 程序名 + 确定性签名/FNV-1a 为准；复用句柄绝不恢复。记录包含原屏幕 monitor/序号、窗口矩形、原生 `WINDOWPLACEMENT` 的 flags/min/max/normal、最小化/最大化状态与置顶状态。
2. `src/win32/hidden.rs`：用 `ShowWindow(SW_HIDE)` 隐藏窗口；隐藏前捕获身份和原生 `WINDOWPLACEMENT`，隐藏后确认窗口仍存在且确实不可见；恢复时先在隐藏态复核身份，再用 `SetWindowPlacement` 还原 normal rect 与最小化/最大化状态、用 `SetWindowPos` 还原置顶关系；原屏断开或指定屏幕时在工作区居中，恢复后复核身份、monitor、状态、置顶与 normal rect。
3. `src/global_hotkey.rs` / `src/settings.rs` / `src/win32/single_instance.rs`：新增 `HIDE_FOREGROUND_ID` 与 `hide_foreground` 独立字段，`Bindings` 扩为三路绑定并保留冲突保护、恢复默认与设置中心输入。
4. `src/app/hidden.rs` + `src/app/mod.rs` / `update.rs` / `view.rs` / `menu.rs` / `input.rs` / `hotkeys.rs`：接入两视图右键菜单（多选时保留选择并显示“隐藏所选”）、Ctrl/Shift 多选、工具栏隐藏计数浮层、托盘子菜单、状态栏撤销提示、正常退出恢复与崩溃恢复入口。浮层使用 `stack!` 叠加在右上角，不抓缩略图，只显示应用图标、隐私遮罩标题与原屏幕。
5. `src/win32/tray.rs`：右键菜单增加「已隐藏窗口」子菜单（使用 `CreatePopupMenu` + `AppendMenuW`），菜单 ID 动态映射到隐藏记录列表，事件携带目标 hwnd；三语文案随语言切换。
6. `src/i18n.rs` / `src/i18n/errors.rs`：三语词条与诊断，隐私模式遮蔽敏感标题。
7. `specs/.../tasks.md`、隔离真窗回归测试、前后截图与验证脚本、README/USAGE/changelog 碎片。

## 关键决策

- **账本即真相**：仅在 `ShowWindow(SW_HIDE)` 成功且复核隐藏后写入记录；恢复成功才移除记录；失败保留记录并给出明确原因，避免静默丢窗。
- **干净退出标记**：启动写 `session=active`，正常退出恢复后写 `session=clean`；下次启动若不是 `clean`，保留账本并在状态栏提示崩溃恢复入口，绝不自动恢复可能已复用的句柄。
- **恢复路径绕过排除规则**：隐藏列表与托盘恢复按账本身份复核，不让忽略规则阻断恢复。
- **不抓缩略图**：浮层仅用 `win32::window_icon` 取应用图标，隐私模式遮蔽标题；隐藏窗口不进入 `App::windows` 与预览缓存。
- **退出与最小化分开**：窗口关闭请求和托盘“退出”都进入 `App::request_exit`，先恢复账本内窗口再调用 `iced::exit`；最小化到托盘或全局键隐藏管理器不退出，也不恢复用户窗口。iced 0.14 没有 `on_close`，因此使用 `exit_on_close_request(false)` + `window::close_requests()`。
- **撤销保护**：每次隐藏记录本次成功隐藏的句柄，状态栏“撤销隐藏”只恢复最近一次隐藏；批量部分失败保留失败项并给出计数/原因，不静默丢弃账本。

## 回退

删除 `src/hidden.rs`、`src/win32/hidden.rs` 与相关接线即可移除功能；账本为空时不影响既有行为。
