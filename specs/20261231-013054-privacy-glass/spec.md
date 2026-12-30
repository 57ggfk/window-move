# 事项 50 · 毛玻璃预览与拖动连续性

依据为 GitHub #48、Astra 复核报告第 50 节和起始提交 69d914b（#56）。协调器确认先在此基线上开发，交付前合入包含事项 52 的 main 并回归。以下行号指起始提交。

## 现状

- src/win32/capture.rs 的 Surface::glass（134–167）借用临时 DIB，长边至多 16 格、σ 1.45、放大至 256、颗粒 ±3、alpha 194。capture_window（201–227）在 PrintWindow 前后调用 may_capture 并对比 Frame。BI_RGB 第四字节为保留位。src/win32/windows.rs:14–34 的 is_managed 检查可见性、PID 和最新标题规则。
- src/app/preview.rs 的 Source::picture 和 Preview::capture 回落到 private_preview 固定渐变，request_previews_with 跳过 Hidden。事项 48 已在 src/app/list.rs:98–140、src/app/canvas.rs:520 和 preview/placeholder.rs 的 draw_window_placeholder 提供矢量占位、应用图标和通用窗。
- src/app/preview.rs 的 PreviewSource::Frame 使用 PID、尺寸、状态、屏幕，HWND 为缓存键。request_previews_with 先去重，再无条件撤掉新请求的 Glass 帧。PreviewCache::accept 按每窗的 generation 与 source 验收。src/app/update.rs:134–137 主动刷新清空所有帧。src/app/tracking.rs:202–240 的 sync_window 对外部平移立即请求，对拖动窗口跳过，src/app/drag.rs 的 drag_end 再按目标请求。等待期间的占位往返和采集中移动导致 Frame 不同均可见于这些路径。

## 验收条件

- AC1　毛玻璃在后台先聚合、模糊再交付。两视图能区分大色区和界面轮廓，高对比中英文、数字、大标题在测试尺寸不可辨。小窗保留最低聚合尺度。纯黑、低方差、保留字节为零均可采集。验收比较同一组合成夹具，记录读图与像素结果。
- AC2　完全隐藏停抓，失败和隐藏共用事项 48 的主题矢量窗和独立应用图标，显示简中、繁中、英文状态，保留列表元数据、图钉与隐藏面板掩码。紧凑行、最小化窗保持图标路径。src/settings.rs:225–257 的旧配置默认完全隐藏，src/cli.rs:136–159 继续按设置限制采集。
- AC3　仅相同 HWND/PID、Glass 来源、尺寸、状态和屏幕相容且仍获许可时，允许在移动和等待替换期间短暂显示上次脱敏帧。交付前复核。权限未知、保护、忽略、目标失效、切换来源或退托盘时及时撤帧并使旧票据失效。拒采在等待前撤掉内容。新抓取失败显示占位。
- AC4　同屏纯平移合并。内部实时拖动冻结本窗抓取，松手请求一次。外部连续变化稳定后仅抓一次最新位置。其他窗口请求和纯换序独立。跨屏、尺寸和状态不相容时优先撤帧。范围限预览，不调整窗口移动、真实 Z 序和事项 48 图标绘制策略。
- AC5　回归每窗代次、迟到、拒采与中途权限变化、快速切换、主动刷新、内外拖、深浅色和三语。保留 src/app/menu_tests/rendering/previews.rs 的双窗 PrintWindow 计数 2/0/2/0。隔离桌面按帧核对占位切换与抓取次数，物理高 DPI 和人工盲读独立记录。
