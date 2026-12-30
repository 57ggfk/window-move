# 设计：R5.5 多选与批量移屏

## 方案

纯计算放在 `src/batch.rs`，不依赖 iced 与 Win32：`MultiSelect` 用有序集合保存句柄；`plan_batch_moves` 为每个窗口保留尺寸并按目标屏幕居中（与列表单窗拖放落点一致）；`plan_batch_templates` 对每个窗口套用同一单窗口模板；`LayoutSnapshot` 与 `plan_restore` 负责保存、匹配与占用。

Win32 执行放在 `src/win32/batch.rs`：`execute_batch` 先枚举屏幕并对每个目标调用既有 `capture_position`（含 PID 校验与原生 placement），全部成功后才逐窗 `move_window_rect`。任一步失败即返回第一个失败项，调用方据此报告其后未执行的窗口。

应用层放在 `src/app/multi_select.rs`：`BatchState` 保存选择集合、运行期布局快照与至多一个待确认预览。预览保存完整的 `WindowTarget`（含计划时的 PID），确认时原样交给执行层，避免句柄复用后误操作。

## 关键决策

- **`Ctrl` 状态由订阅跟踪**。iced 的 `mouse_area` 不提供修饰键，因此在 `shortcuts::listen` 中转发 `ModifiersChanged`，`ListPress` 与布局 `DragStart` 处理时读取该状态。失焦时清空，失败方向是“退化为单选”而非“误移动”。
- **预览是唯一执行入口**。侧栏按钮只生成预览，`ConfirmBatch` 是唯一调用 `execute_batch` 的消息；任何选择变化、`Esc`、屏幕变化都会丢弃预览。
- **匹配分两遍并占用**。第一遍只按活动句柄匹配并占用，第二遍才在未占用窗口中按标题匹配；多个候选保持 `ambiguous` 并由用户选择。这样同一个窗口不会被两个保存项写两次。
- **快速排列不进入批量**。它的目标集合由 `select_arrange_windows` 决定，与“用户先多选”的前提冲突。

## 代码结构

1. `src/batch.rs`：选择集合、批量计划、布局快照与匹配。
2. `src/win32/batch.rs`：批量执行、统一 before 快照与首个失败报告。
3. `src/app/multi_select.rs`：`BatchState`、预览生成、确认、取消与匹配解决。
4. `src/app/shortcuts.rs`、`src/app/update.rs`、`src/app/drag.rs`：`Ctrl` 状态、消息路由、两种视图的选择同步、`Esc` 与屏幕变化取消预览。
5. `src/app/view.rs`、`src/app/list.rs`、`src/app/canvas.rs`：批量侧栏、预览面板、两种视图的多选高亮。
6. `src/i18n.rs`：三十个新词条的三语文案。
7. `src/app/menu_tests/batch_select.rs`、`src/app/menu_tests/batch_desktop.rs`：交互回归与真机 ignored 测试。

## Shift 连续扩选

- `src/batch/range.rs` 新增纯 `RangeSelection`：保存实际选择集合、锚点、端点、追加选择基线（`base`）与 `additive` 标志。非追加区间直接替换为 `rows[anchor..=endpoint]`；追加区间始终计算为 `base ∪ rows[anchor..=endpoint]`，因此反向移动端点会收缩区间，同时保留追加前的选择。可见行顺序由 `window_groups` 展平，天然跨屏并遵循当前搜索过滤。
- `src/app/multi_select.rs` 的 `select_with_modifiers`、`extend_selection` 复用该纯状态：`Shift+点击` 连续扩缩，`Ctrl+Shift+点击` 追加，`Shift+Up/Down` 以当前端点移动并返回 `Reveal` 滚动任务；锚点/端点失效或被过滤时，优先回退到当前可见选中行，否则按方向选择可见首/尾行作为新锚点，不保留已消失句柄。查询变化只清理不可见锚点/端点，不丢弃既有选择。
- `src/app/input.rs` 在 `InputLayer` 内维护同一事件批次的修饰键状态，确保 `ModifiersChanged` 与鼠标按下同批到达时仍按 Shift/Ctrl 路由；`Message::ListRangeSelect` 与现有 `ListPress` 分离，不启动拖动。
- `src/app/drag.rs` 在列表拖动已选行时保留批量选择；未移动的普通点击在释放时恢复单选。`src/app/tracking.rs` 在窗口消失时走 `refresh_multi_select`，同步清理范围状态。
- 验证：`src/app/range_select_tests.rs` 覆盖扩缩、反向、追加、筛选顺序、跨屏、锚点失效、滚动、同批修饰键与拖拽保留；`src/app/menu_tests/batch_desktop.rs` 用隔离桌面夹具验证真实批量移屏与撤销；`src/app/menu_tests/rendering/range_select.rs` 输出三语/深浅色/窄窗前后截图矩阵。
