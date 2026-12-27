# 任务：排除规则与预览隐私

对应需求 `spec.md` 和设计 `plan.md` · 20261228-030000-exclusion-privacy

## 增量 1：规则模型与过滤

- [x] T01 [AC1, AC2, AC4] 实现 `ExclusionRule` 解析、匹配与窗口枚举过滤。
- [x] T02 [AC1, AC4] 单元测试覆盖程序/标题匹配、无效规则与大小写不敏感。

## 增量 2：隐私模式与设置中心

- [x] T03 [AC3] 隐私模式清空缓存、停止抓取并持久化。
- [x] T04 [AC1–AC4] 设置中心规则编辑与隐私开关；执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `942eefe24c428dd397c499a47d8b5b0339806471`。
- 本地验证：`cargo fmt --check`、`cargo test --locked -q`（73 passed, 9 ignored）、`cargo test --locked -- --ignored --test-threads=1`（9 passed）、`cargo build --release --locked`、`git diff --check`、`check-specs.ps1`（4 specs, 8 fragments）全部通过。
- 未测：真实排除窗口与隐私模式切换的真机交互、Windows 10 ARM64、真实设置持久化跨重启。
