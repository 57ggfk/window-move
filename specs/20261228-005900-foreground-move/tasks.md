# 任务：前台窗口全局移屏

对应需求 `spec.md` 和设计 `plan.md` · 20261228-005900-foreground-move

## 增量 1：双绑定与 Win32 分流

- [x] T01 [AC2, AC4] 扩展 `global_hotkey` / `global_hotkey_config` 支持双绑定与双通道；持久化两行配置。
- [x] T02 [AC1–AC4] 扩展 `single_instance` 独立注册/注销两个 ID，冲突分别提示并停用，退出释放全部资源。

## 增量 2：前台移屏与设置中心

- [x] T03 [AC1, AC3] 实现前台窗口验证、按鼠标所在屏移动、保持前台与撤销记录。
- [x] T04 [AC2, AC4] 设置中心双绑定界面、独立保存与校验；执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `a28508c7eb80b5e106f400a4155ea04b2a6ccbec`。
- `cargo fmt --check`、`cargo test --locked -q`：60 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：真实物理键盘两组全局快捷键、实体双屏鼠标所在屏移屏与前台保持、热插拔、Windows 10、ARM64、真实启动冲突负例。
