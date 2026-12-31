# 任务清单

- [x] 核对远端基线、顶部禁用条件、侧栏、右键及模板和排列执行路径。
- [x] 验证单选、多选、组外命中和过期事件。
- [x] 复用侧栏命令并移除顶部下拉及其状态。
- [x] 同步三语 UIA、键盘路径、入口测试和说明。
- [x] 运行隔离的定向测试、cargo fmt --check、git diff --check，记录结果。

## 验证记录

- 基线增加 layout_template_keyboard_keeps_the_group_and_replaces_an_arrangement 后，键盘定位实际落到「移动到屏幕」，期望「布局模板」。实现后该用例通过。
- 在临时 LOCALAPPDATA 和 APPDATA 中运行下列定向用例。57 项通过，0 项失败，374 项被过滤。覆盖 iced 布局右键命中、指针展开和点击、键盘、三语 UIA、跨屏批量模板、两种排列范围、预览切换、过期命令及滚动边界。
- cargo fmt --check 和 git diff --check 均通过。真实 Windows 窗口执行与撤销、外部读屏器、物理多屏及完整渲染矩阵留待集成验证。

```powershell
cargo test --locked --bin window-move -- layout_template_ template_menu_ shortcut_template_ arrange_context_keyboard `
    arrange_keyboard_ narrow_toolbar_wraps toolbar_actions_do_not_jump batch_template_ `
    batch_templates_use_each arrange_layout_context_menu arrange_actions_are_localized `
    arrange_current_screen_previews arrange_selected_windows_preview arrange_preview_ `
    arrange_shortcuts_do_not_run shift_range_selection_cancels_arrange `
    right_click_opens_front_card right_click_retargets right_click_on_a_batch `
    right_click_keeps_a_selected_batch right_click_cancels_an_active_picker `
    another_screen_cannot_promote layout_scroll_invalidates_ a_layout_menu_near `
    layout_menu_retires_ scrollbar_takes_priority absolute_scroll_invalidates_ `
    minimized_strip_scroll_retargets scrolling_closes_the_screen `
    scrollbar_drag_invalidates_an_open_menu scrolled_list_retargets `
    escape_closes_one_menu_level menu_blocks_repeats queued_shortcuts_cannot_change `
    screen_submenu_tracks disappearance_and_screen_regrouping menu_and_actions_follow `
    context_menu_offers_ignore blur_before_enter composition_before_enter `
    ending_composition_in_the_same_batch scrolling_before_enter `
    localized_rows_actions_and_accessible_names `
    all_template_keys_have_three_translations `
    ignore_and_arrange_keys_have_three_translations roles_use_uia_control_type_ids `
    combined_focus_menu_and_ctrl_selection opening_settings_starts_at_the_top --skip `
    desktop_
```
