# 任务：事项 47 最大化窗口卡片夹紧

对应 spec.md 与 plan.md · 20261230-232200-maximized-card-bounds

## 增量 1 文档与共享几何

- [x] T01 [AC1–AC4] `src/layout.rs` 实现仅 `Maximized` 的屏幕画布交集、空交集跳过及共享向内描边几何。
- [x] T02 [AC4] `src/app/canvas.rs` 的弱化与主卡片边框改用共享向内描边规则，保持滚动条与事项 43 行为不变。

## 增量 2 回归测试

- [x] T03 [AC1–AC3] 扩展 `src/layout/tests.rs`，覆盖四边、空交集、负坐标、横/纵、溢出条带、滚动、任务栏四向、紧邻屏、普通窗口跨界和极小矩形线宽。
- [x] T04 [AC3, AC5] 扩展 `src/app/interaction_tests.rs`，覆盖边界外命中、空交集、可见边缘抓点与真实坐标保持。
- [x] T05 [AC4, AC6] 增加 tiny-skia 合成像素测试，覆盖四边像素、空交集、极小卡片、深浅主题与缩放。

## 增量 3 验证与交付

- [x] T06 [AC6] 运行格式、差异、全量测试与隔离 ignored 测试，并在验证后记录真实结果与未验证项。
- [x] T07 [AC6] 对齐最新 `origin/main`，复跑检查，普通推送当前分支并记录远端 SHA。

## 实现与验证记录

- 实现（合并 `origin/main` `54c9c6b` 后的工作树行号）：
  - `src/layout.rs:105` `layout_card_rect`：仅 `WindowState::Maximized` 与所属屏幕当前画布 `geo.screen_rects[index]` 四边取交集；空屏幕列表返回 `Rect::default()`；非最大化保持原投影。
  - `src/layout.rs:128` `layout_card_stroke`：有效线宽限制为卡片较短边的一半，描边矩形向内收半个有效线宽；空卡片、非正或非有限线宽返回 `None`，供事项 51 复用。
  - `src/layout.rs:319` `hit_test`：跳过宽高非正的卡片，空交集不命中。
  - `src/app/canvas.rs:15` `paint_card_stroke`：常规线宽使用向内收后的居中描边，对边相接时填满卡片，0.5 弱化边框使用卡片内 1px 覆盖率边缘带；`:485` 缩略图保留半像素光栅安全边距并收缩 1px；`:512`、`:521` 弱化边框与主边框均走共享描边规则。
  - 测试：`src/layout/tests.rs:308,441,480,569,635,716`；`src/app/interaction_tests.rs:480,566,665`；`src/app/menu_tests/rendering/layout_bounds.rs:106,174,209,231` 及 `src/app/menu_tests/rendering.rs:8`。
  - 变更记录：`changelog.d/20261230-232200-maximized-card-bounds.fixed.md`。
- 提交：
  - 文档（Spec/plan/tasks/changelog）：`89045846d46538b825e038845e352176d64b89fc`（`docs: specify maximized card bounds behavior`）。
  - 实现与测试：`ce47cacac1400d3861eef737dc0d05420b39a588`（`fix: keep maximized layout cards inside screen bounds`）。
  - 推送前普通合并 `origin/main` `54c9c6b451acd0ee33cb40ebc185b1bd40f6b0e7`：`f00f2c0c62e91e1cd61aa14d11a7aff3ce756fb7`（无冲突），随后在合并树上复跑全部检查。
- 验证（合并树 `f00f2c0`）：
  - `cargo fmt --check`：通过。
  - `git diff --check` 与 `git diff --check origin/main..HEAD`：通过。
  - `cargo test --locked`（隔离临时 `LOCALAPPDATA`/`APPDATA`，根目录 `target\isolated-env\maximized-merged-f636619d01f440eb951b12313f99f774`）：**281 passed, 66 ignored, 0 failed**。
  - 独立私有桌面 `WinSta0\wm-private-29045e1374cb4946a13075955d5a21ed` 与隔离 appdata（`target\isolated-env\private-desktop-b065631521834d48837f5c10fcf0484c`）单独运行 7 项相关 ignored 真窗测试：全部 1 passed / 0 failed。
    - `app::interaction_tests::desktop_drag_fixture`
    - `app::menu_tests::movement::desktop_maximized_drag_undo_restores_state_and_position`
    - `app::menu_tests::layout_menu::desktop_layout_menu_click_and_stale_target`
    - `app::menu_tests::layout_menu::scrollbar::desktop_layout_scrollbar_pointer_flow_preserves_fixture_windows`
    - `app::menu_tests::layout_menu::strip::desktop_minimized_strip_drag_restores_at_release_and_undo_reminimizes`
    - `app::menu_tests::layout_menu::strip::desktop_minimized_strip_maximized_source_and_excluded_undo`
    - `app::menu_tests::layout_menu::strip::desktop_minimized_strip_scroll_menu_excludes_and_rechecks_targets`
- 未验证项：实体混合 DPI 多显示器最大化、真实任务栏自动隐藏、实体鼠标/用户桌面人工验收。未观察到屏内任务栏侧偏差，因此未引入 DWM 可见框读取。
