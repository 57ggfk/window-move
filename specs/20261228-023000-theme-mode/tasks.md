# 任务：明暗主题

对应需求 `spec.md` 和设计 `plan.md` · 20261228-023000-theme-mode

## 增量 1：系统主题检测与调色板

- [x] T01 [AC1, AC2, AC4] 读取 Windows `AppsUseLightTheme` 并监听 `WM_SETTINGCHANGE`；主题模式持久化。
- [x] T02 [AC3] 定义 `ThemePalette` 与 `resolve` 纯函数，覆盖浅色/深色及单元测试。

## 增量 2：UI 接入

- [x] T03 [AC3] 列表、画布、占位图、选中与弱化色接入主题；画布缓存键加入明暗标志；不改动真实缩略图像素。
- [x] T04 [AC1–AC4] 设置中心主题切换；执行格式、常规测试、隔离桌面测试、Release 构建与规范检查。

## 证据

- 基线：`origin/main` = `e86e3ab176ed08a5804534b4d5bbcd1a5fa608f5`。
- `cargo fmt --check`、`cargo test --locked -q`：67 通过、0 失败、9 忽略。
- 隔离桌面测试：`cargo test --locked -- --ignored --test-threads=1`，9 通过、0 失败。
- `cargo build --release --locked`、`git diff --check`、规范检查（`Checked 4 specs and 8 changelog fragments.`）通过。
- 未测：真机 Windows 系统主题实时切换、深色下各控件可读性、Windows 10、ARM64。
