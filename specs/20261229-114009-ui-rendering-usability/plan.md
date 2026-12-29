# 设计与回退

用 iced_runtime 的 UserInterface 驱动完整控件树，复用项目测试窗和 tiny-skia 离屏渲染。用固定示例数据比较紧凑、中等和大尺寸、深浅主题、负坐标双屏、不同缩放、空列表和长列表。用独立 Windows 桌面核对专用 HWND 的真实位置与撤销结果。

对照 [iced-cube gallery](https://github.com/sam-ruff/iced-cube/tree/636d0d63a5b93ea86b3fef44bdcd6857368086ef) 中的 button、input、toolbar、dropdown_menu 示例与锁定源码，参考 PowerToys 的 FancyZonesPage.xaml 和 Windows Terminal 的 Actions.xaml，将高频操作放在稳定位置、操作详情放入可滚动侧栏，减少选择引发的位移。

iced-cube 0.0.28 使用 toolbar、input、button 和 switch。先接入顶部工具栏、搜索，再复用到设置、侧栏操作和批量确认。列表保留可滚动行与已挂载的滚动状态，用真实控件落点覆盖拖动期间的视口。布局保留 Canvas、命中次序和同一套 UIA 窗口节点。窄窗优先保障返回和取消按钮可见。

iced_tiny_skia 0.14.1 的 engine.rs 在绘制 quad 阴影时向 draw_pixmap 传递空掩码。局部重绘会重复混合脏区外阴影。列表使用边框表达选中，菜单打开时增加覆盖视口的未缓存透明几何图层，令合成器在悬停与关闭时重绘完整区域。用保留像素缓冲与从零绘制的帧做逐像素比较。

通过窗口当前的 monitor 解析目标，使用 Win32 rcWork 扣除任务栏和停靠边，再保留 8 px 边距。批量确认前核对当前屏幕和预览矩形。隐私预览复用与源图无关的磨砂纹理并继续停用抓取，置顶图钉与缩略图分层绘制。

回退时撤回本 PR 内的界面、控件特性、操作和对应测试。设置文件格式与基线兼容。

用同一套按下、拖动阈值和释放判定两次点击，复用 Win32 Activate 处理最小化。浮动提示用独立的无激活、可点击穿透的 Win32 工具窗，绑定当前 UI 线程计时器。提示不展示窗口标题。
