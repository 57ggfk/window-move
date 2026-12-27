# 任务：整理候选池并重新排序路线图

对应需求 `spec.md` 和设计 `plan.md` · 20261227-225050-roadmap-reprioritization

## 增量 1：统一排期文档

- [x] T01 [AC1] 逐项核对原候选池，列出并入、已具备或搁置归属。
- [x] T02 [AC2, AC3] 重写 `docs/ROADMAP.md` 与 `docs/TASK_PLAN.md`，保持阶段/状态一致。

## 增量 2：规范与证据

- [x] T03 [AC4] 新增变更碎片与 Spec/Plan/Tasks，检查无本机绝对路径或私有规则。
- [x] T04 [AC1–AC4] 执行 `scripts/check-specs.ps1` 与 `git diff --check`，记录结果。

## 证据

- 基线：`origin/main` = `c0f6aedbfb3a24c0a36f7c289dd873f8549b035c`；PR #13 为 OPEN，状态按“待合入”记录。
- 项目规范叠加层的 `scripts/check-specs.ps1`：`Checked 4 specs and 8 changelog fragments.`，退出码 0。
- `git diff --check`：退出码 0；已逐项核对原候选池归属并确认 PR #13 标记为待合入。
- 未测：本轮仅文档变更，无代码或真机验证。
