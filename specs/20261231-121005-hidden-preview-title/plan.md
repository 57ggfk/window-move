# 实施方案

1. 核对基线 `ff96ed5` 的两视图占位绘制、标题来源、图标缓存、状态文案与现有渲染夹具，先提交本 Spec/plan/tasks。
2. 在 `src/app/preview/placeholder.rs` 增加完全隐藏专用绘制入口：复用主题表面、边框、图标缩放与矢量回退，按可用宽度测量并省略标题，将图标与标题作为整体垂直居中。
3. 在 `src/app/preview.rs` 移除 `Source::Hidden` 的状态文案并集中标题回退；在 `src/app/list.rs` 与 `src/app/canvas.rs` 仅在完全隐藏来源传入标题，并把隐藏标题纳入布局缓存键。
4. 补充合成像素、几何、回退与状态测试，覆盖两视图、三语、深浅色、缩放、长标题和缓存刷新；保持现有普通/毛玻璃/最小化/紧凑/隐藏面板断言。
5. 在隔离临时 `LOCALAPPDATA`/`APPDATA` 下执行与本改动直接相关的定向测试、`cargo fmt --check` 和 `git diff --check`，记录真实结果与未验证项。
6. 按文档、代码/测试、验证记录分别提交英文 Conventional Commits，再普通推送分支；不创建 PR、不合并、不发布。
