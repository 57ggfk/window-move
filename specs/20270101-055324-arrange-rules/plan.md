# 设计 · 20270101-055324-arrange-rules

## 交付边界

基于 origin/main 67945ed40be7db17609effdeae530b358d533275，在 57ggfk/arrange-rules 交付，目标 main。继承 #24、#38、#57、#66、#68 的模板、预览、Z 序与撤销入口。无新增依赖或项目原则例外。

## 实现

1. 在同一隔离夹具上经 App 消息运行基线，记录五种模式的名单、矩形、状态、Z 序和撤销。先写会失败的行为断言，替换 #66 明确允许越界的测试。
2. 预览与确认共享同一几何函数。以 HWND 和 PID 绑定目标，层叠复用 layout_front_to_back 与 window_z_order。按前到后分配递减偏移；按目标 DPI 计算标题栏步距，优先保留尺寸，容不下时收紧。网格按最大下限预留行列空间，按上限截断。过密网格按相邻两条较小尺寸的一半以下分摊重叠，保留格心，单向平铺必要时将相似约束放在一起，仍放不下时报告空间不足。
3. Win32 层读取还原尺寸、样式及带超时的 [WM_GETMINMAXINFO](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-getminmaxinfo)。[PowerToys FancyZones 主线 WindowUtils.cpp](https://github.com/microsoft/PowerToys/blob/main/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp#L213-L272) 区分移动与分区，清除恢复到最大化标志，跨 DPI 再设置位置。此处沿用同步回读和整组快照，只在确认后无激活还原最大化和最小化窗，还原、撤销导致前移时按可见相邻窗口的 HWND 与 PID 校正，跳过随所有者一起移动的隐藏附属窗口，再以 NOZORDER 和 NOACTIVATE 定位，等尺寸使用 NOSIZE。回读失败停止，保留已尝试项的撤销。
4. 预览中两个复选框默认关闭，沿用设置读改写和恢复默认，Tab 焦点与隐藏面板共用遍历，提供三语 UIA CheckBox。选项与确认按钮位置固定，人数不足时可重新打开开关。保持范围、选中窗口和目标屏；确认重新核对资格、顺序、尺寸和显示器。单窗模板仍由 plan_single 负责。

## 验收与回退

AC1/2 以合成多屏、跟踪尺寸、相反的选中顺序和私有桌面窗口检查边界与遮挡。AC3/4 检查预览切换、保存重载、UIA、失效、还原与撤销，连同既有批量和模板回归。AC5/6 用真实资源管理器、记事本和自建窗取证，记录单窗七种模板与快速排列的差异。在 target/arrange-rules-evidence/REPORT.md 记录环境和未验项。回退按实现、文档的逆序撤回本单元；旧版设置解析器跳过新增键。
