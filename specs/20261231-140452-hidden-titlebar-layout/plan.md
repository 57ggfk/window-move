# 实施方案

1. 核对基线 `5430afb` 的正常占位标题栏几何、事项 60 隐藏占位、两视图调用点与现有渲染测试，先提交本 Spec/plan/tasks、更新使用说明并添加两行变更说明。
2. 在 `src/app/preview/placeholder.rs` 抽出正常/隐藏共享的标题栏与图标绘制 helper，新增布局卡片隐藏占位绘制：复用原卡片结构与标题栏几何，在标题栏内垂直居中放置图标和省略后的标题，不绘制骨架条与状态文案。
3. 在 `src/app/canvas.rs` 让布局完全隐藏卡片走标题栏隐藏路径并为置顶图钉预留标题宽度；`src/app/list.rs` 保持隐藏缩略图现有居中行为与 `PlaceholderCanvas` 接口不变。
4. 补充布局隐藏标题栏几何与合成像素测试、列表隐藏居中回归，以及正常/毛玻璃/紧凑行回归，覆盖深浅色与缩放。
5. 在隔离临时 `LOCALAPPDATA`/`APPDATA` 下运行直接相关的定向测试、`cargo fmt --check` 和 `git diff --check`，记录真实结果与未验证项。
6. 分别提交文档、实现/测试与验证记录（英文 Conventional Commits；不 push、不建 PR、不标签发布）。
