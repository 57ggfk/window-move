# 任务：管理器内快捷键

对应需求 `spec.md` 和设计 `plan.md` · 20261223-194550-manager-shortcuts

## 增量 1：最小可验证路径

- [x] T01 [AC1–4] 补回归并记录红灯。
- [x] T02 [AC1–3] 验证纯版键盘、滚动与目标保护。

## 增量 2：边界与回归

- [x] T03 [AC3–4] 验证组合版菜单和命令保护。
- [x] T04 [AC5] 外部只读 UIA 单控件试验。
- [x] T05 [AC1–4] 双语碎片、检查、构建和自动烟测。
- [ ] T06 [AC1–4] 人工键盘、中文输入法、多屏混合缩放及 Windows 10/11 验收。

## 证据

Windows 11 家庭中文版 Build 26300。独立版基线 main 5315b3a，组合版另含 R1、R2.1、R2.2。使用独立 Win32 桌面，启动时枚举到 0 个候选窗口，只操作自建测试窗。首轮烟测时两块屏幕，最后运行桌面回归和烟测时三块屏幕，均为 1920×1080、100% 缩放，横向排列，主屏原点 (0, 0)。

### 自动化回归

- T01 在两个临时副本先运行 `cargo test --locked shortcut_tests`，基线缺少快捷键入口和分组导航。追加测试复现了输入法组合未覆盖整个选词期、重复 Esc 关闭新菜单。
- T02 通过 iced 的完整视图分派键盘事件，验证搜索控件捕获 Enter、放行方向键和 Esc 取消。用 350×125 视口验证最后一项和第一项的实际滚动偏移。覆盖过滤、跨分组顺序、无匹配、布局、失焦、重复、修饰键和输入法事件序列。
- T03 在组合版真实菜单组件上验证右键选中 B、菜单方向键、Esc 逐层返回、再次清空、重复键和组合输入隔离、失焦和旧指令失效。组合回归通过自建窗口实测 B 从 (64, 64) 移到 (2640, 380)，A 保持原位。
- `cargo test --locked` 独立版 18 通过、1 另测，组合版 37 通过、3 另测。隔离桌面上串行执行 `cargo test --locked -- --ignored --test-threads=1 --nocapture`，分别通过 1 和 3 项。测试将焦点条件设为真，经快捷命令调用共享 Win32 激活，系统拒绝时状态栏显示失败，目标仍为普通非置顶，PID 变化后拒绝操作并清除选择。
- T05 以对应副本的检查脚本校验 Spec 和双语碎片。执行 `cargo fmt --check`、`cargo build --release --locked`。两份锁文件各自与基线一致，独立版开启 iced advanced 功能。独立版和组合版 exe 分别为 7,395,328 与 9,570,816 字节。
- 隔离桌面初次运行 `scripts/smoke-full.ps1` 时，进程的主窗属性指向空标题的 UAC_InputIndicatorOverlayWnd，报 Lost test window。仅在隔离 PowerShell 7 进程设置 UTF-8 并用 Update-TypeData 让 MainWindowHandle 和 MainWindowTitle 按 PID 和真实标题解析，在两版直接运行原烟测脚本均得到 ALL PASS。跨屏、最大化、还原、关闭、列表和布局启动及 WM_CLOSE 均通过。组合版额外验证切换目标置顶两次，管理器始终置顶。

### 外部单控件试验

T04 在单独进程运行 Windows UI Automation 客户端，按标题和 PID 核对 HWND 后用 `AutomationElement.FromHandle` 取根，用 `FindAll` 和 `ControlType.Edit` 属性条件查询后代并读取属性。自建 WinForms 应用只含一个文本框，结果为 1 个 Edit，Name 为 Probe Search，AutomationId 为 ProbeSearch，IsKeyboardFocusable 为 True。两版管理器主窗根都是 ControlType.Window，后代 0，Edit 0。当前 iced 内部的控件 ID 尚无法从该 UIA 树读取，R6 仍需验证提供程序及节点同步。

### 待人工验收

隔离桌面 GetForegroundWindow 返回 0，无法验证成功切前台。待在交互桌面使用自建测试窗执行 Ctrl+F、中文选词、↓、Enter，核对前台 HWND 和双方置顶样式，再验证真实鼠标菜单与两次 Esc。Windows 10、负坐标和混合 DPI 尚未覆盖。
