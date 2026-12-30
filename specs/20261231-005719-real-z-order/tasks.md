# 事项 52 迭代记录

- [x] 核对 7a364d0、GitHub #50、Astra 复核、依赖与回归入口。
- [x] 独立桌面比较五组已知次序和系统链，确认本机枚举方向。
- [x] 改写依赖选中或搜索提升的断言，补充三图交叠像素、命中与纯换序回归，记录修前结果。
- [x] 实现受限系统采样、身份过滤与相对序回退，布局绘制及命中共用同一序列。
- [x] 连接 watcher、刷新与唤回、操作后校准、拖动释放、菜单与缓存失效。
- [x] 验证混合变位、批量最小化、迟到消息和重用，执行隔离真窗与 Tiny Skia 验收。
- [x] 同步 origin/main 后运行 cargo fmt --check、git diff --check、cargo test --locked 和独立桌面测试，记录结果及实机边界。

## 已核实的实现与复现

- 先提交独立 Spec `1a08dcf`。在 `7a364d0` 代码上执行 `cargo test --locked -- overlap layout_dims_unmatched hit_order_follows_system reordering_does_not_hide`，7 项中 5 项失败。搜索、选择改变了排序和命中，同轮移动被误归为 WindowListChanged，前窗边框读到后窗绿像素 [30, 180, 40]，期望 [102, 128, 166]。实现提交 `2695397` 后这些回归通过。
- 普通合并 `52167be` 的第二父提交为 `69d914b1305e0c0c84e59dc0a1d79fcd2c51bb52`（事项 48，#56）。解决 `src/app/canvas.rs` 的冲突，保留 Picture::Image 和 Picture::Placeholder 两条路径、矢量占位、图标与自适应图钉，原占位渲染测试改用同一布局 Widget。
- 在三扇真实夹具上模拟首次轮询前增加一个成员，首次观测的系统序为 201，修复前界面残留 01。`ace0f12` 在首次和显式重采时对账成员及 placement，修复后布局为 201。以下行号以该提交为准。
- `src/win32/windows.rs:20–70 window_z_order / filtered_z_order` 限长 16,384 步，遇重复、缺失、失效或换 PID 放弃该次顺序。`src/layout.rs:188–219 layout_front_to_back / layout_draw_order` 保留相同身份的最近相对序，新增目标暂排其后，过滤最小化窗口并反转绘制，`:337 hit_test` 逆序命中。
- `src/app/canvas.rs:199,270,453,569,692,737,747` 由同一 Widget 收发输入、提交 with_layer、按有序可见卡片缓存。每张可见卡片先提交背景、预览或占位与图钉，再提交普通框。屏幕标签在卡片下方，滚动条及条带优先于卡片。新增层数与可见卡片数成线性关系，缓存命中复用几何。
- `src/app/tracking.rs:31,149,173,196,218,247` 以 WindowTarget 比较成员和变位，换序信号触发实时读取，布局菜单按原位置复核命中。`src/app/update.rs:8` 在拖动结束或取消后处理延迟采样，覆盖点击释放和多条提前返回路径。`src/app/commands.rs:219,252` 在激活或状态操作后读回，`hotkeys.rs:119 show_manager` 与 `hidden.rs:282 restore_hidden_ids` 复用 refresh。
- `src/app/menu_tests/rendering/layout_bounds.rs:158,211` 使用三张实色交叠图、同一缓存、左右键与拖动目标，核对前窗颜色、边框、图钉、后窗遮挡及 100/125/150/200% 深浅色余边 alpha 合成。暗色余边按主题底色和透明度逐通道计算期望值。`src/app/menu_tests/layout_menu.rs:201` 覆盖模拟跨屏改选、搜索、菜单保持和失效。混合移动、置顶与最小化、旧消息、句柄重用及 24 窗最小化见 `src/app/tracking.rs:526,545,589,617`。
- `src/app/menu_tests/layout_menu/z_order.rs:58,140,163` 以 GW_HWNDLAST → GW_HWNDPREV 反向交叉核对。纯换序 012 → 120，拖动保留抓点，松手前再次换序后读取 012，迟到信号仍读 012。预览请求代次和窗口序列稳定，任务数与 PrintWindow 调用均为 0。置顶组独立夹具先将普通窗口移到底部，再依次置顶，主动刷新和内部置顶读回 120 → 012。开发时在同一夹具连续移底后直接提升活动窗未得到置顶状态，改用独立夹具显式验证置顶标志及系统链。

## 本分支相对合并基线的文件

- 新增 `specs/20261231-005719-real-z-order/{spec,plan,tasks}.md`、`changelog.d/20261231-005719-real-z-order.fixed.md`、`src/app/menu_tests/layout_menu/z_order.rs`。
- 修改 `src/{model,layout,win32}.rs`、`src/win32/{ffi,windows}.rs`、`src/app/{canvas,commands,mod,multi_select,strip,tracking,update}.rs`。
- 回归用例修改 `src/layout/tests.rs`、`src/app/interaction_tests.rs`、`src/app/menu_tests/{hidden,layout_menu,rendering}.rs`、`src/app/menu_tests/layout_menu/scrollbar.rs`、`src/app/menu_tests/rendering/{interaction,layout_bounds}.rs`。

## 合并后最终回归

- 2026-12-31，代码 `ace0f12`，包含 `origin/main 69d914b`。运行 `cargo fmt --check`、`git diff --check`、`git diff --check origin/main...HEAD` 均通过。每组测试在启动前设置独立的临时 LOCALAPPDATA 和 APPDATA，子进程继承对应环境。
- `cargo test --locked` 共 373 项，301 通过，0 失败，72 忽略。子进程重入的单项输出已包括在父测试中。
- 使用 CreateDesktopW 创建非输入桌面，以 STARTUPINFO.lpDesktop 指定 WinSta0 下的独立桌面，运行 `cargo test --locked --no-run` 生成的二进制。参数 `--ignored --test-threads=1 desktop_ shortcut_native ignore_settings_center_lists choice_persistence --skip desktop_move_to_cursor_uses_the_pointer_screen`，59 通过，0 失败，0 忽略，314 过滤。其中 53 项 desktop_ 包含上面三项 Z 序真窗回归，另有 6 项快捷键与设置回归。
- 同样隔离运行 `--ignored --test-threads=1 render_ screenshot_matrix`，10 通过，0 失败，0 忽略，363 过滤，含事项 48 矢量占位、图钉、布局滚条、范围选择及多语言渲染。
- 72 个默认忽略项中单独通过 69 项，未执行 3 项。涉及 SetCursorPos 的 `desktop_move_to_cursor_uses_the_pointer_screen` 留给独立输入环境，另两项为创建真实托盘图标的 `tray_icon_survives_create_and_drop` 和联网的 `fetch_latest_tag_fails_fast_or_returns_a_release`。总计 370 通过，0 失败，3 未跑。

## 验证边界

- 合成多屏与隔离真窗覆盖了系统链、置顶组、刷新、拖动、隐藏恢复、最小化条带、菜单及预览回归。物理多屏切焦、交互桌面手动刷新、隐藏恢复、条带和弹窗的人工验收仍待实机。前台激活是否获准由系统决定，隔离夹具只验证实际状态回读。大量窗口的帧耗时与内存峰值未实测。
