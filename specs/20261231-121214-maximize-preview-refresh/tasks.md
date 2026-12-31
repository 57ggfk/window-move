# 事项 57 执行记录

- [ ] 核对基线 `ff96ed5` 的工具栏最大化/还原路径、`apply_placement`、`PreviewCache::defer`/`check_previews`、`PreviewReady` 与 `capture_window` 帧一致性检查。
- [ ] 先写失败回归：本地最大化/还原立即失效旧帧并只等待目标窗口静默重抓，迟到旧尺寸帧被拒绝，其他窗口不受影响。
- [ ] 修改 `apply_placement` 让本地窗口状态变化走 `previews.defer`，不新增全量刷新或无限重试。
- [ ] 覆盖置顶、跨屏、完全隐藏、最小化与失败回退的合成回归，并运行隔离私有桌面真窗回归。
- [ ] 运行相关定向测试、`cargo fmt --check`、`git diff --check`，记录真实结果与未验证项。
- [ ] 先提交文档再提交实现，普通推送分支并核对远端头 SHA。
