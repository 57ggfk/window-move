# 事项 62 执行记录

- [x] 核对远端基线、Win7 三种排列示例、原有命令、状态过滤、工作区、调用标志与撤销路径。
- [x] 首轮几何与预览测试 9 项中 5 项失败，复现 120×75 被放大为 160×160、末行多分 2 像素、6 窗堆叠为单列、6 窗仅保留 3 个及 8 窗仅保留 6 个。
- [x] 实现五种排列规则。层叠以 96 DPI 下 32 像素为基准，按目标屏 DPI 缩放并限制步距。格子分别整除工作区宽高，目标尺寸与步距分开计算。层叠与固定窗按实际原宽高生成预览，尺寸相同的移动均使用 SWP_NOSIZE。
- [x] 复核显示器快照、窗口位置、状态和样式，按实际定位结果判断越界，保留整组撤销。右键、工具栏、侧栏、预览、键盘和 UIA 共用五种排列。新菜单和 UIA 测试初次 4 项中 3 项失败，补齐多选与菜单节点后通过。
- [x] 临时 LOCALAPPDATA 和 APPDATA 下，定向测试 41 项通过，0 失败。cargo fmt --check 和 git diff --check 通过。
- [x] CreateDesktopW 创建私有桌面，按桌面名校验后精确筛选 4 项，单线程全部通过。混合样式夹具首次按窗口创建顺序比对，改为按预览参与窗口句柄逐个核对。覆盖五种模式的真实 SetWindowPos、固定窗与可调窗混排、逐次 Ctrl+Z、样式变化、位置变化、忽略规则变化及作用范围。

## 复测范围

从 ff96ed5 开始实现，交付基线更新至 255bbda（紧凑列表图标）。常规测试筛选如下。

```powershell
cargo test --locked -- templates::tests:: app::menu_tests::arrange::arrange_ app::menu_tests::arrange::shift_ win32::actions::arrange_ win32::batch::arrange_ i18n::tests::all_template_keys i18n::tests::ignore_and_arrange app::menu_tests::template_menu app::menu_tests::rendering::template_heading app::menu_tests::rendering::batch_templates app::menu_tests::batch_select::batch_template batch::tests::batch_template app::a11y::tests::arrange_ app::menu_tests::screen_submenu app::menu_tests::escape_closes app::menu_tests::batch_select::right_click app::menu_tests::layout_menu::arrange_ app::menu_tests::batch::arrange_ app::menu_tests::layout_menu::a_layout_menu app::menu_tests::ignore::context_menu win32::a11y::tests::roles_use_uia app::a11y::tests::menu_and_actions app::menu_tests::rendering::interaction::template_menu_does_not_follow
```

私有桌面使用测试二进制的 `--ignored --exact --test-threads=1` 和以下用例。

- `app::menu_tests::arrange::desktop_arrange_mixed_styles_confirm_and_undo_all_five_modes`
- `app::menu_tests::arrange::desktop_confirm_rejects_a_changed_placement_before_the_watch_event`
- `app::menu_tests::arrange::desktop_confirm_rejects_a_newly_ignored_target_before_moving_any_window`
- `app::menu_tests::ignore::desktop_ignore_keeps_windows_visible_and_scopes_preview_and_undo`

## 待验

- [ ] 实机异 DPI 跨屏、第三方窗口自定义最小尺寸或拒绝位置变更、外部读屏工具。负坐标、任务栏及邻屏回读已有合成覆盖。
- [ ] 协调器集中执行全量回归、完整渲染矩阵和事项 58 顶部入口联调。事项 58 可复用 `menu::ARRANGE_TEMPLATES`、`Message::ArrangeCurrentPreview` 和 `Message::ArrangeSelectedPreview`。
