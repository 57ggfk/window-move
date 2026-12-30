# 任务与验收记录

对应需求 `spec.md` 和设计 `plan.md` · 20261231-000102-vector-placeholder-icons

- [x] T01 [AC1–AC6] 核对基线源码、权威复核、样图与基线测试，并提交本 Spec/计划/变更碎片。
- [x] T02 [AC2, AC3, AC7] 先补布局/列表尺寸与摆放、透明边和 16/32px 源图标失败回归。
- [x] T03 [AC1–AC5] 实现主题矢量占位、矢量缺省图标、独立失败图标与自适应摆放。
- [x] T04 [AC4, AC6] 分离整帧/仅图标请求与缓存，保证缩放、紧凑和最小化刷新零抓图，保留条带/隐藏面板 22px 路径。
- [x] T05 [AC7] 完成合成渲染矩阵、布局/列表像素回归和隔离桌面真窗回归。
- [x] T06 [AC7] 执行格式、差异与锁定测试，记录真实通过/失败/忽略/未跑数量并更新验收证据。

## 基线记录

- 2026-12-30：工作树 HEAD `54c9c6b451acd0ee33cb40ebc185b1bd40f6b0e7`，`git fetch origin main` 后 `HEAD...origin/main` 为 `0 0`。
- 隔离 `LOCALAPPDATA`/`APPDATA` 下 `cargo test --locked`：269 通过、0 失败、66 忽略。
- 2026-12-31：推送前 `origin/main` 前进到 `7a364d0729fb584f09ae61f13c829ef64087516e`（PR #55），已普通合并并复跑验证。

## 验证证据

- `cargo fmt --check`：通过。
- `git diff --check`：通过。
- 合并后隔离 `LOCALAPPDATA`/`APPDATA` 下 `cargo test --locked`：293 通过、0 失败、69 忽略（共 362 测试）。
- 合成透明边与原生尺寸单测 `win32::capture::tests::synthetic_colored_icons_preserve_transparency_and_native_size`：通过；16/32px 合成 HICON 请求 16/32/64/128px 时保持透明角和半透明青边，输出不超过源尺寸。
- 合成占位像素单测 `app::preview::placeholder::placeholder_canvas_preserves_icon_transparency_and_vector_fallback`、`placeholder_colors_are_theme_derived_and_fallback_is_cached`：通过；覆盖浅深主题派生色、透明图标边、缓存矢量缺省图标和 16px 源在 2× 下不放大。
- 合成列表/布局回归 `list_placeholder_icons_are_centered_and_capped_for_rows_and_states`、`list_placeholder_themes_and_scale_keep_native_icon_size`、`list_placeholder_pins_stay_in_the_top_right_without_covering_icons`、`layout_placeholder_icons_adapt_to_card_size_and_pins_stay_clear`：通过；覆盖大/小/紧凑行、等待/失败/最小化、浅深主题、100–200%、图钉和布局三档卡片。
- 隔离私有桌面回归命令：`window_move-*.exe --ignored --test-threads=1 --nocapture desktop_ --skip desktop_move_to_cursor_uses_the_pointer_screen`。合并后结果 50 通过、0 失败、0 忽略、312 过滤；其中 `desktop_glass_and_compact_use_only_the_requested_source`、`desktop_scale_and_compact_refresh_only_icons_without_printing`、`desktop_window_icon_caps_synthetic_sources_and_keeps_transparency` 均通过。`desktop_move_to_cursor_uses_the_pointer_screen` 因会移动真实指针，按隔离约束未运行。
- 被忽略测试总数为 69：51 个 `desktop_` 测试中运行 50 个（1 个指针测试未跑），另单跑合成矩阵 `render_placeholder_icon_fixtures` 1 个通过；其余 17 个非桌面 ignored 测试（其它合成矩阵、托盘和网络）未运行，未计作通过。
- 合成占位矩阵 `render_placeholder_icon_fixtures`：1 通过、0 失败；在 `target/isolated-env/shots-placeholder/` 生成 49 张 PNG 及对应 49 个 RGBA 文件。已目视检查浅/深主题、列表大/小/紧凑、布局三档、150% 缩放及 zh-CN/zh-TW/en 窄窗代表图：列表图标居中限幅，布局小卡片居中、中/大卡片左上，图钉位于右上且不遮挡，深色主题无白底占位。

## 未验证项

- 未在物理高 DPI 显示器上对照真实“仅提供 16/32px 图标”的程序和真实高 DPI 大图程序；当前证据来自合成 ICO/HICON、合成渲染矩阵和隔离私有桌面夹具。
- 未改变或实测事项 50 的毛玻璃参数/缓存语义，也未改变事项 52 的 Z 序。
