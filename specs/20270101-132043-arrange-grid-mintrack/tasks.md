# 任务 · 20270101-132043-arrange-grid-mintrack

证据位于本次工作树的 `target/template-fill-evidence/`，下列日志均相对于该目录。测试在 Windows 11 私有桌面以临时 `LOCALAPPDATA`/`APPDATA` 与 `CreateDesktopW` 隔离环境、单线程运行。

- [x] T01 [AC1, AC4] 私有桌面实窗复现四种网格模式的 `blocked`，确认根因是 `arrange_size` 把 `WM_GETMINMAXINFO` 的 `LRESULT`（正常为 0）误当失败标志。
- [x] T02 [AC1, AC2] 修复 `arrange_size`：发送前清零 `GetLastError`，仅在 `read==0` 且错误为 `1457`/`1460` 时退化为固定尺寸；补私有桌面回归 `desktop_arrange_grid_modes_confirm_for_ordinary_resizable_windows`，验证四种网格模式 `blocked` 为 `None`、确认可用。
- [x] T03 [AC3] 全量 `cargo test --locked` 通过，层叠只移动不缩小、模板铺满、固定窗对齐、最大化还原与居中回归均不回退。
- [x] T04 [AC4] 修复后私有桌面实窗回归通过，修复前四种网格模式确认被禁用、修复后可用。
- [x] T05 [AC5] `scripts/check-specs.ps1`（59 spec、72 碎片）、`cargo fmt --check`、`git diff --check`、全量 `cargo test --locked`（397 通过）、`cargo build --release --locked` 全部通过。

## 证据

记录命令、平台、实际结果和未测项，在对应测试执行后补齐。
