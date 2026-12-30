# 任务：事项 43 布局滚动条

对应 spec.md 与 plan.md · 20261230-222412-layout-scrollbar

## 增量 1 共享几何与主题色

- [x] T01 [AC1, AC3] `src/layout.rs` 增加共享轨道/滑块几何与偏移计算；`src/layout/tests.rs` 覆盖首中尾、零行程、越界与最小滑块。
- [x] T02 [AC1] `src/theme.rs` 从 iced 默认 `scrollable` 取 Active/Hovered/Dragged 色并移除旧调色字段。

## 增量 2 画布交互与消息

- [x] T03 [AC1–AC3] `src/app/canvas.rs` 实现绘制、命中优先、悬停/拖动重绘、抓点比例、空轨对准、绝对拖动与互斥。
- [x] T04 [AC3, AC4] `src/app/mod.rs`、`src/app/update.rs` 增加 `LayoutScrollTo` 并复用点击/菜单失效与夹紧逻辑。
- [x] T05 [AC2, AC4] `src/app/menu_tests/layout_menu.rs` 扩充交互与清理回归。

## 增量 3 合成图、隔离验证与交付

- [x] T06 [AC5] 合成图三态/主题/窄窗/高 DPI 与像素断言；执行格式、差异、全量与被忽略测试；合并最新 origin/main 后复跑并推送。

## 实现与验证记录

- 共享几何位于 `src/layout.rs:208`（宽 10、圆角 2、最小滑块 30）与 `src/layout.rs:223`（`LayoutScrollbar::hit/grab_at/scroll_offset`）；`src/layout.rs:252 layout_scrollbar` 同时服务绘制、命中和拖动偏移，保留 `scrolled_layout` 与画布坐标。主题色位于 `src/theme.rs:12 ScrollbarState` 与 `src/theme.rs:42 scrollbar_colors`，直接读取 iced 默认 `scrollable` 垂直轨道和滑块颜色并移除旧 `scroll_track/scroll_thumb`。
- 画布交互位于 `src/app/canvas.rs:117 ScrollDrag`、`src/app/canvas.rs:136 Program::update`、`src/app/canvas.rs:319 Program::draw`：滚动条先于卡片左键命中并阻断右键穿透，悬停/拖动/释放请求重绘，抓点比例与空轨 0.5 居中、绝对坐标夹紧、零行程保护、拖出画布继续跟随，滚轮仍先判溢出条带；释放、失焦、缩放、方向、尺寸、视图和溢出消失均使旧拖动失效。滚动条在卡片循环之后以圆角路径绘制。
- `src/app/mod.rs:166 LayoutScrollTo`、`src/app/update.rs:55`（纳入 `last_click` 失效列表）、`src/app/update.rs:423`（进入 `scroll_layout_to`）与 `src/app/canvas.rs:40 scroll_layout_to` 复用夹紧及 `menu.cancel()`，同批多条绝对偏移最后一条生效。
- 回归覆盖：`src/layout/tests.rs:348,371,386,409` 覆盖首中尾与越界、最小滑块与零行程、抓点比例与拖出画布、条带收起后溢出消失；`src/app/menu_tests/layout_menu/scrollbar.rs:86,172,204,232,273,307,341` 覆盖同批按移放、抓点比例、空轨居中并继续拖、悬停重绘、滚动条左右键优先、绝对滚动失效点击和旧菜单命令、各清理路径。`src/app/menu_tests/rendering/layout_scrollbar.rs:183` 以 tiny-skia 断言布局与侧栏在浅/深主题、Active/Hovered/Dragged、760×560@1、360×320@1.25、760×560@1.5、360×320@2 的像素色、轨道宽度与圆角一致。
- 合并基线与提交：任务基线 `563981ac`，PR #52 合入后普通 merge `e623cf5383f19837af42d69e11bb085a49e744c2`，merge 提交 `3a8902e`；另含 `d0ca40e docs` 与 `03014e9 feat`。
- 合并后验证：`cargo fmt --check`、`git diff --check` 通过；`cargo test --locked` 为 261 passed、62 ignored、0 failed（日志 `target/postmerge-full-test.log`）。非忽略合成像素测试通过。
- 独立 ignored 合成夹具 `app::menu_tests::rendering::layout_scrollbar::render_layout_scrollbar_fixtures`：1 passed，生成 48 个 RGBA 到 `target/isolated-env/layout-fixture-1798643039754/shots`；转换并人工查看浅色 Active、深色 Active、浅色 Hovered 窄窗 1.25×、深色 Dragged 窄窗 2× 四张 PNG，外观正常。
- 私有桌面隔离测试：用 `CreateDesktopW` 创建独立非输入桌面，并以 `STARTUPINFO.lpDesktop = WinSta0\<desktop>` 启动测试二进制，父子进程的 `LOCALAPPDATA`/`APPDATA` 均指向 `target/private-desktop-env` 下独立临时目录。`layout_menu` 的 4 项 ignored 真窗测试（新增滚动条拖动流程与 3 项既有最小化条带流程）及既有对照 `desktop_layout_menu_click_and_stale_target` 均 1 passed、0 failed；首次启动器使用裸桌面名导致 `desktop_list` 未枚举到窗口，改用完整窗口站名称后通过。
- 未验证项：实体高 DPI 显示器、真实输入桌面上的硬件鼠标拖动和真实用户窗口设置未触碰；其余 57 项与事项无关的 ignored 测试未逐一运行。
