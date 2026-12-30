# 设计：事项 43 布局滚动条

## 方案

1. **共享几何（`src/layout.rs`）**：新增 `SCROLLBAR_WIDTH = 10.0`、`SCROLLBAR_RADIUS = 2.0`、`SCROLLBAR_MIN_THUMB = 30.0`，`LayoutScrollbar { track, thumb, max_scroll }` 与 `layout_scrollbar(width, height, scroll, max_scroll)`。轨道贴画布右缘 `width - 10..width`、高为画布高；内容高 `height + max_scroll`，滑块高 `(h*h/(h+max_scroll)).clamp(30.min(h), h)`，位置 `(h - thumb_h) * clamped/max`，与 `scrolled_layout` 的夹紧值一致。`LayoutScrollbar::hit` 判断轨道（半开区间与 iced `Rectangle::contains` 一致），`grab_at` 在滑块内按比例、空轨取 0.5，`scroll_offset(y, grab, current)` 用 `(y - thumb_h*grab)/(track_h - thumb_h)` 乘 `max_scroll` 并四舍五入夹紧到 `0…max`；`travel <= 0` 直接返回夹紧后的当前偏移，避免除零。
2. **主题色（`src/theme.rs`）**：新增 `ScrollbarState { Active, Hovered, Dragged }` 与 `scrollbar_colors(&iced::Theme, state)`，调用 `iced::widget::scrollable::default(theme, Status)` 的 `vertical_rail` 取轨道与滑块色（与侧栏 `scrollable` 同一来源）；移除 `ThemePalette::scroll_track/scroll_thumb` 及旧断言，更新调色测试为对照 iced 默认样式的三态与浅深差异。
3. **画布绘制与命中（`src/app/canvas.rs`）**：
   - `LayoutCanvas` 增加 `scale: display_scale`；`LayoutCanvasState` 增加 `scroll_drag: Option<ScrollDrag>`（`grab` 与视口/缩放/方向快照）与 `scroll_hover: bool`。
   - `Program::update` 开头按 `ScrollDrag` 快照是否仍匹配当前视图、尺寸、缩放、方向以及 `max_scroll > 0` 决定清理；`Unfocused` 同时清 `pressed` 与拖动；`LayoutResized` 分支清拖动；根据当前光标与共享轨道几何更新 `scroll_hover`，状态改变且本事件不发消息时返回 `canvas::Action::request_redraw()`。
   - 右键：先判轨道，命中则发布 `Menu(generation, Close)` 并捕获，阻断轨道下方卡片菜单；否则维持现有 `hit` 逻辑（`hit` 对轨道区域返回 `None`，使卡片命中不穿透）。
   - 左键：先判轨道且当前无卡片拖动；命中时按 `grab_at` 保存抓点比例（空轨为 0.5）、清 `pressed`、发布绝对 `Message::LayoutScrollTo(scroll_offset(...))` 并捕获；不发布 `DragStart`/`StripPress`。
   - `CursorMoved`：滚动条拖动优先，用 `cursor.position()` 的绝对坐标（可超出画布）计算目标并发布绝对滚动、捕获事件；否则保留卡片 `DragMove`。`ButtonReleased(Left)`：清滚动条拖动并请求重绘，不发布卡片释放/结束消息。
   - 滚轮：保留 `strip_at` 溢出条带优先（拖动条带期间沿用既有卡片拖动互斥），之后仍发相对 `LayoutScroll`。
   - `draw`：从 `scrolled_layout` 与 `layout_scrollbar` 取同一几何；按 `ScrollDrag` 有效性与 `cursor.position_in(bounds)` 命中轨道得到 Active/Hovered/Dragged；把该视觉状态加入 `CanvasKey` 触发缓存重建；卡片循环后用 `canvas::Path::rounded_rectangle(..., Radius::from(2.0))` 与 `theme::scrollbar_colors` 依次填充轨道和滑块。
4. **绝对滚动消息（`src/app/mod.rs`、`src/app/update.rs`）**：`Message` 增加 `LayoutScrollTo(i32)`；`update.rs:39–60` 的 `last_click` 失效列表与 `LayoutScroll` 一起包含它；在 `App` 上提取 `scroll_layout_to(offset)`，`LayoutScroll` 先 `saturating_add` 后与 `LayoutScrollTo` 一样经该函数夹紧到 `0..=layout_max_scroll()`，仅在变化时更新并 `menu.cancel()`（保持既有菜单代次失效语义）。

## 验证与回退

- 先写失败回归：`src/layout/tests.rs` 覆盖轨道几何、最小滑块、首/中/尾与越界指针、零行程、条带收起后溢出消失；`src/app/menu_tests/layout_menu.rs` 覆盖同批按移放（直接驱动 `LayoutCanvas` 收集消息后应用）、空轨对准并可继续拖、滑块抓点比例与拖出画布、条带收起/失焦/缩放/方向/视图清理、轨道下方卡片与右键阻断、滚动后旧菜单命令失效、`last_click` 失效与条带滚轮优先级保持。
- 合成渲染：在 `src/app/menu_tests/rendering.rs` 增加三态/浅深主题/窄窗/高 DPI 的 tiny-skia 像素断言与可在 `WM_UI_SHOTS` 下输出对照侧栏滚动条的夹具；另跑被忽略夹具测试并保存截图人工核对。真窗隔离测试按既有私有桌面流程运行并如实记录通过/失败/忽略数量。
- 执行 `cargo fmt --check`、`git diff --check`、`cargo test --locked`（隔离临时 `LOCALAPPDATA`/`APPDATA`）；最后 `git fetch origin main` 并普通 merge `origin/main`，在最新基线上复跑这些检查再推送。
- 改动集中在 `layout.rs`、`theme.rs`、`app/canvas.rs`、`app/update.rs`、`app/mod.rs`、`app/menu_tests/*`、`src/layout/tests.rs`，不含数据格式或持久化变更；按 docs/实现两个提交组织，可单独回退。
