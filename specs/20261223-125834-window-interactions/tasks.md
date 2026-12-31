# 任务：窗口交互可靠性

[需求](spec.md) · [设计](plan.md) · 已完成（历史任务记录，2026-12-31 核对）

## 增量 1：点击与拖动

- [x] T01 [AC1] 用静止、水平 3、对角 1+2 三条轨迹复现，断言零次移动请求。
- [x] T02 [AC2] 覆盖位移恰好 4、越界后回到起点、滚动和负屏幕原点，断言抓取点保留。
- [x] T03 [AC1, AC2] 将阈值判断前移到坐标与副作用之前；成功后才更新窗口模型。
- [x] T04 [AC2] 模拟移动失败，核对状态提示与真实矩形同步，松开不覆盖失败提示。
- [x] T05 [AC1, AC2] 临时窗普通和最大化两种状态分别验证，保存操作前后矩形与状态。

## 增量 2：置顶

- [x] T06 [AC3] 在临时窗烟测中加入两次置顶切换和扩展样式读回，确认能复现。
- [x] T07 [AC3] 修正目标窗口置顶与取消置顶参数，复测管理器置顶保持独立。

## 增量 3：重叠命中

- [x] T08 [AC4] 构造小窗在大窗后方的反例，覆盖选择、搜索、清空、滚动。
- [x] T09 [AC4] 统一绘制和命中顺序，逐项验证左键、右键及拖动起点。
- [x] T10 [AC1–AC4] 运行格式、测试、Release、完整烟测，补双语发布碎片和未测环境说明。

## 现状与证据（2026-12-31 核对）

- 上述复选框反映该项已在后续主线交付并保留回归，不修改 12 月 23 日的原始任务描述和历史设计中的旧路径。
- AC1/AC2 的阈值、恰好越过阈值、返回起点、失败回滚和最大化拖动覆盖见 `src/app/interaction_tests.rs` 与 `src/layout/tests.rs`；AC3 的 `HWND_TOPMOST`/`HWND_NOTOPMOST` 切换和 `WS_EX_TOPMOST` 回读见 `src/win32/actions.rs`，临时窗烟测见 [scripts/smoke-full.ps1](../../scripts/smoke-full.ps1)。
- AC4 的重叠命中见 `src/layout/tests.rs` 的 `hit_order_follows_system_and_excludes_right_and_bottom_edges` 和 `src/app/interaction_tests.rs` 的 `overlap_follows_front_card_for_both_buttons_and_drag_start`；后续真实系统链约束见[真实 Z 序 Spec](../20261231-005719-real-z-order/spec.md)。
- 物理双屏、混合 DPI、Windows 10/11 版本矩阵仍需按[桌面验收](../../docs/MANUAL_TEST.md)记录，自动状态测试不等同于实机手势验收。
