# 设计：窗口布局模板与快速排列

对应需求 `spec.md` · 20261228-191030-layout-templates

## 交付边界

- 基线：`origin/main` = `849b09dab376dcb5d4da7dd8026488d29ec325c5`（含 PR #23）。
- 工作分支：`feat/layout-templates` → PR 目标 `main`。
- 关联：路线图 R5.4、事项 24；依赖 R2.4 单次撤销与 R3.3 屏外找回边界。

## 现状与选择

现有 `src/app/commands.rs` 通过 `Command::Run(target, command)` 对单个选中窗口执行移动与动作，撤销只保存 `Option<WindowPosition>`；`src/win32/actions.rs` 提供 `SetWindowPos` 与状态恢复，`src/win32/placement.rs` 提供 `capture_position`/`restore_position`；`src/app/menu.rs` 通过 `WindowMenu` 世代保护菜单，侧栏在 `src/app/view.rs`，工具栏在 `toolbar()`，文案在 `src/i18n.rs`。

备选方案：直接调用 Win32 `CascadeWindows`/`TileWindows`，或引入 PowerToys FancyZones 式 zone 配置。前者会激活窗口并隐式决定目标集合，难以保证单次撤销和身份复核；后者超出 R5.4 范围并引入持久化。因此选择新增纯计算模块 `src/templates.rs`（无 Win32/iced 依赖），由 `src/win32/templates.rs` 逐窗执行并通过扩展的批量撤销记录接入 `commands.rs`。

参考链接（选型核对）：

- Microsoft Learn `CascadeWindows` / `TileWindows`：`https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-cascadewindows`、`https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-tilewindows`（MDITILE_HORIZONTAL/VERTICAL 语义及窗口激活副作用）。
- Microsoft PowerToys FancyZones：`https://github.com/microsoft/PowerToys/tree/main/src/modules/fancyzones`（自定义 zone 与工作区管理，非一次性模板）。
- komorebi：`https://github.com/YaLTeR/komorebi`（常驻平铺窗口管理器，需持续接管窗口）。

关键假设验证：`Cargo.toml` 保持零新增依赖；纯函数用确定性单测验证矩形与窗口选取；真机行为由 ignored 桌面测试创建 `STATIC` 测试窗，读取 `GetWindowRect` 与撤销前后对比核验。

## 增量设计

1. `src/templates.rs`：`LayoutTemplate`（单窗模板 7 项 + 快速排列 3 项）、`TemplateRect`、`plan_single`、`plan_arrange`、`select_arrange_windows`、`TemplatesError`。所有坐标基于 `Rect` 和 `Screen` 纯计算，工作区由 `Screen.rect` 内缩生成（与现有 `move_window_to_screen` 的可用区口径一致），确保不越界且最小 160×120。
2. `src/win32/templates.rs`：按 `WindowTarget` 逐窗 `IsWindow` + PID 复核，先 capture 全组 before 快照并规划，再按序 `SetWindowPos`（还原最大化/最小化前先拒绝，不自动改变状态）；全部成功后返回 `TemplateOutcome`，供 `commands.rs` 合并为一条撤销记录。全部失败不动任何窗口。
3. `src/app/commands.rs`：`Command::Template(Template)`；`last_move` 扩展为支持单窗与批量的撤销记录（保持 `last_move.is_some()` 语义与工具栏按钮、Ctrl+Z 一致）；屏幕变化仍清空撤销记录。
4. `src/app/menu.rs`、`view.rs`、`toolbar.rs`：右键菜单新增「布局模板」与「快速排列」两个子菜单（在「移动到屏幕」之后）；侧栏新增模板按钮组；工具栏新增模板循环按钮或下拉入口，两视图共用。目标屏幕显式标在菜单标题与侧栏标签中。
5. `src/i18n.rs`：补齐简中/繁中/英文全部新增标签、目标屏幕提示、失败与成功文案，三语一一对应。
6. 测试与文档：`src/templates.rs` 内单测、桌面 ignored 测试、`docs/ROADMAP.md`/`docs/USAGE.md`/`README.md`/`docs/README.md`/changelog 碎片。

## 验证与回退

| AC | 验证方式 | 失败信号 | 回退 |
| --- | --- | --- | --- |
| AC1–AC2 | `cargo test --locked` 纯函数/输入层测试 | 矩形越界、尺寸小于下限或等于旧值 | 从 `Command::Template` 入口断开 |
| AC3 | 批量撤销单测 + ignored 桌面测试 | 撤销后矩形不一致或只恢复部分窗口 | 清空撤销记录，恢复原 `WindowPosition` |
| AC4 | 既有菜单、滚动、预览与屏外测试回归 | 世代失效、预览缓存或屏外候选变化 | 保留旧行为，移除模板入口 |
| AC5 | 三语完整性单测 + 两视图输入层测试 | 任一语言缺键或视图不可达 | 补齐词条或隐藏入口 |
| AC6 | `cargo fmt --check`、`cargo test --locked`、`cargo build --release --locked`、`scripts/check-specs.ps1`、`git diff --check`、既有桌面/烟测命令 | 任一命令失败 | 回退本次提交 |

平台边界：仅 Windows 10/11 x64 本机验证；ARM64、多显示器混合 DPI 与真实鼠标手势列为未测项并写入 PR。
