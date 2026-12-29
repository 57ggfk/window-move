# 设计与取舍

起始基线 main e381c960a5e5fa61b8413ede9f8161ad3c7efddd。紧凑图标 #31 合入后，工作分支 57ggfk/minimized-window-strip 快进到 536a3b989e8a7e35dad00298cc7fc69966382c91，PR 目标 main。沿用布局右键菜单、两视图直接移动、多选、UIA、隐私及界面可用性 Spec。

- [ManagedShell ApplicationWindow](https://github.com/cairoshell/ManagedShell/blob/43f98a84a8b3248f824bd79b3343a43625683afb/src/ManagedShell.WindowsTasks/ApplicationWindow.cs) 按 HWND 查询监视器、读取窗口图标并处理回退。采用每窗口身份和现有异步图标通道，适应同进程多窗，避免引入 Shell 任务栏依赖。
- [PowerToys FancyZones WindowUtils](https://github.com/microsoft/PowerToys/blob/21391bbc5b5ce7e3079e79dac94cf142beab46cd/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp) 通过 WINDOWPLACEMENT 修改还原位置并处理工作区坐标。这里按落点决定 showCmd，保留最小化时避免中途激活，写入后校验归属与状态。参见 [MonitorFromWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-monitorfromwindow) 和 [WINDOWPLACEMENT](https://learn.microsoft.com/windows/win32/api/winuser/ns-winuser-windowplacement)。

布局层共享栏几何、滚动和命中。画布沿用 normal/maximized 卡片和 iced-cube 菜单，应用层管理每屏偏移、悬停和拖动，空目标在屏幕底部临时覆盖。最小化源仅在松手时交由 Win32 操作层验证目标及屏幕快照、移动并记录原生撤销信息。缓存随状态及身份变更失效，预览路径与紧凑图标共用平台读取。

按 [紧凑图标与毛玻璃](../20261229-200259-preview-glass-compact/spec.md) 的约定，三种预览模式均可展示应用图标。预览来源按窗口决定，最小化项与紧凑列表使用同一个 Source::Icon、异步请求和缓存。按 HWND、PID 和来源淘汰旧请求，切换视图可保留匹配的图标。进入隐藏模式只留下图标。画布仍用原有图像绘制路径，栏使用 iced 叠层，和画布事件共享逻辑坐标与滚动偏移。

以几何和事件回归验证 AC1、AC2，隔离桌面自建窗口验证 AC3，合成多屏截图及边界测试验证 AC4。方向及工具栏测试在独立子进程验证偏好持久化。记录硬件限制和未测项。使用现有依赖，无新增持久化。回退时撤回此功能 PR。
