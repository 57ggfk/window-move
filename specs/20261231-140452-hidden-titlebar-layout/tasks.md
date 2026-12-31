# 任务及验证记录

- [x] T1　核对基线正常占位标题栏与事项 60 隐藏占位，提交需求、计划和变更说明。
- [x] T2　AC1–2　抽取共享标题栏/图标绘制并实现布局隐藏态标题栏内居中图标+标题。
- [x] T3　AC1–3　接入布局画布并为图钉预留标题空间，保持列表与其它视图不变。
- [x] T4　AC4–5　补布局/列表合成渲染与几何回归测试，保留正常/毛玻璃/紧凑行断言。
- [x] T5　AC5　隔离环境执行定向测试、`cargo fmt --check`、`git diff --check`。
- [x] T6　记录结果并提交实现、测试与验证记录。

## 实现记录

- `src/app/preview/placeholder.rs` 抽出 `draw_titlebar_strip` 与 `draw_icon_at` 共享 helper：正常占位 `draw_window_placeholder` 的绘制顺序、标题栏位置/高度/颜色与图标绘制保持不变，仅复用同一路径。
- 新增布局卡片隐藏入口 `draw_hidden_card_placeholder`：保留外框、主题表面与原位置原文高标题栏（与正常占位同一条 `titlebar_height` 与绘制路径），不画骨架条和状态文案；按原卡片分档的图标尺寸与水平 inset 放置图标，图标与标题都在标题栏条自身的垂直中心线上居中；小卡片图标按标题栏高度收敛；标题从图标右侧开始并按可用宽度省略，置顶卡片为图钉预留右上角空间。
- `src/app/canvas.rs` 布局完全隐藏卡片改走 `draw_hidden_card_placeholder` 并传入置顶图钉预留宽度；`src/app/list.rs` 与 `PlaceholderCanvas` 未改，列表隐藏缩略图继续在图标区域整体居中，正常/毛玻璃/紧凑/最小化路径未改。
- 新增回归：`hidden_card_geometry_centers_icon_and_title_inside_titlebar`（小/中/大卡片几何、标题栏内居中、图钉预留、原生 16px@2x 图标）、`hidden_card_renders_icon_and_title_centered_inside_titlebar`（深浅色合成像素、标题栏底色、内容区留空、矢量回退）、`hidden_layout_cards_place_icon_and_title_centered_inside_the_titlebar`（布局画布整卡渲染、100%/150%、深浅色、置顶图钉不遮挡）。

## 验证记录

- 起点提交 `200fb4f`（文档与变更说明），实现/测试提交 `e636e66`。
- 在隔离临时 `LOCALAPPDATA`/`APPDATA`（`target/test-env/local`、`target/test-env/appdata`）下运行直接相关定向测试：`app::preview::` 26 通过、0 失败；`placeholder` 14 通过、0 失败、1 忽略；`hidden_` 28 通过、0 失败、9 忽略（忽略项均为需要私有桌面的 `desktop_*` 用例）；`compact_rows` 4 通过、0 失败；`non_compact_rows` 1 通过、0 失败；`partial_redraw_preserves_untouched_pixels`、`hidden_title_changes_layout_canvas_cache_key`、`privacy_and_icon_choices_have_three_translations`、`glass_and_icons_never_display_mismatched_or_late_frames` 各 1 通过、0 失败。
- 正常卡片回归：`layout_placeholder_icons_adapt_to_card_size_and_pins_stay_clear`、`list_placeholder_*`、`non_compact_rows_keep_placeholders_and_captured_thumbnails`、`compact_rows_render_only_icons_across_states_themes_and_scales`、`hidden_previews_render_title_while_failures_keep_status_in_both_views` 均通过；`draw_window_placeholder` 仅抽取共享 helper，绘制输出未变。
- `cargo fmt --check` 通过；`git diff --check` 通过；`cargo check --locked --bin window-move` 完成（仅有基线既存的 `placeholder_colors` 测试用导出与 `DesktopSnapshot::observe` 两个未使用 warning，与本项无关）。
- 按提速要求未执行全量 `cargo test`、未运行需要私有桌面的 ignored 桌面矩阵；物理高 DPI、多屏、真实窗口图标与标题的实机目视保留为未验证项。列表隐藏缩略图行为保持不变，由既有与本次定向回归覆盖。
