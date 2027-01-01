# 任务 · 20270101-055324-arrange-rules

基线证据位于本次工作树的 `target/arrange-rules-evidence/REPORT.md`，下列日志与图片均相对于该目录。测试在 Windows 11 10.0.26300 的私有桌面以临时配置、单线程运行。

层叠溢出跟进证据位于 `target/cascade-overflow-evidence/REPORT.md`，截图与日志相对于该目录。

- [x] T01 [AC1–3, AC6] 对照 67945ed、git log、git blame、#24/#38/#66、微软 API、XP/Win7 任务栏、Snap 及 FancyZones 资料，历史和两份决策矩阵见 spec.md。
- [x] T02 [AC1–4] 采集五种旧版排列，复现越界与回读中断。old/tests.log 与十张前后图、red.log、red-options.log、red-checkbox/tests.log、red-constrained.log、red-order.log、first-min/tests.log、red-focus/tests.log 及 red-undo-order/tests.log 记录基线和失败断言。
- [x] T03 [AC1–2] 检查可调、固定、最小与最大跟踪尺寸、拥挤、目标屏和 DPI。focused-checked/tests.log 中 34 项通过。真实层叠以 32 px 递减错位，六窗前后与撤销 Z 序一致，见 final/tests.log 和 verification.log。
- [x] T04 [AC3–4] live-checked/tests.log 中 15 项通过，覆盖真实窗状态、预览、多选、撤销、鼠标及键盘组件事件、重载、恢复默认和失效。三语 UIA 逻辑树定向通过。final/preview-*.png 覆盖两种范围、四种勾选组合与深浅主题。
- [x] T05 [AC5–6] final/ 记录资源管理器、记事本和四扇夹具窗口。30/30 次目标矩形回读相符，5/5 整组撤销、7/7 记事本模板及撤销通过。full-checked/tests.log 中 378 项通过、88 项按标记跳过。使用、手测文档和双语变更记录已更新，check-specs、cargo fmt --check、git diff --check 与 cargo build --release --locked 通过。
- [ ] T06 [AC1–5] 物理多屏混合 DPI、XP/Win7 原版系统、外部读屏器与真实硬件键鼠待人工验收。
- [x] T07 [AC1, AC7] 更新层叠几何与批量回读：只移动不缩小，左上角限制在工作区，按公式压缩步长，极端数量钳制到右下内侧，仅无效工作区报错；补大窗、固定大窗、压缩、钳制与回读单元/集成测试。
- [x] T08 [AC2, AC4, AC7] 私有桌面实窗验证可调与固定大窗溢出屏幕且左上角在屏内、30 窗压缩步长、Z 序保持、整组撤销及既有最大化/最小化/混合五模式桌面测试。
- [x] T09 [AC5, AC7] 更新 Spec、手测清单与双语变更碎片；在 `target/cascade-overflow-evidence/REPORT.md` 记录命令、结果、截图路径与未验项。
