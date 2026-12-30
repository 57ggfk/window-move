# 设计：事项 47 最大化窗口卡片夹紧

## 方案

1. **共享投影与夹紧（`src/layout.rs`）**
   - 在 `layout_card_rect` 先得到 `virtual_to_canvas` 的原投影；仅当 `win.state == WindowState::Maximized` 时，将四边与 `geo.screen_rects[index]` 分别取 `max(left/top)` 与 `min(right/bottom)`。不读取 `work_rect`、不改写 `WindowInfo.rect`，普通状态直接返回原投影。
   - `geo.screen_rects` 为空时安全返回空矩形；`hit_test` 对 `width() <= 0 || height() <= 0` 显式跳过，与 `Program::draw` 已有跳过条件一致。
   - 新增 `layout_card_stroke(card, width) -> Option<(Rectangle, f32)>`：计算有效线宽 `min(requested, min(card.width, card.height) / 2.0)`，返回向内各收半个有效线宽的描边矩形与该线宽；空卡片、非正线宽或非有限线宽返回 `None`。上限取较短边的一半，可在对边至多相接的同时保留非退化描边路径。该共享规则供事项 51 复用。
2. **画布描边（`src/app/canvas.rs`）**
   - 卡片弱化边框（0.5）与主边框（1.0/2.0/2.5）改用 `layout_card_stroke` 返回的矩形和有效线宽。常规线宽仍绘制居中描边；当对边已相接时改为卡片内填充，亚像素线宽改为按覆盖率着色的卡片内边缘带，避免 tiny-skia 抗锯齿外溢。预览图与图钉在卡片内保留半像素光栅安全边距，避免图片坐标向下截断后覆盖边框。颜色、绘制顺序、滚动条与缓存键不变。
   - 空交集沿用现有非正尺寸 `continue`；命中由 `hit_test` 同步跳过。拖动、右键、条带与滚动条仍走既有入口，不改变事项 43 优先级。
3. **逻辑回归（`src/layout/tests.rs`、`src/app/interaction_tests.rs`）**
   - `layout` 测试覆盖：最大化四边分别越界与全越界夹紧、自定义较小窗口、空交集、负坐标、横向/纵向布局、相邻屏、普通窗口跨屏、任务栏四向留白、条带预留与滚动后的画布，以及描边内收和极小矩形限宽。
   - `interaction` 测试通过 `LayoutCanvas::hit` 与事件入口验证夹紧后边界外不命中、边界内可命中、空交集不命中；从可见边缘按下时仍以原始窗口 `rect` 计算抓点，并保持真实坐标/撤销路径不受影响。
4. **合成像素（`src/app/menu_tests/rendering/`）**
   - 新建布局边界合成测试模块，复用 tiny-skia 渲染 `App::layout_view()`。与无窗口基线比较差异包围盒，确认所有变化像素落在夹紧卡片内，并分别确认上/下/左/右边带都有边框像素；覆盖浅/深主题与 1.0/1.5 等显示比例。
   - 对完全空交集确认与基线逐像素一致；对极小卡片确认描边变化仍限制在卡片矩形内，并检查边界外命中为空。

## 验证与交付

- 先补失败测试，再实现共享几何与画布描边，最后跑定向测试、`cargo fmt --check`、`git diff --check`、`cargo test --locked`。
- 所有隔离测试与子进程使用 `target` 下独立临时 `LOCALAPPDATA`/`APPDATA`；单独运行与事项相关的 ignored 合成/私有桌面测试并记录实际 passed/passed-ignored/failed 数量。
- 提交分三段：先提交初始 Spec/计划/任务与 changelog 文档；再提交代码与测试；验证完成后单独提交验证记录到 `tasks.md`。推送前重新 `git fetch origin main`，若前进则普通 merge 并复跑检查，最后普通推送到 `origin`。
