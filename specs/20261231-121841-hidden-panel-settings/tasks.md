# 事项 61 检查记录

- [x] 核对基线、入口、设置和隐藏面板的渲染、消息、键盘、隐私和 UIA 路径。
- [x] 用合成场景验证入口样式与提示、右栏布局、非模态导航和焦点。
- [x] 完成右侧栏、三语入口与 UIA 实现，保留多选、恢复、滚动和撤销。
- [x] 记录定向测试、格式与差异检查结果。

## 验证记录

- 基线红测 4 项中 3 项失败，分别复现 Tab 锁定、Ctrl+F 同批输入丢失和入口操作名称缺失。隐私遮蔽通过。开发中另复现 480 × 320 下首行裁切及同批多选后恢复动作错误。
- 每次定向测试均在新建的临时 Local 和 Roaming 目录设置 LOCALAPPDATA 与 APPDATA，使用合成记录、iced 事件、布局测量、tiny-skia 像素与 UIA 树。
- 基线 255bbda 上的修复验证通过 23 项，失败 0，忽略 0，过滤 387。cargo fmt --check 与 git diff --check 通过。
- 在 4f85f00 上复跑同组定向测试，23 项通过，失败 0，忽略 0，过滤 416。cargo fmt --check 和 git diff --check 4f85f00..HEAD 通过。

```text
cargo test --locked -- rendering::interaction::hidden_ toolbar_actions_do_not_jump opening_settings_starts app::hidden::tests:: compact_mode_does_not_change_minimized_strip_or_hidden_panel narrow_settings_offer_direct_theme_and_language_selection keyboard_selects_appearance_without_activating_windows settings_scroll_to_the_last_control_in_both_views shortcut_settings_editor_keeps_focus settings_expose_localized_close_choices close_choices_follow_tab_in_the_same_input_batch --test-threads=1
```

全量回归、私有桌面及完整渲染矩阵由协调器安排。真实应用的隐藏与系统落点、托盘、退出、异常重启、读屏器及物理多屏 DPI 仍待实测。
