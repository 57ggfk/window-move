# 需求：事项 46 隐藏窗口被原应用显示后的对账

## 背景与依据

[GitHub #44](https://github.com/57ggfk/window-move/issues/44)。以下行号以 2026-12-30 核实的 HEAD 与 origin/main 共同基线 `e0d4276dc621942c81aed150d2f8084c259dd0fb` 为准。前置需求见 `specs/20261229-230000-hidden-window-safe-restore/spec.md` AC4–5。

### 已核实事实

- `src/win32/hidden.rs:114–152 hide_window` 在 SW_HIDE 后已检查存在和可见。随后 `src/app/hidden.rs:21–52 hide_targets` 才插入，出错就恢复。旧记录按 HWND 唯一，容量 64（`src/hidden.rs:10,378–399 HiddenStore::insert`）。
- `src/hidden.rs:50–53,70–87,635–654` 的时间精度为秒，签名只含身份。PID、标题、程序名、签名均受复核。`src/win32/hidden.rs:69–112 read_identity` 取程序文件名，标题为空、进程或几何读取失败均可能返回 None。`restore_hidden`（163–274）把 None 当作消失，写 placement 与置顶前缺少可见性保护。
- `src/app/mod.rs:292–325,479–485` 启动时先标会话再刷新和提示，收托盘后暂停 WatchDesktop。`src/app/tracking.rs:72–117` 每 150 ms 枚举，过滤规则或稳定快照都可能使显示变化没有通知（另见 `src/win32/windows.rs:95,159–169`）。`src/app/update.rs:12–25` 隐藏时仍接收 Tray。
- `src/win32/tray.rs:102–118,208–212,241–274` 按快照建菜单，WM_COMMAND 却查最新数组。`src/app/view.rs:728,798–812` 和 `src/app/a11y.rs:219` 读取计数。恢复结果及会话保存错误被忽略（`src/app/hidden.rs:12–16,196–216`，`src/hidden.rs:337–355`）。

### 推断与取舍

- 旧项仍在时再次隐藏，AlreadyHidden 路径足以解释闪现。具体第三方应用何时重显待实测。以 `astra-review-report.md:31–36` 及上述代码为准。`analysis-ux-report.md:106–111` 建议直接覆盖和放宽标题条件，与 AC4、现有身份测试及程序名读取方式冲突。采用严格复核、保留冲突证据及先摘除再采集。
- 依据 `docs/USAGE.md:86–94,131` 选择可见时随 watcher 核对，收托盘后按菜单构建和用户操作复核。事项 45 的面板简化和恢复落点另行处理。

## 验收标准

- AC1 仅查询账本目标的 Win32 存在、身份与可见性。同身份已显示即移除并落盘，清理对应勾选和撤销，面板、按钮、辅助功能与托盘一致。尊重应用显示决定。
- AC2 同身份仍隐藏时重复请求无副作用。外部显示后立即再隐藏使用新状态和新代次。保存失败回滚本次隐藏，回滚失败保留救援记录。对账、会话保存失败要反馈和重试。
- AC3 销毁、复用、身份变化分因提示并持久隔离。读失败和拒绝允许重试。可见但存疑记录退出活动计数，旧记录不得按句柄覆盖。
- AC4 启动提示前、打开面板、唤回、隐藏、恢复、撤销、退出及 watcher/托盘均复核。正常退出仅操作仍隐藏且通过身份检查的项。崩溃提示限剩余待恢复项。
- AC5 托盘单项与全部命令绑定建菜单时的目标，过期代次不得命中新记录。验证写盘、重入、退出和重启，真窗限私有桌面的自有夹具，父子进程启动前隔离 LOCALAPPDATA 与 APPDATA。

## 待验证

新增自动测试与隔离回归的结果记入 tasks.md。第三方应用特有消息时序、实体多屏及用户实际 Explorer 点击须与夹具证据区分。
