# 设计：事项 38 忽略管理规则与快速排列范围

对应需求 `spec.md` · 20261230-004517-ignore-arrange-scope

## 基线

`57ggfk/integration-suite` 基于 `origin/main` = `9c49c6519a7c5a1a17de8a369f26893f4920b593`，先交付事项 37 提交 `3d95ebf`。本事项在同一公共分支和唯一工作树串行实现，不另开分支或工作树。

## 忽略管理

1. 将 `src/exclusion.rs` 迁移为 `src/ignore.rs`：
   - `IgnoreRule::{Program, Title, Window}`；`program:` / `title:` 保持大小写不敏感子串匹配，`window:<program>|<title>` 按程序和完整标题精确匹配。
   - `parse_rules`、`serialize_rules`、`is_ignored`、`rule_for_window`、`rule_for_app` 作为唯一规则解析与构造入口。
2. `Settings` 字段改为 `ignore_rules`；解析同时接受 `ignore_rules=` 和旧 `exclude_rules=`，序列化只写 `ignore_rules=`，旧配置首次保存即完成迁移。
3. `App` 持有 `ignore_input` / `ignore_rules`。设置中心列出规范化规则和逐条「取消」按钮，保留输入框保存/清空；新增消息 `RemoveIgnoreRule`、`IgnoreWindow`、`IgnoreApp`。
4. 右键菜单加入不可激活的「更多操作」父项，子菜单含「忽略此窗口」「忽略此应用」。处理前按目标句柄、PID 和当前模型复核；规则去重后保存并立即从内存模型移除匹配窗口，失败保留原状态并提示。
5. `refresh`、桌面 watcher、预览抓取、命令校验和撤销校验全部改用 `ignore_rules`；由于模型只保留未忽略窗口，列表、布局、搜索、批量和快速排列自动共享同一过滤结果。隐藏恢复模块不引入规则参数，继续按账本复核。

## 快速排列规划

在 `src/templates.rs` 增加纯函数 `plan_arrangement`：

- 输入：窗口模型、屏幕列表、模式（当前屏幕/已选窗口）、模板、活动句柄、已选句柄、目标屏幕。
- `CurrentScreen`：目标屏幕由活动窗口决定；只考虑该屏幕窗口，活动窗口优先，其余按句柄排序。
- `Selected`：按已选句柄顺序考虑；目标屏幕可显式指定，否则取活动选中窗口所在屏幕。不同屏幕的普通窗口可以参与并移动到目标屏幕。
- 每个候选分类为参与或跳过，跳过原因包括：已最小化、已最大化、已置顶、屏外/不相交、尺寸无效、窗口失效、目标屏幕空间不足。
- 移除 `MAX_ARRANGE_WINDOWS = 6` 截断。先对全部候选调用 `plan_arrange`；若模板因空间不足无法容纳，按稳定顺序取可容纳的最大前缀，其余窗口以「空间不足」列入跳过名单；少于两个可容纳窗口则拒绝。
- `plan_arrange` 仍使用现有工作区、最小尺寸和确定性几何；`Cascade` 保留原尺寸，`Stack`/`Tile` 按格位缩放。

## 预览、执行与撤销

- `App` 增加 `arrange_preview: Option<ArrangePreview>`；`ArrangePreview` 保存模式、模板、目标屏幕、参与窗口、跳过名单与目标矩形。
- 当前屏幕排列入口位于单窗侧栏与模板下拉菜单；已选窗口排列入口位于多选批量面板。预览面板列出目标屏幕、参与名单和跳过原因，已选模式提供目标屏幕按钮。
- 消息：`ArrangeCurrentPreview`、`ArrangeSelectedPreview`、`ArrangeScreen`、`ConfirmArrange`、`CancelArrange`。
- 确认前重新用当前模型和屏幕计算同一预览；参与身份、矩形、目标屏幕或跳过集合变化则取消并提示，避免移动过期目标。
- `win32::BatchMove` 增加 `require_normal` 与 `expected_monitor` 预检：排列执行要求全部参与窗口仍为普通、非置顶状态，移动后仍落在目标显示器且矩形一致。
- 复用 `win32::execute_batch` 的顺序移动、首项失败停止与整组 `UndoBatch`；排列状态复用批量失败文案，报告失败项和其后未执行数量。
- 快捷键与输入层把 `arrange_preview` 视为待确认预览：阻止移动/激活快捷键，Esc 先取消预览。

## 验证

- 纯函数：旧规则迁移、`window:` 规则、忽略过滤、当前屏幕/已选窗口规划、跳过原因、超过六个窗口、空间不足显式跳过、目标屏幕切换、确定性。
- 交互：右键菜单忽略动作、设置逐条取消、忽略后模型过滤、隐藏恢复不受规则影响、当前屏幕与已选窗口预览、确认前不移动、取消/Esc、过期预览拒绝、整组撤销。
- 隔离真窗：在私有桌面用测试自有窗口验证忽略规则不改变可见性、快速排列确认、整组撤销与部分失败。
- 渲染：三语与深浅色预览截图，比较执行前后窗口位置。
- 构建：`cargo fmt --check`、`git diff --check`、`cargo test --locked`、隔离 ignored 回归、`cargo build --release --locked`；所有测试/子进程使用临时 `LOCALAPPDATA` 与 `APPDATA`。

## 回退

仅回退本事项提交；保留事项 37 隐藏账本与恢复功能。旧 `exclude_rules=` 配置仍可被回退版本读取。
