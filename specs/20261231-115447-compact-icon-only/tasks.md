# 任务与验收记录

对应需求 `spec.md` 和设计 `plan.md` · 20261231-115447-compact-icon-only

- [x] T01 [AC1–AC5] 核对基线、列表行高、事项 48 占位与隐藏/最小化/隐私路径，提交 Spec/plan/tasks 和双语变更碎片。
- [x] T02 [AC1, AC2, AC4, AC5] 先补紧凑行仅图标、非紧凑不变、深浅色、100–200%、三语和状态矩阵的合成渲染失败回归。
- [x] T03 [AC2, AC3] 补行高与点击命中、最小化条带和隐藏面板不变回归。
- [x] T04 [AC1–AC4] 提取共享图标绘制并接入 `IconCanvas`，保持非紧凑路径和既有请求/隐私语义。
- [x] T05 [AC5] 运行格式、差异、锁定测试与合成矩阵，记录真实通过/失败/忽略/未跑数量。
- [x] T06 [AC5] 更新验证证据，提交代码并普通推送 `origin`。

## 验证记录

- 红测：实现前 `cargo test --locked compact_rows_render_only_icons_across_states_themes_and_scales -- --nocapture` 失败，紧凑行在等待状态绘出事项 48 占位底色（`compact row painted a window placeholder`）。
- 绿测（隔离 `LOCALAPPDATA`/`APPDATA`，仅定向相关用例）：`compact_rows_render_only_icons_across_states_themes_and_scales`、`icon_canvas_is_transparent_and_reuses_native_icon_fitting`、`compact_rows_keep_three_language_rendering_and_icon_only_layout`、`compact_mode_does_not_change_minimized_strip_or_hidden_panel`、`compact_rows_keep_row_height_and_click_targets`、`non_compact_rows_keep_placeholders_and_captured_thumbnails`、`list_placeholder` 3 项、`picture_selection_separates_waiting_failure_icons_and_private_frames`、`long_list_keeps_scroll_offset_during_drag_and_filters_after_scrolling`、`hidden_and_failed_previews_render_localized_status_in_both_views`、`privacy_and_pin_change_the_rendered_thumbnail_in_both_views` 均通过。
- 全量锁定测试（隔离环境，`cargo test --locked`）：主测试二进制 324 passed / 0 failed / 79 ignored，其余二进制全部通过；随后协调器要求后续不再跑全量，未重复执行。
- 合成渲染夹具（隔离环境，`--ignored`）：`render_compact_icon_only_fixtures` 1 passed / 0 failed，生成 62 个 RGBA（2 主题 × 4 比例 × 7 状态 + 3 语言 × 2 主题）；非紧凑对照 `render_placeholder_icon_fixtures` 1 passed / 0 failed（同目录共 111 个 RGBA）。
- 隔离桌面测试：按协调器「只跑相关测试」指令未执行（未建立私有桌面 runner），不计为通过。
- `cargo fmt --check` 与 `git diff --check` 通过。

## 未验证项

- 私有 Windows 桌面下的 `desktop_*` 真实窗口/最小化条带/隐私桌面测试未运行。
- 物理高 DPI 显示器、真实混合 DPI 与真人指针拖放未验证。
