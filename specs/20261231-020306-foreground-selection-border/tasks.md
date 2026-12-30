# 事项 51 迭代记录

- [x] 核对基线 `b6d9176`、事项 52 分层实现、Tiny Skia 绘制顺序与前台符号。
- [x] 编写相交卡片前景完整边框回归并覆盖交叠遮挡、内部颜色与命中。
- [x] 增加独立前台采样、状态消息、基线/焦点/激活即时同步，验证零预览抓取。
- [x] 实现卡片之后的独立无输入描边层，保持命中、条带、菜单和滚动条顺序。
- [x] 覆盖前台切换、同句柄换进程、多选、搜索、置顶、拖动、裁剪与条带渲染回归。
- [x] 运行格式、差异、锁定测试与隔离桌面测试，记录真实通过/失败/未跑和实机未验证项。
- [x] 普通同步 `origin/main`，提交文档与实现，普通推送并核对远端头 SHA。

## 已核实的实现与复现

- 先提交独立 Spec `9af5744`，再提交实现 `79e648f` 与测试补充 `5eb4df5`。合并 `origin/main` 的 `3ca16aa`（事项 50，#58）为普通合并提交 `7a2429b`；唯一冲突在 `src/app/tracking.rs` 的 watcher 循环，保留事项 50 的 `CheckPreviews`/`denied` 逻辑与事项 51 的 `ForegroundChanged` 发送，未改写玻璃或预览缓存实现。
- `src/win32/single_instance.rs:450–461` 的 `foreground_window_target` 复用 `is_foreground` 并补可见性检查；`src/app/tracking.rs:43–81,142–183` 在桌面采样中独立比较 `Option<WindowTarget>`，顺序/位置不变也会发出 `ForegroundChanged`。`src/app/tracking.rs:202,226–228,366`、`src/app/update.rs:117–130,562`、`src/app/commands.rs:227,255` 覆盖基线、`Focus`/`Blur`、刷新、双击激活与状态操作后的同步；`ForegroundChanged` 只改 `App.foreground`，预览代次、请求列表和 `PrintWindow` 计数不变（`src/app/tracking.rs:775`）。
- `src/app/canvas.rs:778–797` 的 `foreground_card` 要求单选主选中、可见非最小化且 `WindowTarget`（HWND+PID）等于真实前台；`:553–563` 在卡片层之后提交独立描边层，沿用 `paint_card_stroke` 内描与 `drag_border` 2.5 优先级，位于滚动条、最小化条带与菜单之前。`CanvasKey.foreground`（`:703,773`）使前台单独切换也能刷新缓存；命中逻辑未改。
- `src/app/menu_tests/rendering/foreground_border.rs:170,270,329,377,394,475` 使用真实 Tiny Skia 与两张相交实色图片，覆盖深浅色、1.0/1.5/2.0 缩放、四边连续性、内部颜色、命中和拖动目标、前台单独切换、同句柄换 PID、多选、搜索、置顶、管理器置顶、拖动框优先级、最小化条带与最大化裁剪内描。`src/app/tracking.rs:734,775,810` 覆盖前台独立采样、基线/消息零抓图与 `Focus`/`Blur` 重同步；`src/app/menu_tests/rendering/interaction.rs:683` 在隔离真窗双击激活后核对 `App.foreground` 与实际系统前台一致。

## 合并后最终回归

- 2026-12-31，最终代码 `5eb4df5`（含 `origin/main 3ca16aa`）。`cargo fmt --check`、`git diff --check` 均通过。
- `cargo test --locked`：390 项，314 通过，0 失败，76 忽略。测试自身重入的子进程输出（各 1 通过）已包含在父测试中。
- 隔离私有桌面（`CreateDesktopW` + `STARTUPINFO.lpDesktop`，临时 `LOCALAPPDATA`/`APPDATA`）运行 `--ignored --test-threads=1 desktop_ shortcut_native ignore_settings_center_lists choice_persistence --skip desktop_move_to_cursor_uses_the_pointer_screen`：63 通过，0 失败，0 忽略，327 过滤。
- 同一隔离环境运行 `--ignored --test-threads=1 render_ screenshot_matrix`：10 通过，0 失败，0 忽略，379 过滤。
- 76 个默认忽略项中单独通过 73 项，0 失败，3 项未跑：`desktop_move_to_cursor_uses_the_pointer_screen`（需要 `SetCursorPos` 输入环境）、`tray_icon_survives_create_and_drop`（创建真实托盘图标）、`fetch_latest_tag_fails_fast_or_returns_a_release`（联网）。

## 验证边界

- 合成 Tiny Skia 与隔离真窗覆盖了前景身份比较、交叠完整描边、条带/裁剪/滚动条顺序、零预览抓取及双击激活后的实际前台回读。隔离桌面无法替代物理交互桌面的人工验收：单击选择、双击成功或被拒、Alt+Tab、管理器置顶的实机观察仍待人工确认；前台激活是否获准由系统决定，夹具只验证实际状态回读。
