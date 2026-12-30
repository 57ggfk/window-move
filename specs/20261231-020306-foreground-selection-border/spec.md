# 事项 51 · 布局视图选中窗口为前台时显示完整边框

对应 GitHub #49，采用用户确认的方案 A：严格按真实系统前台判断，只有主选中目标窗口实际为系统前台、可见且非最小化时显示完整蓝框；管理器自身取得焦点时不沿用旧外部前台。

## 已核实的起点

- 2026-12-31 启动时 `git fetch origin main` 后，工作树 HEAD 与 `origin/main` 均为 `b6d9176ab5607af55ef31bba709f4908a633cc6c`（事项 52，`#57`）。本 Spec 的行号均以该提交为准。
- `src/layout.rs:210–219 layout_draw_order` 按系统前到后顺序过滤最小化窗口后反转成绘制顺序；`src/layout.rs:337–352 hit_test` 逆序命中。`src/app/canvas.rs:534–550` 对每张卡片先提交卡片层，再提交本卡边框层；选中框因此仍可能被后续卡片层遮挡。
- `src/app/canvas.rs:110–133 layout_view` 在已有裁剪 `stack!` 中依次放置输入画布、最小化条带和菜单；`LayoutCanvas` 是单一输入 Widget，`src/app/canvas.rs:258–266` 将 `layers()` 返回的每个 `Geometry` 作为独立渲染层提交。`src/app/canvas.rs:654–675 CanvasKey/CardKey` 缓存屏幕、卡片几何、选择和预览版本；`src/app/canvas.rs:747–775 hit` 不依赖描边层。
- `Cargo.toml:11,30–31` 与 `Cargo.lock:1046,1086` 锁定 Tiny Skia 0.14.1 / iced_widget 0.14.2。依赖源码 `iced_tiny_skia-0.14.1/src/geometry.rs:293–300` 将图元与图像分存；`src/lib.rs:131–180,328–361` 在同一层先画 primitives，再画 images。因此“先调用 `stroke_rectangle`、再调用 `draw_image`”仍会被同层图片覆盖，必须把前景完整框放入卡片之后的独立层。
- `src/win32/single_instance.rs:450–458` 已有 `is_foreground(hwnd)` 与 `foreground_window_target()`，后者返回包含 PID 的 `WindowTarget`。`src/app/tracking.rs:70–145 WatchDesktop` 每 150 ms 采样屏幕、窗口 placement 与系统 Z 序；`:218–245 desktop_changed` 只处理 placement/换序；`:247–290 refresh` 会重建并重抓。当前没有独立前台状态或消息。
- `src/app/commands.rs:219–250 activate_card` 在激活后已读取真实放置与 `is_foreground`；`:252–266 perform_action` 也同步 Z 序。`src/app/update.rs:117–127` 的 `Focus/Blur` 只更新 `blurred`/菜单状态，尚无前台校正入口。

## 行为约束

1. **真实前台身份**：`App` 保存 `foreground: Option<WindowTarget>`，值来自真实系统前台，包含 HWND 与 PID。管理器自身、其他窗口、最小化或不可见窗口均不能使主选中卡片满足条件；置顶标志不替代真实前台。
2. **独立采样**：`DesktopSnapshot` 保存前台身份；watcher 每轮独立采样。即使窗口顺序和 placement 未变化，前台变化也必须产生 `Message::ForegroundChanged` 并触发重绘；`DesktopBaseline` 携带当前前台。前台变化只更新该状态，不调用 `refresh`、不清空预览、不触发抓图。
3. **即时校正**：管理器收到 `Focus`/`Blur` 时同步真实前台；双击激活和菜单状态操作完成后同步真实前台，避免等待下一次 150 ms 轮询。
4. **完整描边层**：仅当存在主选中、非批量选择、所选窗口可见且非最小化、`selected.target() == foreground` 时，在所有卡片层之后、滚动条与最小化条带/菜单之前提交一个无输入的前景描边层。普通选择与批量选择继续沿各自卡片层绘制；拖动框优先（拖动中的选中前台卡片使用 `drag_border` 2.5）；贴边沿用 `src/layout.rs:128–147 layout_card_stroke` 的内描规则。
5. **渲染与缓存**：前景状态进入 `CanvasKey`；前台、选择、几何变化都能使描边层刷新。描边层只画边框，不改 `hit_test`、菜单目标或拖动手柄。不得修改事项 52 的真实 Z 序、搜索淡化和纯换序不重抓逻辑，除非为接入此独立层所必需。
6. **边界**：若实现需要改动基础合成/渲染层而非在现有分层能力上增加独立层，停止并报告协调器转 Astra。

## 实现落点（合并事项 50 后）

- `src/win32/single_instance.rs:450–461`：`is_foreground` 保持“非最小化且 `GetForegroundWindow() == hwnd`”；`foreground_window_target` 复用该检查并补 `IsWindowVisible`，返回含 PID 的 `Option<WindowTarget>`。
- `src/app/mod.rs:197,210`：新增 `Message::ForegroundChanged(Option<WindowTarget>)` 与 `App.foreground`。
- `src/app/tracking.rs:43–81,142–183`：`DesktopSnapshot::observe_with_foreground` 独立比较前台；`WatchDesktop::run` 在顺序/位置不变时也发送轻量 `ForegroundChanged`，基线/窗口列表消息已携带前台时不重复发送；`:202,226–228,366` 在基线、`sync_foreground` 与 `refresh` 同步真实前台。
- `src/app/update.rs:117–130,562`：`Focus`/`Blur` 立即同步真实前台；`ForegroundChanged` 只更新状态，不触发刷新或抓图。
- `src/app/commands.rs:227,255`：`activate_card` 与 `perform_action` 完成后同步真实前台。
- `src/app/canvas.rs:143,168,553–563,703,773,778–797`：`LayoutCanvas`/`CanvasKey` 携带前台；`foreground_card` 仅允许主选中、单选、非最小化、`WindowTarget`（HWND+PID）等于前台；独立层在所有卡片层之后、滚动条/最小化条带/菜单之前提交，复用 `paint_card_stroke` 内描；拖动时沿用 `drag_border` 2.5，拖动其他卡片时让拖动框优先。

## 验收

- 使用真实 Tiny Skia 渲染两张相交实色图片，逐边检查前景选中卡片的完整边框连续性、交叠内部颜色和命中仍为前窗；覆盖深/浅色与多个缩放比例。
- 覆盖前台单独切换、同句柄换 PID、多选、搜索、置顶、管理器前台、拖动优先级、裁剪和最小化条带；验证前台消息不改变预览代次/抓图计数。
- 运行 `cargo fmt --check`、`git diff --check`、`cargo test --locked`；单独运行受忽略的隔离桌面测试并报告真实通过/失败/未跑数量。测试和子进程使用隔离临时 `LOCALAPPDATA`/`APPDATA`，不得操作真实用户窗口、设置或桌面。
- 实机核对单击选择、双击成功/被拒、Alt+Tab、管理器置顶；无法实测的项目明确列为未验证。
