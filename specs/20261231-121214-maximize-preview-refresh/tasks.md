# 事项 57 执行记录

- [x] 核对基线 `ff96ed5` 的工具栏最大化/还原路径、`apply_placement`、`PreviewCache::defer`/`check_previews`、`PreviewReady` 与 `capture_window` 帧一致性检查。
- [x] 先写失败回归：本地最大化/还原立即失效旧帧并只等待目标窗口静默重抓，迟到旧尺寸帧被拒绝，其他窗口不受影响。
- [x] 修改 `apply_placement` 让本地窗口状态变化走 `previews.defer`，不新增全量刷新或无限重试。
- [x] 覆盖置顶、跨屏、Glass/Hidden、最小化与失败回退的合成回归，并运行隔离私有桌面真窗回归。
- [x] 运行相关定向测试、`cargo fmt --check`、`git diff --check`，记录真实结果与未验证项。
- [x] 提交实现，普通推送分支并核对远端头 SHA。

## 真实验证记录

2026-12-31：

- 定向合成回归：10/10 通过，覆盖本地最大化/还原、目标化抓取、兄弟窗口代次不变、迟到帧拒绝、Glass、Hidden、置顶、最小化恢复与跨屏。
- 隔离私有桌面新增回归：2/2 通过（`CreateDesktopW`、临时 `LOCALAPPDATA`/`APPDATA`），覆盖工具栏最大化/还原、置顶、完全隐藏、最小化、权限失败回退及动画期间不抓取。
- 隔离私有桌面既有相关回归：6/6 通过，覆盖双视图自动刷新、双击恢复/旧目标刷新、缩放/紧凑图标刷新、Glass 稳定等待与撤销、Glass 拖动兼容帧、布局菜单旧目标。
- `cargo test --locked --no-run`、`cargo fmt --check`、`git diff --check` 通过；未运行全量测试或完整桌面/渲染矩阵。
- 未验证项：物理多显示器上的跨屏真窗抓取与人工观察真实交互桌面；跨屏由合成回归覆盖，私有桌面测试在单屏环境运行。
