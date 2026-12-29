# 任务：列表视图自适应跨屏拖拽选屏面板

对应设计 `plan.md` · 20261229-213859-adaptive-drag-targets

- [x] T1 写 Spec/plan/tasks 与双语变更片段，核对基线、主树规则及参考源码。
- [x] T2 新增 `src/app/list_drag.rs`：自适应布局、命中、来源与落点几何、三语文案，并写红测试。
- [x] T3 接线 `App`/`InputLayer`/`list_view`：阈值后锁定面板、悬停高亮、松手/取消/批量预览。
- [x] T4 补齐单元、输入层与渲染矩阵回归，修复复现发现的问题。
- [x] T5 跑 fmt、locked 单测、隔离桌面回归、截图矩阵与 locked release，核对 diff。
- [x] T6 按允许时段普通推送本任务分支，向 main 开 PR 并等待 CI 通过可合并。
