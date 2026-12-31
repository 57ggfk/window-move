# 事项 55 · 紧凑列表行仅绘制应用图标

对应事项 55。核对基线为 `ff96ed5dd41e3d14afc57eec45225e9f7d2d9734`，工作树 `57ggfk/compact-icon-only` 与当前 `origin/main` 一致，基线工作树干净。

## 已核实事实

- `src/app/list.rs` 的 `window_card` 使用固定缩略图槽位：大行 120×68、小行 80×46、紧凑行 32×32；卡片内边距 8px，信息区最小高度 54px，因此当前行高为大行 84px、小/紧凑行 70px。
- 紧凑模式在 `App::preview_source` 中优先返回 `Source::Icon`，因此只请求应用图标，不调用 `PrintWindow`；最小化窗口也通过 `Source::for_window` 使用同一图标来源。
- `Source::picture` 对 `Source::Icon` 返回 `Picture::Placeholder { icon }`。`src/app/list.rs` 随后用 `PlaceholderCanvas` 绘制事项 48 的完整窗口轮廓占位（边框、标题栏、内容区和骨架条），再叠加应用图标或矢量通用窗图标。
- 事项 48 的 `draw_window_placeholder` 已负责主题色占位、透明图标拟合、按 `display_scale` 限制低分辨率源图标放大，以及缺图标时的缓存矢量通用窗图标；该能力应复用而不是复制。
- 最小化条带 `src/app/strip.rs` 与隐藏面板 `src/app/view.rs` 使用独立的 22px 图标槽位；隐私模式 `PrivacyMode::{Normal, Glass, Hidden}` 只影响列表/布局预览来源与占位策略，不改变紧凑模式仅请求图标的约定。

## 设计决定

### 只绘制图标的画布

- 从 `draw_window_placeholder` 提取共享的图标绘制步骤 `draw_app_icon`，继续使用现有 `icon_bounds`、透明图标拟合、`display_scale` 原生尺寸上限和缓存矢量通用窗图标。
- 新增 `IconCanvas`：透明背景，只调用 `draw_app_icon`，不绘制边框、标题栏、内容区或骨架条。
- `window_card` 在 `ThumbnailMode::Compact` 时始终使用 `IconCanvas`，无论当前是等待、缺图标、失败、最小化、完全隐藏、正常还是毛玻璃状态；紧凑分支不读取或绘制预览帧的 `list`/`layout` 缩略图。
- 非紧凑行继续走现有 `Source::picture` 与 `PlaceholderCanvas`/`image` 路径，不改变等待、失败、最小化、隐藏占位或成功缩略图。

### 保持不变的行为

- 不修改 `ThumbnailMode`、`thumb_size`、卡片内边距、信息区布局、行高、选中边框、图钉、拖放或快捷键。
- 不修改预览请求调度、图标提取、缓存、隐私模式、隐藏账本、最小化条带、隐藏面板、布局视图、三语文案或设置项。
- 不使用窗口类名特判，不引入整表抓图，不新增依赖。

## 非目标

- 不改事项 48 的非紧凑占位设计、图钉位置或布局卡片图标分档。
- 不改事项 50 的毛玻璃参数/缓存语义。
- 不改事项 52 的 Z 序和绘制顺序。

## 验收条件

- AC1：紧凑行在等待、缺图标、图标失败、有图标、最小化、完全隐藏、正常和毛玻璃状态下只绘制应用图标或已有矢量通用窗图标，不出现窗口轮廓占位或缩略图。
- AC2：非紧凑大/小行保持既有占位和成功缩略图行为；大/小行行高与紧凑行行高不变（84px / 70px / 70px）。
- AC3：紧凑行保留选中、右键菜单、点击和滚动拖放命中区域；置顶图钉仍位于右上角。
- AC4：最小化条带、隐藏面板、隐私模式、100–200% 显示比例和三语文案不受影响。
- AC5：合成渲染与交互回归覆盖紧凑/非紧凑、深浅色、100–200%、三语、缺图标/等待/失败/最小化/隐藏/隐私；`cargo fmt --check`、`git diff --check` 与隔离 `LOCALAPPDATA`/`APPDATA` 下的 `cargo test --locked` 真实记录结果。

## 验证与未验证项

- 以合成像素、布局树和事件回归验证，不触碰真实用户窗口、设置或桌面。
- 物理高 DPI 显示器、真实混合 DPI 与真人指针拖放不在本次自动验证范围内；若未执行将单列。
