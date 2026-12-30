# 需求：事项 45 隐藏恢复面板与系统落点

## 背景与依据

[GitHub #43](https://github.com/57ggfk/window-move/issues/43)。行号以 2026-12-30 核实的 HEAD 和 origin/main 共同基线 `563981ac8ea698369cf35eaa619d8e6fabf1eb58` 为准，包含事项 46（#51）。

### 已核实事实

- `src/app/view.rs:800–970 hidden_panel_view` 固定宽度 360，滚动内容含逐屏、逐项及末尾所选动作，每次构建调用 window_icon。分发见 `src/app/mod.rs:151–161` 与 `src/app/update.rs:278–331`。普通点击替换选择，双击直接激活，快捷键入口见 `src/app/shortcuts.rs:87`。
- `src/app/hidden.rs:29–109` 已有 reconcile_hidden、check_hidden_windows 和保存后同步。HiddenStore::current/observe/record_outcome（`src/hidden.rs:486–525`）按代次匹配，区分外部显示、拒绝、暂时不可读与终态隔离。托盘命令携带 HiddenId 快照（`src/app/update.rs:738–744`）。
- `src/app/hidden.rs:225–347` 恢复和退出先对账并枚举屏幕，批处理再探测。`src/hidden.rs:527–609` 选择工作区并计算坐标，`src/win32/hidden.rs:209–336` 回放 placement 和置顶，校验显示器、状态和位置。隐藏用 SW_HIDE，写盘失败还有独立的恢复调用（`src/app/hidden.rs:143–151`）。

### 推断与取舍

- 已显示但系统调整位置的窗口可能被误报失败。先对账再组批也可能丢掉本次失败原因。按 astra-review-report.md 第 24–29 行及当前代码处理。analysis-ux-report.md 第 39–74 行建议保留双击、按历史状态调用 ShowWindow、放宽标题检查。双击与勾选冲突，最大化命令可能抢焦点，放宽身份与事项 46 冲突。采用只显示的 SetWindowPos 并验证系统保留的状态，沿用严格身份检查。
- 取代 `specs/20261229-230000-hidden-window-safe-restore/spec.md` AC2 的原屏标注、双击激活和指定屏恢复，单项也走勾选。AC5 由原屏回退可见区域改为系统决定最终落点，旧账本字段仍可读取，保留正常退出恢复和异常退出提示。屏外恢复入口有自己的筛选条件，隐藏恢复不保证所有窗口都落在可见区域。

## 验收标准

- AC1 固定标题、已选数、恢复所选和全部恢复。窄窗自适应，仅列表滚动。零选禁用恢复所选，空表显示空态且两个按钮禁用。点击行和 Space 独立切换，多次点击只改变勾选。
- AC2 Tab 和 Shift+Tab 在浮层可用项内循环，行焦点随键盘滚入视口，Enter 执行聚焦动作，Esc 关闭并保留搜索。辅助功能可读列表、勾选状态、数量及按钮。沿用 display_title 遮蔽标题。图标按代次异步取一次，等待和失败时有通用图标。
- AC3 面板、托盘、撤销、退出及回滚共用显示逻辑。已显示只同步，仍隐藏者只显示，按同一身份且 WS_VISIBLE 判定成功。尊重 Windows 保留的普通、最小化、最大化状态及当前几何和置顶。托盘显式单项另试激活，单报激活失败。
- AC4 按代次清理成功项，保留可重试项与冲突证据。报告成功数、失败数和原因，零成功也据实反馈。恢复后刷新和等待画面。

## 待验证

在私有桌面以自有窗口实测显示标志、焦点和磁盘账本。区分失效显示器记录与物理断屏，区分托盘命令和 Explorer 交互。结果记入 tasks.md。
