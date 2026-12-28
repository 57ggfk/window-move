# 任务：两种视图直接移动

对应需求 `spec.md` 和设计 `plan.md` · 20261228-033000-two-view-direct-move

## 增量 1：列表跨屏拖放与空屏落点

- [x] T01 [AC1, AC4] 列表卡片拖动进入 `Drag` 状态，按目标屏幕居中落点，支持空屏分组与无效区域保护。
- [x] T02 [AC1] 拖动与空屏落点复用 `last_move` 单次撤销；滚动与菜单世代保护避免误触。

## 增量 2：视图方向与滚动证据

- [x] T03 [AC2, AC3] 两种视图共用自动/竖向方向设置并持久化；列表拖动期按方向排列并保留窄窗滚动与右键菜单。
- [x] T04 [AC1–AC4] 执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `48ba5a528b6b70b6828ac3f140ecbc15684dcc9f`。
- 本地验证：`cargo fmt --check`、`cargo test --locked -q`（80 passed, 9 ignored）、`cargo test --locked -- --ignored --test-threads=1`（9 passed）、`cargo build --release --locked`、`git diff --check`、`check-specs.ps1` 全部通过。
- 未测：真实多显示器桌面的鼠标拖拽手感、窄窗到底与菜单位置真机交互、Windows 10 ARM64。
