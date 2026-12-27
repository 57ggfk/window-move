# 任务：三语界面

对应需求 `spec.md` 和设计 `plan.md` · 20261228-023700-i18n

## 增量 1：语言解析与字典

- [x] T01 [AC1, AC2] 实现 `Language` 解析、Windows LCID 读取与三语字典及英文兜底测试。
- [x] T02 [AC2, AC3] `App::tr` 接入工具栏、设置中心、侧栏、屏外面板与右键菜单。

## 增量 2：提示与状态

- [x] T03 [AC1, AC3] 常见状态与错误提示接入字典，保留第三方标题与 CLI 输出。
- [x] T04 [AC1–AC4] 执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `e86e3ab176ed08a5804534b4d5bbcd1a5fa608f5`。
- `cargo fmt --check`、`cargo test --locked -q`：67 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：真机简中/繁中/英文/日文 Windows 显示语言、窄窗文案布局、Windows 10、ARM64；部分历史状态/错误文案仍待后续统一接入字典。
