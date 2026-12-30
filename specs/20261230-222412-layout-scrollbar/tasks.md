# 任务：事项 43 布局滚动条

对应 spec.md 与 plan.md · 20261230-222412-layout-scrollbar

## 增量 1 共享几何与主题色

- [ ] T01 [AC1, AC3] `src/layout.rs` 增加共享轨道/滑块几何与偏移计算；`src/layout/tests.rs` 覆盖首中尾、零行程、越界与最小滑块。
- [ ] T02 [AC1] `src/theme.rs` 从 iced 默认 `scrollable` 取 Active/Hovered/Dragged 色并移除旧调色字段。

## 增量 2 画布交互与消息

- [ ] T03 [AC1–AC3] `src/app/canvas.rs` 实现绘制、命中优先、悬停/拖动重绘、抓点比例、空轨对准、绝对拖动与互斥。
- [ ] T04 [AC3, AC4] `src/app/mod.rs`、`src/app/update.rs` 增加 `LayoutScrollTo` 并复用点击/菜单失效与夹紧逻辑。
- [ ] T05 [AC2, AC4] `src/app/menu_tests/layout_menu.rs` 扩充交互与清理回归。

## 增量 3 合成图、隔离验证与交付

- [ ] T06 [AC5] 合成图三态/主题/窄窗/高 DPI 与像素断言；执行格式、差异、全量与被忽略测试；合并最新 origin/main 后复跑并推送。

## 实现与验证记录

（完成后填写）
