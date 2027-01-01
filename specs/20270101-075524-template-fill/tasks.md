# 任务 · 20270101-075524-template-fill

证据位于本次工作树的 `target/template-fill-evidence/REPORT.md`，下列日志与图片均相对于该目录。测试在 Windows 11 10.0.26300 的私有桌面以临时配置、单线程运行；实机仅单屏 1643×813、96 DPI。

- [x] T01 [AC1–2] 复现小窗未铺满、混合批量被阻断与最大化套用失败。`red/tests.log` 的 3 项失败记录旧小窗保留 400 px、最大化单窗没有还原预览，以及混合批量遇到非普通窗直接阻断。
- [x] T02 [AC1–2, AC5] 实现几何与状态矩阵。`synthetic/tests.log` 中 10 项通过，覆盖奇数分割、负坐标、144 DPI、侧边任务栏、双屏逐窗计算、固定窗对齐、最小/最大跟踪尺寸与居中保留或超界收缩；`focused/tests.log` 中 50 项通过、5 项桌面测试按标记跳过。
- [x] T03 [AC3–4] 完成预览、确认、取消、三语、UIA 和撤销。`final/tests.log` 的私有桌面探针及 `final/preview-*.png` 覆盖单窗最大化还原预览、批量跳过原因、三语深浅主题、确认前不变、取消与整组撤销；`live/tests.log` 中 11 项私有桌面回归通过。
- [x] T04 [AC1–5] 完成私有桌面实窗采证、回归、文档与发布构建。`final/` 记录真实 Notepad、Explorer 与四扇夹具窗口在 7 个模板下的 63 张 PNG、56 份 CSV 和 7 次最小化跳过日志；`verification.log` 复核 7×4 组矩形、Z 序和撤销一致，包括固定窗、最大化还原、最小化跳过与混合批量。`full/tests.log` 中 392 项通过、92 项跳过、0 失败；`cargo build --release --locked` 成功（保留 3 条既有未使用警告）。`pwsh -NoProfile -File scripts/check-specs.ps1` 检查 58 份 Spec、70 个碎片，`cargo fmt --check` 与 `git diff --check` 通过。
- [ ] T05 [AC5] 物理多屏混合 DPI、负坐标或侧边任务栏的真实硬件组合，外部读屏器/UIA 客户端操作、真实键鼠自动化及 Windows 10/XP/Win7 原系统待人工验收；当前单屏实机覆盖与合成多屏结果已分别记录。
