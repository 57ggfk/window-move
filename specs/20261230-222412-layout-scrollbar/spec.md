# 需求：事项 43 布局视图滚动条样式统一与鼠标拖动

## 背景与依据

对应 Orca 事项 43 与 [GitHub #41](https://github.com/57ggfk/window-move/issues/41)。权威复核见 `C:/Users/Administrator/.orca/bots/main/pin-preview/astra-review-report.md` 的「43 布局滚动条」一节。以下行号以任务基线 `563981ac8ea698369cf35eaa619d8e6fabf1eb58` 为准；任务期间 PR #52 合入为 `e623cf5383f19837af42d69e11bb085a49e744c2`，经 `git diff --stat` 核对未改动 `src/app/canvas.rs`、`src/layout.rs`、`src/layout/` 与 `src/theme.rs`，推送前按协调器要求普通 merge 到该提交。

### 已核实事实

- **布局画布与坐标**：`src/app/canvas.rs:39–61 layout_view` 用 `stack!` 叠放占位、`canvas(program)` 与各屏条带并整体裁剪；`src/app/canvas.rs:63–82 layout_canvas` 只复制视图快照；`src/app/canvas.rs:85–103 LayoutCanvas` 与 `:222–383 draw` 在画布局部坐标绘制。滚动区由 `src/layout.rs:175–204 scrolled_layout` 计算 `(geo, clamped, max_scroll)`，条带占行由 `src/layout/strip.rs:15–69 reserve_rows` 计入 `max_scroll`；命中由 `src/layout.rs:206–226 hit_test` 与 `src/app/canvas.rs:455–470 LayoutCanvas::hit` 完成。
- **现状绘制**：`src/app/canvas.rs:362–378` 仅在 `max_scroll > 0` 时于右侧 `width - 10` 起画宽 6 的色条，滑块高按 `track_h * track_h / (track_h + max_scroll)` 计算并保底 30（不超过轨道），无圆角；颜色取 `src/theme.rs:21–22,43–44,57–58` 的 `scroll_track/scroll_thumb`。`draw` 忽略了 `cursor`（`src/app/canvas.rs:380`），`CanvasKey`（`:386–403`）与 `LayoutCanvasState`（`:405–410`）没有悬停或拖动状态。
- **现状交互**：`src/app/canvas.rs:105–220 Program::update` 只处理卡片与滚轮：`Unfocused` 仅清 `pressed`（115–117）；尺寸变化发 `LayoutResized`（118–122）；右键经 `hit` 打开/关闭菜单（125–139）；左键经 `hit` 直接发 `StripPress` 或 `DragStart`（140–165）；`CursorMoved` 只发 `DragMove`（166–180）；左键释放发 `CardReleased`/`DragEnd`（181–189）；滚轮先判溢出条带再发相对 `LayoutScroll`（190–216）。
- **相对滚动与同批失效**：`src/app/mod.rs:168` 只有 `LayoutScroll(i32)`；`src/app/update.rs:434–443` 把增量加到 `self.layout_scroll` 后夹紧，变化时 `menu.cancel()`；`:39–60` 统一在消息处理前清 `last_click` 的列表包含 `LayoutScroll` 但不含绝对滚动。`src/app/update.rs:93–102,333–352,444–461,472–478` 分别处理失焦、视图、尺寸与缩放、方向变化。
- **侧栏/列表滚动条基准**：`src/app/list.rs:11–17` 与 `src/app/view.rs:72–88` 直接使用 iced 默认 `scrollable`，无自定义样式。依赖版本见 `Cargo.lock:918–921,1046–1049,1086–1089,2817–2820`（iced 0.14.0、iced_widget 0.14.2、iced_tiny_skia 0.14.1、tiny-skia 0.11.4）。iced_widget 0.14.2 `src/scrollable.rs` 的默认值：轨道与滑块宽 10（330–339）、最小高 2（1996–1998）、圆角 2 与状态色（2345–2435：轨道 `background.weak`，滑块 Active `background.strongest`、Hovered `primary.strong`、Dragged `primary.base`）；命中区域为 `total_bounds` 宽 10（2129–2142），按下滑块保留抓点比例、空轨取 0.5（2133–2138），百分比为 `(cursor.y - bounds.y - scroller.height * grabbed_at) / (bounds.height - scroller.height)`（2185–2203）；状态在抓取时为 Dragged、悬停滚动条时为 Hovered（1098–1121）。
- **既有测试入口**：`src/app/menu_tests/layout_menu.rs:33–57 send` 用 `UserInterface` 批处理事件后再应用消息；`:187–205` 覆盖滚轮滚动使旧菜单命令失效；`src/layout/tests.rs:126–171` 覆盖条带占行与收起后夹紧，`:327–345` 覆盖滚动夹紧；`src/app/menu_tests/rendering.rs:35–93` 提供 tiny-skia 合成截图，`:395–401` 有布局夹具，`:480–659` 为局部重绘，`:702–785` 用 `SideScroll` 操作滚动条。

### 边界与取舍

- 只处理布局视图滚动条；不改 `scrolled_layout` 与既有画布坐标，不新增第二套滚动容器或全局按键，不修改列表/侧栏滚动条。
- 轨道几何提取到 `src/layout.rs`，绘制、命中与拖拽共用同一结果；宽度、圆角与 iced_widget 默认 `scrollable` 一致，保留 30 逻辑像素最小滑块（报告要求易抓取）并限制在轨道内。
- 状态色直接取 `iced::widget::scrollable::default(theme, Status::...)` 的颜色，等价于侧栏当前主题的滚动条；移除不再使用的自定义 `scroll_track/scroll_thumb` 调色字段。
- 新增绝对滚动消息 `LayoutScrollTo(i32)`。拖拽时画布状态保留抓点比例与视口/缩放/方向快照，用指针绝对坐标和有效行程求目标偏移，因此同批多条消息都以最后一条绝对值为准，不会叠加旧偏移。
- 卡片拖动与滚动条拖动互斥：滚动条按下不发 `DragStart`、不置 `pressed`；滚动条拖动期间移动事件只发绝对滚动。滚轮仍先判溢出条带。
- 清理时机：释放、失焦、画布尺寸变化、显示缩放、方向变化、视图切换（布局画布状态随控件树释放）及溢出消失；悬停或拖动状态变化请求重绘并进入缓存键。

## 验收标准

- AC1 **外观统一**：布局滚动条位于画布右缘、宽 10 逻辑像素、圆角 2 逻辑像素，轨道与滑块颜色取当前 iced 主题 `scrollable` 的 Active/Hovered/Dragged 状态色；滑块最小 30 逻辑像素且始终位于轨道内；滚动条绘制在卡片之后；绘制、命中与偏移计算共用同一轨道几何；保留 `scrolled_layout` 与现有画布坐标。
- AC2 **命中与互斥**：左键命中滚动条优先于卡片（含轨道下方有卡片），右键在滚动条上阻断卡片菜单；滚轮在溢出条带上仍优先于布局滚动；卡片拖动与滚动条拖动互斥。
- AC3 **拖动语义**：按下滑块保留抓点比例，点击空轨按 iced 语义将滑块中心对准点击位置并可继续拖；以指针绝对位置和有效行程求偏移并夹紧到 `0…max`，零行程跳过除法；拖动可移出画布继续跟随可用坐标；同批按下、移动、释放后最终偏移由最后一次绝对指针位置决定，不累加旧偏移；悬停与拖动都触发重绘。
- AC4 **状态清理与失效**：释放、失焦、缩放、尺寸变化、方向或视图变化、溢出消失后不再响应旧拖动；滚动导致的 `last_click` 与菜单代次失效同 `LayoutScroll`，旧菜单命令不得作用于新位置。
- AC5 **自动化与人工验证**：扩展 `src/app/menu_tests/layout_menu.rs` 与 `src/layout/tests.rs` 覆盖同批按移放、首中尾位置、零行程、拖出画布、条带收起、轨道下方卡片、菜单旧命令；合成图对照侧栏滚动条三态、浅深主题、窄窗并检查高 DPI；`cargo fmt --check`、`git diff --check`、`cargo test --locked` 真实结果与被忽略隔离桌面测试结果分别记录，测试与子进程使用隔离临时 `LOCALAPPDATA`/`APPDATA`。

## 待验证

- 合成像素、合成三态/主题/窄窗/高 DPI 截图与隔离桌面真窗结果记入 `tasks.md`；实体高 DPI 显示器与真实硬件鼠标拖动由后续实机补验，不与合成结果混报。
