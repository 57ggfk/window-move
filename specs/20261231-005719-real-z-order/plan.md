# 实施方案

1. 在 `src/win32/windows.rs` 和既有 FFI 层加入有界顶层链读取。只接受 `enumerate_windows_excluding` 过滤出的目标，按 HWND 查找并复查 PID。链结束过早、成环、超限、身份失效返回不完整信号。将集合变化下的相对序回退和底到顶投影放在布局逻辑，保留原始 WindowInfo 序列。
2. `src/app/tracking.rs DesktopSnapshot::observe` 按 WindowTarget 做集合与 placement 比较，Z 序为独立输入。同一轮交付换序与变位，保留批量最小化的合并策略。新旧消息交错时由当前身份和实时系统值裁决；不完整采样有后续重试机会。复用 `App::refresh` 的重建路径，单独提供仅校准层级的入口。
3. 连接 `src/app/update.rs App::update`、`drag.rs card_released / drag_end`、`commands.rs activate_card / perform_action` 等入口。延迟的信号只表示需要重读，释放后按实际状态结算。通过 `menu.rs WindowMenu::cancel` 的代次机制撤销旧命中。
4. `src/app/canvas.rs layout_view` 在已有裁剪 stack 内分层。缓存键包含有序身份，背景屏幕先画，再逐卡提交，图像上的普通框要晚于本卡图片、早于上一张卡。滚动条和最小化条带保留优先级。沿用单一画布输入与 `layout_card_rect`、`hit_test`，几何和预览尽量共享，避免按卡克隆整份窗口列表。
5. 先写会失败的旧行为回归，再补采样和 watcher 测试，使用 `src/app/menu_tests/rendering/layout_bounds.rs` 的 Tiny Skia 渲染入口和 `menu_tests.rs desktop_list` 真窗夹具。隔离 LOCALAPPDATA 与 APPDATA，CreateDesktopW + STARTUPINFO.lpDesktop 启动测试进程，使用自建窗口。记录通过、失败、忽略和未验范围。
6. 推送前 fetch 并普通合并 origin/main，复核与事项 48 的交集，重跑格式、差异、锁定依赖测试及私有桌面回归，普通推送当前分支，核对远端提交。
