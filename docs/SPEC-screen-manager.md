# 屏幕布局管理器 · 规约与任务拆解

> 本文保留原型阶段的任务拆解。当前产品使用 Rust、iced 和 Win32，列表固定按屏幕分组，布局提供自动和竖屏两种排列，已实现整窗缩略图。Web 仅用于早期交互验证。实际交付范围与待办见[项目结构复盘](PROJECT-REVIEW.md)。

## 1. 目标

做一个 Windows 10/11 的**屏幕布局管理器**（独立工具），核心能力：
- 枚举物理屏幕（分辨率、缩放、主屏、相对坐标）
- 枚举可见顶层窗口（程序名、标题、图标、当前屏幕、真实矩形、状态）
- 拖拽窗口到任意屏幕/位置（SetWindowPos，跨屏）
- 窗口操作：最大化/还原/最小化、置顶、关闭
- 列表视图（分组/不分组、大/小/紧凑缩略图、关键字检索）
- 布局视图（按虚拟桌面坐标的真实尺寸排布，响应式横/竖排列）
- 右键菜单：移动到屏幕、最大化/还原/最小化、居中
- 原生 Windows 虚拟桌面作为**未来扩展点**（trait seam），本期不实现

## 2. 非目标（本期不做）
- 原生虚拟桌面枚举/切换
- 真实窗口缩略图渲染（Web 原型用占位；原生端可先不做截图）
- 布局持久化保存/恢复（留接口）
- macOS/Linux

## 3. 术语
- **屏幕**：物理显示器（EnumDisplayMonitors）
- **窗口**：顶层可见窗口（EnumWindows + 过滤）
- **虚拟桌面**：Windows 原生概念，仅作为 seam 预留

## 4. 架构
- 原生端：Rust + 手写 Win32（零依赖优先），提供
  - `enumerate_screens()`、`enumerate_windows()`
  - `move_window`、`show_window`、`set_foreground`
  - 可选本地 HTTP JSON 端点（/screens /windows /thumb）供 Web 原型接真实数据
- Web 原型：`web/index.html` 单页，纯前端，演示交互与数据模型
- 测试：`cargo test` 单元 + Win32 契约烟测；Web 用 `node --check` + HTTP 200 烟测

## 5. 迭代里程碑（增量）
- **M0 空壳**：可运行的 `gui` 入口 + 窗口注册，编译通过，界面为空
- **M1 枚举**：真实枚举屏幕与窗口，绘制屏幕矩形 + 窗口卡片（列表/布局两视图雏形）
- **M2 移动**：拖拽到屏幕 → SetWindowPos 真实移动；右键菜单移动到屏幕
- **M3 操作**：最大化/还原/最小化/置顶/关闭；选中高亮
- **M4 列表视图**：分组/不分组、大/小/紧凑缩略图、关键字检索、响应式
- **M5 布局视图完善**：真实尺寸比例、响应式横/竖排列、检索弱化+置顶
- **M6 本地数据服务**（可选）：HTTP JSON 让 Web 接真实枚举数据
- **M7 收尾**：README、.gitignore、构建脚本、自动测试、清理

## 6. 任务拆解（细粒度，可并行/串行）

### M0 空壳
1. 新增 `gui()` 入口：无参数/`gui` 时启动 Win32 窗口
2. 定义 APP 状态结构（screens/windows/selected/dragging）
3. 注册窗口类、创建主窗口、消息循环（空实现）
4. 验证：`cargo build --release` 通过；启动 GUI 不崩溃

### M1 枚举与绘制
5. `enumerate_screens()`：EnumDisplayMonitors + GetMonitorInfoW，输出屏幕矩形/主屏/DPI
6. `enumerate_windows()`：EnumWindows + IsWindowVisible + GetWindowTextW + GetWindowRect，过滤自身/零尺寸
7. 绘制屏幕矩形（按虚拟桌面坐标缩放）+ 标签（屏幕 N · 分辨率 · 缩放）
8. 绘制窗口卡片（标题 + 程序名 + 屏幕），列表视图与布局视图雏形
9. 验证：枚举到本机真实屏幕/窗口；两视图可切换

### M2 移动
10. 拖拽命中检测：鼠标按下选中卡片，移动更新位置
11. 释放时映射画布坐标 → 虚拟屏幕坐标，判定目标屏幕
12. `SetWindowPos` 移动真实窗口（SWP_NOSIZE|NOZORDER|NOACTIVATE）
13. 右键菜单：移动到屏幕 N（TrackPopupMenu 或自绘）
14. 验证：真实窗口跨屏移动（GetWindowRect 前后对比）

### M3 窗口操作
15. 选中高亮 + 侧栏信息（程序名/标题/屏幕/尺寸/状态）
16. 最大化/还原/最小化（ShowWindow SW_MAXIMIZE/RESTORE/MINIMIZE）
17. 置顶/取消置顶（SetWindowPos HWND_TOPMOST/NORMAL）
18. 关闭（WM_CLOSE）
19. 验证：选中窗口真实状态变化

### M4 列表视图
20. 列表视图容器 + 分组/不分组切换
21. 大/小/紧凑缩略图尺寸切换（小缩略图左图右说明）
22. 关键字检索（程序名/标题/句柄/屏幕名），实时过滤
23. 响应式：窄屏堆叠
24. 验证：切换/检索即时刷新

### M5 布局视图完善
25. 真实尺寸比例绘制（卡片宽高=真实窗口比例）
26. 响应式横/竖排列（自动/横向/竖屏）
27. 检索：匹配窗口临时置顶，不匹配整体弱化但可操作
28. 验证：竖屏多屏纵向堆叠可读

### M6 本地数据服务（可选）
29. HTTP JSON：/screens、/windows、状态查询
30. Web 原型接真实数据（可选：/thumb 截图占位）
31. 验证：Web 页面显示真实枚举数据

### M7 收尾
32. README：构建/运行/功能/限制/术语
33. .gitignore（target/）、构建脚本
34. 自动测试：`cargo test`、GUI 烟测脚本
35. 清理：警告、临时文件

## 7. 验收标准
- 每个里程碑有可运行产物 + 明确验证命令
- 移动真实窗口用 GetWindowRect 验证坐标变化
- 窗口操作用真实状态验证
- Web 原型 `node --check` + HTTP 200
- 不引入不必要依赖；Win32 手写优先
