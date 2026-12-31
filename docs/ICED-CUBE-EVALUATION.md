# iced-cube 接入评估

2026-12-23 · Windows 11 · 基线 `5315b3a` · [评估 Spec](../specs/20261223-125220-iced-cube-evaluation/spec.md)

> **状态说明（2026-12-31）**：本报告记录评估当时的隔离试验，不代表当前依赖状态。主线随后已由[控件 Spec](../specs/20261223-134843-iced-cube-controls/spec.md)正式接入 `iced-cube = "=0.0.28"`，关闭默认特性并启用 `toggle-group`、`context-menu`、`toolbar`、`button`、`input`、`switch`、`select`、`radio`；现行清单见 [`Cargo.toml`](../Cargo.toml)。下文“正式包没有增加依赖”“生产接入未决”等只描述 2026-12-23 的评估阶段。

**评估当时的结论：技术可行，建议按需试用，不建议全面替换。** 最有价值的是能绑定窗口身份的列表右键菜单。只为把视图开关改成两个互斥选项，优先复用 iced 按钮和当前 `ViewMode`；如果确定要做菜单及后续多组控件，再一起引入。评估当时正式包没有增加依赖。

## 成本实测（仅 `toggle-group` 与 `context-menu` 试验）

同一台机器、Rust 1.100.1、Release `opt-level = 2`，基于相同源代码。试验只替换视图开关并包装列表卡片，菜单项为最大化、还原，动作仅写入状态栏。试验版本不含新 Canvas 菜单。

| 指标 | 基线 | 双组件试验 | 差异 |
| --- | ---: | ---: | ---: |
| Release EXE 字节 | 7,386,112 | 9,539,584 | +2,153,472，约 2.05 MiB（29.2%） |
| Cargo.lock 包记录 | 343 | 367 | +24，含 iced-cube 自身 |
| iced / 渲染器 | 0.14.0 / tiny-skia | 0.14.0 / tiny-skia | 单一 iced，未切换 wgpu |
| 通过的单元测试 | 10 | 12 | 新增两项仅在试验副本 |

这是评估当时两个控件和适配代码的合计增量，不是单控件成本、当前安装包体积或运行内存。构建复用了缓存，不能据此比较冷构建时间。没有测启动耗时、帧率和常驻内存，不能据此承诺缩放会更流畅。后续启用的八项特性范围和业务规模均已变化，未重新做完整的体积/性能归因。

## 试验方法和证据

在忽略的 `target/iced-cube-probe/` 复制基线的 `src/`、清单与锁文件，将二进制改名为 `cube-probe`。保留 iced 特性，在副本的 dependencies 中追加：

```toml
iced-cube = { version = "=0.0.28", default-features = false, features = ["toggle-group", "context-menu"] }
```

- 将 `toggle_group::State::single` 初始化为列表、布局，设置 `required(true)` 和 Outline 样式。启动参数与点击都要同步 `ViewMode`，不要让组件状态成为另一个事实来源。
- 给每张列表卡片包装 `context_menu::keyed`，共享一份菜单状态，键为 HWND。将 `Activated(action)` 和 `target()` 写入状态栏。测试以模拟键 11、22 连续打开，激活只命中 22；再打开 11、关闭、发送迟到激活，结果不变。另一项测试依次选列表、布局、布局、列表，始终单选且对应应用视图。
- 本机试验副本可按下列命令复查。副本和测试不随仓库发布，全新检出需先按上述步骤建立试验；首次构建允许副本更新锁文件。

```powershell
cargo build --release --locked
$manifest = 'target/iced-cube-probe/Cargo.toml'
cargo build --manifest-path $manifest --target-dir target --release
cargo tree --manifest-path $manifest --locked --prefix none
cargo test --manifest-path $manifest --target-dir target --release --locked
Get-Item target/release/window-move.exe,target/release/cube-probe.exe | Select-Object Name,Length
```

试验版 `gui` 和 `layout` 均出现响应中的管理器窗口并以 0 退出。未验证物理点击、中文排版、滚动后的弹层位置、真实系统动作、Windows 10 或混合 DPI。状态测试不等于端到端验收。

## 收益与边界

| 部位 | 可获得的能力 | 仍由项目负责 |
| --- | --- | --- |
| 视图和方向 | 单选分段控件，明确哪一项生效 | 启动视图同步、重复点击、隐藏无关选项、窄屏换行 |
| 列表菜单 | 每行共享同一菜单，动作可追溯到键；可复用子菜单 | 右键时同步选中，动态生成目标屏幕，刷新或目标消失时关闭；执行前复核窗口身份，不能只信缓存 HWND |
| 布局菜单 | 复用菜单外观和命令模型 | Canvas 是一个控件，不是若干独立卡片。按绘制逆序命中，转换滚动与缩放坐标，冻结本次目标，防止菜单操作穿透成拖动 |
| 工具栏、输入与主题 | 多处使用后可统一样式和交互 | 需核对中文字体、明暗主题、键盘焦点和图标授权。不要仅为换皮迁移所有控件 |
| 缩略图和真实窗口 | 不改变现有接口 | PrintWindow 清晰度、卡顿、置顶、跨屏 DPI、Win32 权限仍需分别解决 |

组件库是 iced 之上的控件集合，不是 Windows Shell 扩展。它不会给任务栏或其他程序的标题栏添加菜单。使用普通 iced 自绘分段按钮可避免新包，但自行实现菜单还要维护越界定位、取消、焦点和事件拦截。若列表出现性能问题，先量化窗口数量和布局开销，不预先引入虚拟列表。

## 分阶段决策（评估当时）

以下是单人熟悉项目、已有双屏测试环境、沿用当前动作层的工程估算，含开发和对应测试，不含现有 P0 修复、等待设备或大规模改版。

| 增量 | 估算 | 合入门槛 |
| --- | ---: | --- |
| 组件适配与视图切换 | 0.5–1 人日 | 默认及布局启动、反复点击、窄屏与中文正常 |
| 列表右键菜单 | 1–2 人日 | 右键非选中行、滚动后打开、Esc/点外关闭、目标消失、移动子菜单；只操作专用测试窗 |
| 布局菜单（独立决策） | 2–3 人日 | 先完成[重叠命中修复](../specs/20261223-125834-window-interactions/spec.md)，再验证搜索前置、负坐标、纵向滚动、混合 DPI 和不触发拖动 |

前两项合计约 1.5–3 人日；含布局菜单共约 3.5–6 人日。若只需要分段切换，不值得单独承担本次体积增量。采用时用薄适配层转换消息，保留面板和原生操作入口。若出现错窗操作、无法取消、缩放明显回退或体积不被接受，停在上一阶段；完全撤回时移除适配和依赖，恢复对应锁文件变更，重新验证两种启动路径。

## 依赖依据

核对发布包 [iced-cube 0.0.28](https://crates.io/crates/iced-cube/0.0.28) 的 `.cargo_vcs_info.json`、[Cargo.toml](https://github.com/sam-ruff/iced-cube/blob/636d0d63a5b93ea86b3fef44bdcd6857368086ef/crates/iced-cube/Cargo.toml)、[README](https://github.com/sam-ruff/iced-cube/tree/636d0d63a5b93ea86b3fef44bdcd6857368086ef) 与 [API 文档](https://docs.rs/iced-cube/0.0.28/iced_cube/)。

默认包含 full、X11、Wayland、thread-pool。隔离试验关闭默认特性，只启用 `toggle-group` 和 `context-menu`；当前正式接入继续保持 `default-features = false`，并扩展到 `Cargo.toml` 所列八项特性。即使只选两项，也会启用 iced 的 svg 和 advanced，带入 resvg、usvg、lucide-static-svg 等包。上游声明 1.0 前可能有破坏性变化，当前精确锁定 `=0.0.28`，升级时单独回归。组件库为 MIT 或 Apache-2.0，Lucide 图标为 ISC；分发时核对并保留适用的第三方声明。
