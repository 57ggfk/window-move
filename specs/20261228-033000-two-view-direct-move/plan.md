# 设计：两种视图直接移动

对应需求 `spec.md` · 20261228-033000-two-view-direct-move

## 交付边界

基线 `origin/main` = `48ba5a528b6b70b6828ac3f140ecbc15684dcc9f`，工作分支 `feat/two-view-direct-move`，PR 目标 `main`，关联路线图 R5.3。

## 现状与选择

列表卡片以两层 `MouseArea` 包装：内层保留原有右键菜单 `context_menu::keyed` 与 `ListPress`，外层增加左键 `ListDragStart(hwnd, x, y)`，因此普通点击、右键菜单和滚动行为保持不变。拖动开始后 `App.drag` 记录 `Drag { list: true, start, cursor }`，光标坐标加 `list_scroll_y` 转为滚动内容坐标；4px 阈值在 `list_drag_move` 判断，`Blur` 或 Escape 取消拖动。

拖动期间列表按共享 `direction` 重排：自动方向按屏幕列并排（每列宽 370px），竖向方向按屏幕纵向堆叠（每项间隔 4px），空屏显示明确落点卡片并高亮命中目标。松手时 `list_drop_screen` 按各屏幕分组实际高度计算命中，`list_drag_end` 与空屏落点的 `ListDropTarget` 复用 `list_move_selected`：通过 `win32::move_window_with` 将窗口中心对齐目标屏幕中心，校验目标句柄仍有效，并在位置变化时写入 `last_move` 供 Ctrl+Z 或工具栏撤销；无效区域不执行移动。

输入层 `InputLayer::overlay` 在列表拖动时包裹 `ListDragLayer`，捕获整窗指针移动与左键释放，使拖动可跨出滚动区域；右键保留给 `MenuPanel` 取消拖动。共享方向只保留 `Message::Direction` 与 `App::direction`，工具栏按钮与设置中心按钮都使用它，并沿用 `save_view_preferences()` 持久化；`LayoutDirectionSelected` / `ListDirection` 重复消息已移除。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、`cargo test --locked -- --ignored --test-threads=1`、`cargo build --release --locked`、`git diff --check`、`check-specs.ps1`。
- 单元测试覆盖列表拖放命中、空屏落点、居中坐标、阈值与取消、滚动内容坐标、方向切换与拖动期间列布局。
- 真机待验：真实多显示器桌面拖拽手感、窄窗滚动到底与菜单贴近、Windows 10 ARM64。
- 回退：还原本分支提交，不影响已持久化的共享 `direction` 设置以外的文件。

项目原则例外：无。
