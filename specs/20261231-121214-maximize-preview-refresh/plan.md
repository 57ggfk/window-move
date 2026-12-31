# 实施方案

1. 先写会失败的合成回归，固定现状：`apply_placement` 对本地最大化/还原立即发起抓取，系统动画期间抓取失败或返回中间帧后不再重试；同时覆盖旧帧失效、目标窗口定向、其他窗口不受影响、迟到帧拒绝。
2. 在 `src/app/tracking.rs` 的 `apply_placement` 中记录状态是否变化（`win.state != placement.state`），把本地状态变化与外部变化、拖动一样交给 `PreviewCache::defer`：立即移除不兼容的旧请求/旧帧，登记 settling 并置 recheck，不再在动画期间直接 `request_previews`。
3. 保持 `PreviewCache::defer` 与 `check_previews` 的现有语义：静默期后仅对 settling 目标调用 `request_previews_with(Some(hwnd), Refresh::Automatic)`；普通来源失败继续回退图标占位，不新增无限重试；Hidden/Icon、置顶、最小化与普通跨屏/模板移动保持原路径与抓取次数。
4. 更新受影响的跟踪单测（最大化/还原不再同帧产生新请求，而是先 `defer` 再在 `check_previews` 后产生），并补充隔离私有桌面真窗回归，覆盖最大化、还原、跨屏、置顶、隐私完全隐藏、最小化与失败回退及迟到帧。
5. 先提交 Spec/plan/tasks 文档，再提交代码与测试；运行定向测试、`cargo fmt --check`、`git diff --check`，普通推送分支并核对远端头 SHA；不创建 PR、不合并、不发布。
