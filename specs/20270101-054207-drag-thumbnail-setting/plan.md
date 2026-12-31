# 设计：布局跨屏拖动缩略图

对应需求 `spec.md` · 20270101-054207-drag-thumbnail-setting

## 交付边界

基线 `origin/main` 67945ed40be7db17609effdeae530b358d533275，分支 `57ggfk/drag-thumbnail-setting`，目标 `main`。依赖现有 #34 来源校验、#58 预览延迟刷新、#60 拖动合并与 #78 毛玻璃三档。

## 现状与选择

- 布局画布越过 4 逻辑像素阈值后投影有效点，每帧只提交一个任务。后台还原并读取尺寸，执行 SetWindowPos 并回读，界面在收到结果后同步卡片。旧回读较慢时卡片也会等。
- 正常与毛玻璃都走 tracking → PreviewCache::defer。来源含 PID、尺寸、状态、屏幕，跨屏失配会连同玻璃网格和请求一起删除。画布随后绘制占位，省去缩放和图像合成。拖动中已有抓取抑制，松手才请求目标刷新。
- 沿用现有 Rust、iced 和 Win32 机制。先用同一私有桌面、同尺寸 Explorer 与自建窗口测量，分别比较定位、界面反馈、重建与预览。直接试验 SWP_NOSIZE 对 Explorer 的 P95 无稳定收益。保留原有定位与回读，避免异步投递后读到旧位置。
- [PowerToys FancyZones 的 WindowDrag.cpp](https://github.com/microsoft/PowerToys/blob/69fb2991ac52391accfd63f68568be144a59319b/src/modules/fancyzones/FancyZonesLib/WindowDrag.cpp#L71-L130) 在 MoveSizeUpdate 按指针更新高亮，需要变化时重绘，MoveSizeEnd 再结算分区。这里借鉴按指针驱动视觉反馈的做法。布局视图要求实时移动真实窗口，继续使用 #60 的串行后台移动与末点回读。

## 增量设计

1. 在 settings、App 初始化和恢复默认路径接入 `show_cross_screen_drag_thumbnail`。默认 false 对应界面「隐藏」开关开启。复用布尔解析、原子保存、switch 与 UIA CheckBox。常驻提示独立于状态。仅此开关公开 TogglePattern，通过已有 NativeEvents 通道提交到界面线程。
2. 仅在布局普通拖动关闭开关且有可用帧时放宽来源中的屏幕匹配，保留身份、权限、代次、尺寸和状态校验。回读后刷新仍走原有调度。
3. 定位等待占主导。布局画布用待提交的最新有效点，或在途点和最后已知真实尺寸，在窗口列表副本中推算卡片位置。绘制和命中共用这个副本。沿用屏幕最大相交面积规则，画布缓存键包含拖动帧的可见性。最大化窗口先等还原后的真实尺寸。真实回读负责更新应用位置、撤销及抓取。取消、失败、拓扑变化丢弃推算位置。项目原则例外：无。

## 验证与回退

AC1–2 用三语控件事件、布局、外部 UIA 和临时配置重载验证。AC3 用跨屏、同屏、许可撤销、旧票据和 PrintWindow 计数验证。AC4 用专用桌面和临时配置隔离进程，比较相同输入下的画布提交与真实回读，另列物理鼠标和异 DPI 待验项。可独立回退画布优化，回退开关后旧版本忽略新键并沿用原来的失效策略。
