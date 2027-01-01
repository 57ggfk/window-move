# 排列网格模式的最小跟踪尺寸误判修复

20270101-132043-arrange-grid-mintrack · 状态：已实现 · 关联 [#80 排列规则与模板建议](../20270101-055324-arrange-rules/spec.md)（含层叠只移动不缩小的跟进）与 [模板铺满与还原确认](../20270101-075524-template-fill/spec.md)

## 问题

在按 `1aa7f534`（PR #82）构建的 exe 上实测：层叠（Cascade）的确认可以点击，但堆叠（Stack）、并排（Tile）、横向平铺（TileHorizontal）、纵向平铺（TileVertical）四种网格模式，打开排列预览后确认按钮全部不可点击。预览状态显示 `arrange_too_small`，即 `plan_arrangement` 返回的 `blocked` 为 `Some(ArrangeError::ScreenTooSmall)`；视图 `src/app/view.rs` 的 `arrange_preview_panel` 按设计用 `preview.blocked.is_none()` 决定确认按钮可用，因此四种模式一律无法执行。

## 根因

`src/win32/windows.rs` 的 `arrange_size` 用 `SendMessageTimeoutW` 向带 `WS_THICKFRAME` 的窗口发送 `WM_GETMINMAXINFO`，再用返回值判断“是否拿到最小/最大跟踪尺寸”：

```rust
if read == 0 {
    return Some(ArrangeSize::fixed(normal));
}
```

`SendMessageTimeoutW` 返回的是该消息的 `LRESULT`，不是成功标志。`DefWindowProc` 处理 `WM_GETMINMAXINFO` 后照常返回 `0`（该消息没有返回值语义），普通可调整窗口不会超时，也不会以非零值返回。因此 `read == 0` 对**所有**采用默认窗口过程的普通可调整窗口都成立，`arrange_size` 一律退化成 `ArrangeSize::fixed(normal)`：`min` 与 `max` 都等于当前矩形，`resizable` 为假。

退化的 `min` 直接进入网格几何：`arrange_rects` 以 `widths[column]` / `heights[row]` 取各格的最大 `min`，`tracks` 计算 `excess = sum(minimum) - length`。当窗口原本铺满或接近铺满工作区时 `excess > 0`，改走 `overlapping_tracks`；其 `capacity` 由相邻格最小值的一半决定，`total < excess` 时返回 `Err(TemplatesError::ScreenTooSmall)`。于是整个模式被判为不可执行。层叠走 `cascade()`，只使用 `normal` 尺寸、不消费 `min`，所以只有它保持可用。

引入点是 PR #80（`fbdf80f`，#80 同时把网格几何改为按最小尺寸预留的 `tracks`/`overlapping_tracks` 并新增 `arrange_size`）；PR #81 与 PR #82 未改动该判断，只是前者让层叠不再消费 `min`，掩盖了其余四种模式的失效。

## 规则

- 只在真正拿不到跟踪尺寸时才按固定尺寸处理：发送前清零 `GetLastError`，仅当 `SendMessageTimeoutW` 返回 `0` 且 `GetLastError` 是超时类错误（`1457` / `ERROR_MESSAGE_REFUSED` 或 `1460` / `ERROR_TIMEOUT`）时才退化为 `ArrangeSize::fixed(normal)`；消息被正常处理时照常回填本次查询到的最小/最大跟踪尺寸。
- 窗口过程返回非零 `LRESULT`、或消息被正常处理时，仍以本次填入的 `mintrack` / `maxtrack` 为准，不因返回值大小改变结论。
- 网格几何、`tracks` 预留、`overlapping_tracks` 的溢出钳制与 `cascade` 的只移动语义保持不变；`blocked` 只反映真实放不下的情形。
- 视图层的确认可用性判断维持 `blocked.is_none()`，不做放宽。

## 验收

- AC1 普通多窗口（记事本等真实可调整窗、夹具窗）下四种网格模式预览的 `blocked` 为 `None`，确认按钮与 UIA 状态可用。
- AC2 边界矩阵仍按 Spec 判定：大窗、小窗、固定窗、最小/最大跟踪尺寸、最大化与最小化勾选、拥挤到确实放不下的组合仍可区分“可执行”与“不可执行”。
- AC3 层叠只移动不缩小、允许右/下溢出、左上角留在工作区；模板铺满、固定窗对齐、最大化还原与居中策略均不回退。
- AC4 私有桌面实窗复现：记录修复前后四种网格模式的 `blocked`、每窗 `ArrangeSize(min/max/normal)` 与 `tracks` 的 `excess` 计算过程。
- AC5 全量测试、格式检查、发布构建与 Spec/changelog 检查通过。

## 证据

自动化与私有桌面证据记录在 [tasks.md](tasks.md)，真实窗口复现记录在本次工作树的 `target/template-fill-evidence/`。
