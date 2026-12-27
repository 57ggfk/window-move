# 任务：设置模型与设置中心底座

对应需求 `spec.md` 和设计 `plan.md` · 20261228-022000-settings-model

## 增量 1：统一模型与持久化

- [x] T01 [AC1, AC3] 实现 `Settings`、解析/序列化、非法回退、原子写入与单元测试。
- [x] T02 [AC2, AC3] 迁移 `global_hotkey_config` 调用到统一模型，保持快捷键冲突校验与注册语义。

## 增量 2：设置中心与偏好持久化

- [x] T03 [AC2, AC4] 设置中心接入视图偏好与恢复默认；工具栏保持 6 项。
- [x] T04 [AC1–AC4] 执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `da04e738ebc8977a60455091abceb30ad4a21db7`。
- `cargo fmt --check`、`cargo test --locked -q`：63 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：真机重启后偏好保留、Windows 10、ARM64。
