# 设计与验证

20261231-194037-fullscreen-window-previews · 基线 main ad794190e8e278bbf6c1226e41012beaf6bda3bc · 分支 57ggfk/fullscreen-capture · 目标 main

## 定位

列表和布局共用 `request_previews_with`。普通预览及毛玻璃网格都经 `print_surface`，向目标请求 `PrintWindow(PW_RENDERFULLCONTENT)`，按目标 DPI 和 DWM 框裁取离屏 DIB。这里的 StretchBlt 只负责缩放。成功返回也可能得到目标最后一次绘制的旧帧。参见 [PrintWindow](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-printwindow)。

[Chromium 的原生遮挡检测](https://github.com/chromium/chromium/blob/e2762c8124ddde6653a2406c37184bb0f69582a7/docs/windows_native_window_occlusion_tracking.md)会在完全遮挡时暂停渲染。控制实验中，保持相同窗口边界和抓取参数，只在测试浏览器关闭 CalculateNativeWinOcclusion 即恢复画面。对管理器做短时样式实验也能让页面恢复更新。参见[遮挡条件](https://github.com/chromium/chromium/blob/e2762c8124ddde6653a2406c37184bb0f69582a7/ui/gfx/win/hwnd_util.cc#L157-L173)和[状态变化监听](https://github.com/chromium/chromium/blob/e2762c8124ddde6653a2406c37184bb0f69582a7/ui/aura/native_window_occlusion_tracker_win.cc#L646-L652)。

## 取舍与实现

[OBS 窗口采集](https://github.com/obsproject/obs-studio/blob/e34d7ce628c70bb3bb57565559fa19525d0b691d/plugins/win-capture/window-capture.c#L112-L165)按窗口类选择 WGC。这里借鉴窗口类识别，覆盖 Chromium 顶层窗和嵌入式子窗。WGC 需要维护帧池及 GPU 回读，[DWM 缩略图](https://learn.microsoft.com/windows/win32/dwm/thumbnail-ovw)直接绘制到目标窗口，现有毛玻璃需要内存像素。更换读取接口仍依赖应用提交新帧。采用现有 Win32 绑定，保留同一套抓取与保护检查。

- 只为与管理器相交且需抓取内容的 Chromium 窗口准备渲染时间。Win32 层复核管理器归属，临时添加 `WS_EX_TRANSPARENT` 并通知本窗状态变化。拒绝分层管理器，避免[分层窗口的鼠标穿透](https://learn.microsoft.com/windows/win32/winmsg/window-features)。目标窗口不参与样式修改。
- 复用桌面观察器的预览检查，在等待期间保留带取消凭据的任务。就绪后交给原工作线程，随后只还原本次添加的样式位。清空、切换到图标或隐藏时释放。原生窗和样式设置失败走原路径。短暂恢复页面渲染可能触发页面可见性事件，采用批次共享来限制持续时间。
- 受 Chromium 具体版本、其它遮挡窗口和页面渲染速度限制。项目原则无例外，无新依赖或数据迁移。

## 验证与回退

用四象限动态页面及 Windows 字符映射表对比正常与毛玻璃结果，检查命中、窗口边界及 Z 序（AC1、AC2）。用隔离桌面夹具测试队列、样式恢复与取消，用现有隐私、缓存及黑色内容测试覆盖 AC3。出现命中异常、重复抓取或错窗时整体回退此次修改。
