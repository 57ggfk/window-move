# 任务：事项 46 隐藏窗口对账

对应 spec.md 与 plan.md · 20261230-205949-hidden-window-reconcile

## 增量 1 账本与 Win32

- [x] T01 [AC1, AC3, AC5] 代次、身份、隔离、读失败和迟到报告回归。
- [x] T02 [AC1, AC2, AC4] 统一实况检查，隐藏前预检，恢复写入前跳过已显示窗口。

## 增量 2 应用和托盘

- [x] T03 [AC1–AC4] 各触发点、勾选、撤销、计数、会话、保存错误与重试。
- [x] T04 [AC1, AC5] 菜单快照与复核、三语提示、使用文档。
- [x] T05 [AC1–AC5] 隔离真窗即时再隐藏、延迟显示、托盘恢复、退出与重启，执行格式、差异和测试检查。

## 实现与验证记录

- 对账入口见 `src/app/hidden.rs` 的 `start_hidden_session`、`reconcile_hidden` 与 `check_hidden_windows`。读写账本失败时保留错误供下一次复核，读取失败期间阻止空账本覆盖原文件。窗口身份读失败记为可重试，销毁、复用、身份变化写入隔离原因。旧文件继续按已有字段解析，代次只在进程内有效（`src/hidden.rs` 的 `HiddenId`、`HiddenStore::load_from/observe/record_outcome`）。
- Win32 操作见 `src/win32/hidden.rs` 的 `probe_hidden/hide_window/restore_hidden`。正常订阅使用 `src/app/tracking.rs WatchDesktop::run` 和 `src/win32/tray.rs hidden_changed` 检查最新账本快照。构建菜单使用 `menu_snapshot`，返回命令通过 `event_for_menu_id` 查原快照。应用收到通知就重新读取当前记录。恢复命令、面板单项及撤销按代次匹配。
- 红绿验证：首次运行 `cargo test --locked late_restore_report` 复现同秒内旧报告移除新记录，断言得到 None。最终 `cargo test --locked` 通过 244，失败 0，忽略 58。覆盖失败写入后的重试、损坏账本保护、同句柄换 PID、标题和签名、迟到报告、重复隐藏、拒绝重试、隔离与会话，以及托盘菜单错行和过期代次保护。
- `cargo fmt --check`、`cargo check --locked` 和 `git diff --check` 通过。测试进程与子进程启动前，LOCALAPPDATA、APPDATA 均指向工作树 target 下独立临时目录。
- 私有桌面：CreateDesktopW 创建独立非输入桌面，CreateProcessW 通过 STARTUPINFO.lpDesktop 启动测试进程。使用 `cargo test --locked --no-run` 生成的测试二进制，加 `--ignored --test-threads=1 --nocapture`，按完整测试名用 `--skip` 排除 7 个合成渲染用例、真实通知区图标及联网用例。执行 49 项，48 通过，1 失败。唯一失败为 `app::menu_tests::movement::desktop_move_to_cursor_uses_the_pointer_screen`（`src/app/menu_tests/movement.rs:128` 调用 `src/win32/screens.rs:8–13 cursor_position`，GetCursorPos 返回 Windows 错误 5）。从 `git archive e0d4276dc621942c81aed150d2f8084c259dd0fb` 独立构建基线并在同类桌面单跑，得到相同行号及权限错误。
- 其中 6 项隐藏相关真窗用例全部通过。`src/app/menu_tests/hidden.rs:193` 用自有 STATIC 窗口在轮询前重显、移动、立即再隐藏，验证重复请求和迟到命令。随后由真实 WatchDesktop 线程捕获被忽略窗口延迟重显，收托盘后使用实际菜单快照、事件队列和恢复命令，比较活动计数、面板数据、托盘、磁盘、勾选和撤销。`:258` 验证退出保留外部最大化状态与坐标、启动仅提示剩余隐藏项、撤销和唤回。`:314` 覆盖独占锁定、写入失败回滚、空账本重试。`:356` 覆盖空标题读失败、恢复重试、无效屏幕拒绝、改名后隔离留证。原有 `:53` 及 `src/app/menu_tests/rendering/interaction.rs:315` 同步通过。
- 验证边界：单屏私有桌面。重启通过重新创建 App 并加载磁盘模拟。托盘验证覆盖菜单数据和命令派发，Explorer 实际鼠标点击、第三方应用特有时序、强杀独立进程、实体多屏与实际 HWND/PID 循环复用未实测。
