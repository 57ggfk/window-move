# 需求：事项 47 布局视图最大化窗口卡片越界修正

## 背景与依据

对应 Orca 事项 47 与 [GitHub #45](https://github.com/57ggfk/window-move/issues/45)。权威复核见 `C:/Users/Administrator/.orca/bots/main/pin-preview/astra-review-report.md` 的「47 最大化卡片越界」一节。报告基于较早的 `main`；本任务已先只读核对工作树，并快进对齐到最新 `origin/main` `65cf0e29444333bb5af417bb7b582bc6e97f7808`（含事项 43 滚动条）。以下行号均以该基线为准。

### 已核实事实

- **Win32 原始窗口几何**：`src/win32/windows.rs:92–145 window_placement` 用 `IsZoomed` 判定 `Maximized`，非最小化路径通过 `GetWindowRect` 返回包含不可见调整区的外框；代码没有为布局记录 DWM 可见框，也没有窗口边框样式字段。
- **投影与命中共享入口**：`src/layout.rs:104–120 layout_card_rect`、`virtual_to_canvas` 按窗口所属屏幕与比例投影；`src/layout.rs:282–302 hit_test` 直接复用 `layout_card_rect`。`src/app/canvas.rs:394–474` 的卡片绘制、`:572–592 LayoutCanvas::hit` 的菜单/拖动命中都走同一入口。
- **滚动后的屏幕画布**：`src/layout.rs:176–205 scrolled_layout` 先调用 `src/layout/strip.rs:15–69 reserve_rows` 预留最小化条带并调整屏幕布局，再整体平移 `screen_rects`；因此夹紧必须针对当前 `geo.screen_rects[index]`，自然覆盖条带与滚动坐标。
- **当前描边**：`src/app/canvas.rs:451–473` 先对弱化卡片画 0.5 宽边框，再画 1.0/2.0/2.5 的卡片/选中/拖动边框；两者都用 `stroke_rectangle(top_left, size, …)`，线条以路径为中心，会在边界外溢出半个线宽。`src/app/canvas.rs:395–398` 已跳过非正尺寸卡片，但 `hit_test` 没有显式空交集判断。
- **拖动与撤销仍用真实坐标**：`src/app/drag.rs:215–249 drag_start` 用 `geo.screen_point` 和 `WindowInfo.rect` 原坐标计算抓点；`:275–319 drag_move` 同样按原坐标定位，`:322–338 drag_end` 以原生 `WindowInfo::before` 快照登记撤销。`layout_card_rect` 不被拖动或撤销路径使用。
- **既有覆盖**：`src/layout/tests.rs:276–345` 覆盖基础投影、命中边界与滚动；`src/app/interaction_tests.rs:359–420,472–477` 覆盖最大化抓点和越界外框抓点，`:548–698 desktop_drag_fixture` 与 `src/app/menu_tests/movement.rs:162–188` 覆盖隔离桌面拖动与撤销；`src/app/menu_tests/rendering.rs:35–93` 与 `rendering/layout_scrollbar.rs:61–112` 提供 tiny-skia 合成渲染入口。

### 范围与取舍

- 仅在 `WindowState::Maximized` 时，把 `layout_card_rect` 的投影结果与所属屏幕的当前画布 `geo.screen_rects[index]` 取交集。使用画布矩形而非 `work_rect`，只裁剪越界部分，不改写窗口真实 `rect`，因此不会拉伸自定义较小窗口，也不会凭空填充任务栏留白。
- 普通窗口（含无边框普通窗口与跨屏普通窗口）完全沿用原投影；最小化窗口仍只由条带呈现。拖动、双击、右键、移动和撤销继续读取真实窗口坐标。
- 空交集不绘制、不命中；滚动条命中优先级和事项 43 的几何/拖动行为保持不变。
- 新增共享卡片描边几何：以请求线宽向内收半个线宽；为避免对边重叠和退化路径，有效线宽限制在卡片较短边的一半以内。弱化边框和主边框都使用该结果，供事项 51 的独立描边层复用。亚像素边框使用卡片内非抗锯齿边缘带，缩略图在卡片内保留光栅安全边距，确保 tiny-skia 的坐标截断与抗锯齿不会把像素画到卡片外。
- 不新增定时器、全窗口轮询或无条件 DWM 读取。若后续实机确认最大化卡片在任务栏侧仍有偏差，再基于实测数据评估同一 DPI 空间中的 DWM 可见框转换，不在本事项中提前引入。

## 验收标准

- AC1 **最大化夹紧**：`WindowState::Maximized` 的卡片矩形是原投影与所属屏幕画布的精确交集；四边分别越界都被夹紧，自定义较小最大化窗口保持原尺寸，任务栏留白不被覆盖。普通窗口（含跨屏/无边框）保持原投影，`WindowInfo.rect` 不被修改。
- AC2 **坐标与滚动范围**：夹紧在负坐标多屏、横向与纵向布局、相邻屏、最小化条带预留行以及非零滚动后的 `screen_rects` 上均成立；另一块相邻屏幕的命中不被越界最大化卡片抢走。
- AC3 **空交集与命中**：无面积交集不绘制且不进入命中；夹紧后的边界外指针不选中、不启动拖动，边界内仍可命中；滚动条/条带优先语义不变。
- AC4 **向内描边**：共享描边几何把居中描边路径向内收半个有效线宽，有效线宽限制在卡片较短边的一半内；卡片四边都能看到边框且所有变化像素都留在卡片矩形内，极小卡片也不溢出。该几何可直接供事项 51 复用。
- AC5 **交互与撤销语义**：从夹紧后的可见边缘按下最大化卡片时，拖动的抓点仍按真实窗口外框计算；还原拖动与撤销继续使用真实快照坐标，不因显示夹紧而偏移。
- AC6 **自动化验证**：扩展 `src/layout/tests.rs`、`src/app/interaction_tests.rs` 与 tiny-skia 合成测试，覆盖四边夹紧、空交集、负坐标、横/纵布局、溢出条带、滚动、任务栏四向、紧邻屏、普通窗口跨界、极小矩形线宽、边界外命中及深浅主题/缩放像素；报告 `cargo fmt --check`、`git diff --check`、`cargo test --locked` 和单独运行的 ignored 测试真实结果；未实测的实体混合 DPI、还原拖动和自动隐藏任务栏明确列为未验证项。

## 待验证

- 合成像素与隔离桌面真窗结果记入 `tasks.md`。
- 实体混合 DPI 最大化、真实还原拖动和任务栏自动隐藏如无法在隔离环境实测，作为未验证项保留，不以合成结果替代。
