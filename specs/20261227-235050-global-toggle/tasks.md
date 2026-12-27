# 任务：全局唤出与隐藏及单实例唤回

对应需求 `spec.md` 和设计 `plan.md` · 20261227-235050-global-toggle

## 增量 1：绑定与单实例底座

- [x] T01 [AC1, AC2] 实现 `RegisterHotKey` 消息窗口、命名互斥体和重复启动通知。
- [x] T02 [AC3] 实现绑定解析、配置持久化、冲突检测与停用。

## 增量 2：界面与回归

- [x] T03 [AC1, AC3, AC4] 接入设置中心、全局唤出/隐藏和快捷键输入保护。
- [x] T04 [AC1–AC4] 执行格式、常规测试、隔离桌面测试、发布构建和差异检查。

## 证据

- 基线：`origin/main` = `c0f6aedbfb3a24c0a36f7c289dd873f8549b035c`。
- `cargo fmt --check`、`cargo test --locked -q`：58 通过、0 失败、5 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，5 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`：通过。
- 未测：真实物理键盘全局快捷键、实体双屏鼠标所在屏唤出、热插拔、Windows 10、ARM64；无本机独立热键冲突负例测试（占位符注入导致该测试移除，实际冲突由 `RegisterHotKey` 返回错误并提示）。
