# window-move

Windows 10/11 屏幕布局管理器：把任意窗口快速移动到任意屏幕/位置，并管理窗口状态。

> 术语约定：**屏幕**指物理显示器；**虚拟桌面**是 Windows 原生概念，仅作为未来扩展点，本项目暂不实现。

## 功能

- 枚举所有可见窗口及其所在屏幕
- 把指定窗口移动到任意 `(x, y)` 坐标（跨屏），保留大小、不抢焦点
- 屏幕画布：按物理屏幕的相对坐标排列，窄窗口可纵向堆叠
- 拖拽窗口卡片到目标屏幕即可移动真实窗口
- 列表视图：按屏幕分组、大/小缩略图或紧凑应用图标、选中高亮、关键字检索
- 布局视图：真实尺寸比例、自动/竖屏排列、检索弱化+匹配置顶
- 右侧操作面板固定占位：移动到屏幕、居中、激活到前台、最大化/最小化/还原、置顶/取消置顶、关闭
- 本工具置顶开关（默认置顶），视图切换使用二元开关
- 缩略图：`PrintWindow(PW_RENDERFULLCONTENT)` 真实抓图，失败窗口回退占位
- 所选窗口隐藏：右键/Ctrl 或 Shift 多选批量隐藏，工具栏计数浮层、托盘子菜单与可配置前台隐藏快捷键；账本记录原屏、位置、大小与状态，正常退出自动恢复，崩溃后提供恢复入口并拒绝复用句柄
- 忽略管理与范围明确的快速排列：右键「更多操作」忽略窗口或应用，设置中心逐条管理并兼容旧排除规则；排列当前屏幕或已选窗口前先预览参与名单、目标屏幕与跳过原因，确认后整组撤销
- 已列出的窗口移动、缩放、最大化或还原后，列表和布局会自动更新该窗口的缩略图。最小化窗口以应用图标列在所属屏幕下方，可拖到其他屏幕的栏内保持最小化，或拖到画布还原。仅窗口内容改变时，可点击“刷新”重新抓图。
- CLI：`list` / `move` / `--move-to-screen` / `--window-action`

## 快速开始

```bash
cargo build --release
target/release/window-move.exe            # 打开屏幕布局管理器
target/release/window-move.exe layout    # 直接打开布局视图
target/release/window-move.exe list      # 列出可见窗口
target/release/window-move.exe move 0xd0a46 1920 0   # 移动到第二屏左上角
target/release/window-move.exe --move-to-screen 0xd0a46 1   # 居中到第二屏
target/release/window-move.exe --window-action 0xd0a46 maximize
target/release/window-move.exe --window-action 0xd0a46 activate
```

Windows 下也可用：

```powershell
./scripts/build.ps1 -Release
```

双击 `target/release/window-move.exe` 直接打开管理界面。PowerShell 脚本读取命令输出时，用管道等待图形程序退出并获取结果。

点击管理器的 × 或按 Alt+F4 默认隐藏到系统托盘。双击托盘图标、按 Ctrl+Alt+Space 或再次启动可唤回。右键图标选择「退出 Window Move」可结束程序。要让关闭按钮直接退出，在「设置中心 → 关闭窗口时」选择「退出程序」。

```powershell
$list = & ./target/release/window-move.exe list | Out-String -Stream
```

## 验证与设计

在有交互桌面的 Windows 上运行以下命令。完整冒烟测试创建专用临时窗口，验证移动、最大化、还原和关闭，再检查两种 GUI 启动方式。单屏环境只验证同屏移动。

```powershell
cargo fmt --check
cargo test --locked
cargo build --release --locked
pwsh -NoProfile -File ./scripts/smoke-full.ps1
```

- [项目结构复盘与后续任务](docs/PROJECT-REVIEW.md)
- [界面框架选型](docs/UI-FRAMEWORK-CHOICE.md)
- [文档索引](docs/README.md)
- [贡献指南](CONTRIBUTING.md)
- [Windows 桌面验收](docs/MANUAL_TEST.md)
- 规约与任务拆解：[`docs/SPEC-screen-manager.md`](docs/SPEC-screen-manager.md)

## 工作原理

- 界面：`iced 0.14`，使用 `tiny-skia` 渲染和画布缓存
- `EnumWindows` 枚举顶层窗口，过滤不可见/无标题/零尺寸
- `EnumDisplayMonitors` + `GetMonitorInfoW` 获取屏幕矩形/主屏/DPI
- `SetWindowPos` 以还原后的窗口尺寸移动窗口

## 代码结构

保持单个 Cargo 包和一个可执行文件。[入口](src/main.rs) 只分发命令行和图形界面。

| 职责 | 入口与边界 |
| --- | --- |
| CLI | [cli.rs](src/cli.rs) 解析命令并调用共享窗口操作，不启动 GUI |
| 共享数据与计算 | [model.rs](src/model.rs) 定义窗口和屏幕；[layout.rs](src/layout.rs) 负责坐标映射、滚动、绘制次序和命中；[search.rs](src/search.rs) 实现检索。均不调用 Win32 或依赖 iced |
| 应用状态 | [app/mod.rs](src/app/mod.rs) 定义状态、消息和启动订阅；[update.rs](src/app/update.rs) 分发消息；[commands.rs](src/app/commands.rs) 为侧栏、菜单和快捷键统一核实目标并执行命令；[hidden.rs](src/app/hidden.rs) 管理隐藏/恢复流程 |
| 视图与交互 | [view.rs](src/app/view.rs) 组合工具栏与侧栏；[list.rs](src/app/list.rs) 和 [canvas.rs](src/app/canvas.rs) 绘制列表和布局；[drag.rs](src/app/drag.rs) 处理拖动；[menu.rs](src/app/menu.rs)、[input.rs](src/app/input.rs) 和 [shortcuts.rs](src/app/shortcuts.rs) 分管菜单、事件路由和快捷键 |
| 窗口变化与预览 | [tracking.rs](src/app/tracking.rs) 观察并同步已有窗口；[preview.rs](src/app/preview.rs) 异步请求缩略图、缓存并拒绝过期结果。绘制代码不抓图 |
| Windows 平台层 | [win32.rs](src/win32.rs) 向 CLI 与 GUI 提供统一接口；[win32/](src/win32/) 内部分离原生绑定、屏幕和窗口枚举、窗口操作、管理器图标、GDI 抓图与 [隐藏/恢复原语](src/win32/hidden.rs)；[hidden.rs](src/hidden.rs) 保存可审计账本 |

## 说明

- 仅支持 Windows 10/11
- 管理员窗口、系统保护窗口可能无法控制
- 在列表或布局视图中右键单击窗口卡片，可移动到指定屏幕、居中、置顶或执行其他窗口操作。方向键和 Enter 可选择菜单项，Esc 可关闭菜单。
- 右键菜单标记打开时鼠标所在的屏幕。也可在管理器内按 Ctrl+Shift+M，将选中窗口带到鼠标所在屏幕。点击状态栏的「撤销上次移动」或在搜索框以外按 Ctrl+Z，可撤销一次移屏、居中或拖动。
- 缩略图通过 `PrintWindow` 抓取，GPU/UWP/管理员窗口可能返回空白并回退占位
