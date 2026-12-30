# 设计与验证

20261229-201224-fluent-preview-bounds · 从 main e381c960a5e5fa61b8413ede9f8161ad3c7efddd 分出 57ggfk/fluent-preview-bounds，目标 main。集成验证基线为包含 #31 的 536a3b989e8a7e35dad00298cc7fc69966382c91。

## 取舍

- [GetWindowRect](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-getwindowrect) 可能含不可见调整区且受 DPI 虚拟化影响。[DWM 属性](https://learn.microsoft.com/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute) 给出物理屏幕可见框和 cloak 状态。[PowerToys FancyZones](https://github.com/microsoft/PowerToys/blob/2497df127931d6b9a668f0107304669b0e257580/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp#L373-L393) 用左、右、底差值补偿窗口定位。这里按四边计算取样范围，移动和命中继续使用原始外框。[线程 DPI 上下文](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setthreaddpiawarenesscontext) 仅在采集期间临时切换。旧系统缺少此导出、切换失败或可见框无效时回退到整窗。
- [OBS WinRT](https://github.com/obsproject/obs-studio/blob/1aa92f2402ef4ef79c867e412a57ddc2f344e276/libobs-winrt/winrt-capture.cpp#L59-L89) 复核最小化状态并按 DWM 框换算客户区。这里 [PrintWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-printwindow) 请求整窗，标题栏也要保留。采集放在原有异步路径，缩放前限定源矩形，检查采集前后尺寸；32 位 GDI 位图的保留字节不能作为通用透明掩码。
- [OBS 枚举](https://github.com/obsproject/obs-studio/blob/1aa92f2402ef4ef79c867e412a57ddc2f344e276/libobs/util/windows/window-helpers.c#L285-L360) 在排除最小化窗口的模式下检查 cloak，并能查找 UWP 子窗。这里最小化窗口仍可管理，操作针对真实顶层 HWND 和 PID。保留独立窗口与可见弹窗。通过自建窗口验证后再决定过滤条件。
- 枚举仅排除确认被 DWM 隐藏的非最小化表面。跟踪器比较 HWND 和 PID，预览还比较状态、尺寸和所在屏幕，屏幕配置变化清空缓存。保留 #31 的取消、隐私、排除和显示保护检查。毛玻璃对 DIB 的可见区借用视图降采样；正常与毛玻璃均接受纯黑内容。列表按屏分组，布局按绘制顺序每窗一张卡，命中按同一顺序反查。项目原则无例外，无新增依赖。

## 验证与回退

AC1、AC2 在私有桌面上记录自建窗口的原始和可见框、像素与计数。AC3 用状态测试和真实窗口交互测试验证目标、刷新与失败。AC4 在 tasks.md 记录结果；失败时整体回退本次提交，无数据迁移。
