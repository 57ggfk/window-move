# 任务：事项 45 隐藏恢复面板

对应 spec.md 与 plan.md · 20261230-214626-hidden-restore-panel

## 增量 1 恢复语义

- [x] T01 [AC3, AC4] 真窗验证三种状态、位置、置顶、焦点和账本，移除旧恢复几何。
- [x] T02 [AC3, AC4] 复核、托盘、撤销、退出、回滚和部分失败共用结果。

## 增量 2 面板与验证

- [x] T03 [AC1, AC2] 固定操作区、选择与焦点、异步图标、隐私、辅助功能和三语文案。
- [x] T04 [AC1–AC4] 更新回归、使用文档、变更片段，执行默认集与私有桌面测试。

## 实现及验证记录

- `src/win32/hidden.rs:66,98,173,195` 将身份读取与几何分开。目标进入 restore_hidden 只做一次操作前 probe_hidden，已显示即跳过，仍隐藏时调用 SetWindowPos，显示后再核对身份和可见性。SW_HIDE 实测保留普通、最小化和最大化状态，显示标志采用 SWP_SHOWWINDOW、SWP_NOMOVE、SWP_NOSIZE、SWP_NOACTIVATE、SWP_NOZORDER、SWP_NOOWNERZORDER。托盘单项显示成功后另试激活。
- `src/app/hidden.rs:97,242,282,327` 继续按代次对账，目标以外的记录单独复核，目标的失败原因计入本次报告。撤销、退出和写盘失败回滚复用显示路径。恢复结果跨首次窗口列表刷新或托盘唤回保留，见 `src/app/update.rs DesktopWindowListChanged` 和 `src/app/hotkeys.rs show_manager`。
- `src/app/view.rs:837 hidden_panel_view` 固定标题、操作栏和已选数，行用复选框及现有通用图标。打开时、启动异常恢复和后续新增记录均按 HiddenId 异步缓存，见 `src/app/hidden.rs:435 with_hidden_icons`。键盘事件由 `src/app/input.rs:261` 优先交给 hidden_key，复用 shortcuts::Reveal。Tab 顺序是返回、各行、可用的恢复按钮。辅助功能通过 `src/app/a11y.rs:112` 和 `src/win32/a11y.rs` 公开列表、已选数、复选框勾选和聚焦状态。
- 红绿记录：原恢复路径覆盖隐藏期间的置顶变化，断言得到 false。原连续单击仅留下第二项，浮层缺少可访问操作。首次补测自动刷新和唤回，失败原因分别是报告被清空和被唤回错误覆盖。对应断言修复后通过。
- 父进程与子进程启动前为 LOCALAPPDATA 和 APPDATA 分配工作树 target 下的临时目录。默认 `cargo test --locked` 通过 248，失败 0，忽略 60。`cargo fmt --check`、`git diff --check` 和 `cargo check --locked` 通过。渲染与键盘测试见 `src/app/menu_tests/rendering/interaction.rs:315,370,443,475,509`，覆盖 0、1、64 项和 480×320 下首尾滚动、Esc、双击及隐私。简中 1×、繁中 1.5×、英文 2× 的合成渲染验证标题变化时掩码画面一致。已查看 480×320 和 1080×760 渲染图。
- 私有桌面使用 CreateDesktopW 创建非输入桌面，CreateProcessW 通过 STARTUPINFO.lpDesktop 运行 `cargo test --locked --no-run` 产物，参数 `--ignored --test-threads=1`。60 个忽略项中实际执行 58 项，57 通过，1 失败。私有桌面组 51 项通过 50，7 项合成渲染全过。未运行 2 项为 `win32::tray::tests::tray_icon_survives_create_and_drop` 与 `win32::update_feed::tests::fetch_latest_tag_fails_fast_or_returns_a_release`。
- 唯一失败为 `app::menu_tests::movement::desktop_move_to_cursor_uses_the_pointer_screen`。在 `src/app/menu_tests/movement.rs:128` 调用 `src/win32/screens.rs:8 cursor_position` 时，GetCursorPos 返回系统错误 5。用 git archive 取基线 563981ac 独立构建，在同类非输入桌面单跑，复现相同行号和错误。
- 8 项隐藏相关真窗测试全部通过。自有 STATIC 夹具验证四窗勾选两项后托盘恢复其余两项、显示前后活动窗口与键盘焦点、前台句柄、三种显示状态、隐藏期间改变坐标和置顶、身份冲突与写入失败回滚、磁盘账本、唤回、撤销、退出和启动，见 `src/app/menu_tests/hidden.rs:58,92,150,292,371,427,469` 及上述双击用例。拒绝重试与零成功文案由 `src/app/hidden.rs:510` 的合成报告覆盖。
- 覆盖边界为单屏非输入桌面。以无效显示器记录模拟原屏消失，以夹具在隐藏期间改变坐标模拟系统调整。托盘覆盖菜单快照和命令派发，启动用重新加载账本模拟。物理拔屏、第三方应用特有行为、Explorer 实际点击、读屏器实听和真实输入桌面前台切换未实测。
