# 设计：列表视图自适应跨屏拖拽选屏面板

对应需求 `spec.md` · 20261229-213859-adaptive-drag-targets

## 交付边界

基线 `origin/main` = `9d1688b61b44fca308e270950052a178bf8662c2`（已合并 #31/#32），分支 `57ggfk/adaptive-drag-targets`，目标 `main`。并行事项 30/31/32 已入主线；本任务独立抽出 `src/app/list_drag.rs`，仅对 `src/app/{mod,drag,input,list,update,interaction_tests}.rs` 与三语资源做最小接线。

## 现状与选择

`InputLayer` 已在 4px 阈值后捕获整窗 `ListDragMove` / 左键释放 / Esc / 右键 / 失焦；原 `list_view` 将 `self.screens` 铺满整个列表区域。改为在 `list_view` 中保留底层滚动列表，仅在 `drag.list && drag.moved && screens.len() > 1` 时叠加 `list_drag::panel`。面板通过 iced `stack` 定位，不覆盖 `row![main, side]` 的右侧 220px 操作栏。

`list_drag.rs` 纯函数为布局与命中单一真相：
- `layout(area, screens)`：按物理中心坐标的上下/左右关系分组；2 屏宽取左右、窄取上下；3 屏优先 3 或 2+1；4 屏 2×2；5 屏 3+2 或 2+2+1；6 屏 3×2 或 2×3；更多屏按物理朝向成行并换行。卡片宽 140–300 逻辑像素、间距 12、圆角 8，编号 28–36，空间不足时自动换行，末行居中。
- `card_geometry(area, layout, index)`：返回每张卡片矩形与内部屏幕示意矩形；用 `Screen::work_rect.unwrap_or(rect)` 作为工作区基准，按真实物理宽高比绘制屏示意，负坐标通过减去工作区原点归一化。
- `hit_test(layout, point)`：仅卡片命中返回 `ScreenTarget`；面板外与卡片间隙均返回 `None`，松手即安全取消。
- `window_footprint(window_rect, work_rect, canvas)`：在来源卡片内按真实相对位置与比例绘制绿色实线矩形，并裁剪到卡片内。
- `drop_preview(window_rect, screen)`：与 `win32::move_window_to_screen` 相同的居中公式 `screen.rect.left + (screen.rect.width() - width) / 2`，按工作区到卡片示意比例绘制蓝色虚线落点。

状态与交互：
- `Drag` 增加 `panel` 不可变快照（`origin`、列表可用区域、屏列表快照、来源句柄集合），一旦超过阈值即锁定位置，避免弹出即误投；屏幕列表变化或 `DesktopScreensChanged` 立即取消拖动。
- 悬停消息 `ListDragHover(Option<ScreenTarget>)` 更新 `Drag::hover`；`ListDropTarget(screen)` 在重新校验屏幕集合与悬停目标后，单窗走 `Command::MoveToScreen`，多选走 `preview_batch_move(screen)`（批量预览确认与撤销逻辑保持原样）；`ListDragEnd` / `Blur` / `ViewChanged` / `Refresh` 均安全清除。
- 背景柔化：在面板外叠加 `theme.palette().background.scale_alpha(0.62)` 的半透明层，降低底层列表文字干扰，不使用截图或阻塞操作；面板内卡片采用 `iced_cube::theme::Tokens::of` 的 popover / success / primary 色，沿用 `radius::LG`、`space::MD`。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked`、`cargo test --locked -- --ignored --test-threads=1`、`cargo build --release --locked`、`git diff --check`；子进程与测试使用独立临时 `LOCALAPPDATA`。
- 新增模块单元与输入层测试覆盖布局、命中、负坐标、混合 DPI、主屏与来源重合、空目标、批量预览与取消；`WM_UI_SHOTS` 输出同尺寸前后截图矩阵。
- 回退：仅还原本分支提交；共享视图与 Win32 操作层保持原语义。

项目原则例外：无。
