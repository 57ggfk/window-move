# 设计：三语界面

对应需求 `spec.md` · 20261228-023700-i18n

## 交付边界

基线 `origin/main` = `e86e3ab176ed08a5804534b4d5bbcd1a5fa608f5`，工作分支 `feat/i18n`，PR 目标 `main`，关联路线图 R4.3。与 R4.2（`feat/theme-mode`）并行，合并前需解决设置中心与 `App` 字段冲突。

## 现状与选择

新增 `src/i18n.rs`：`Language` 枚举（`ZhCn`/`ZhTw`/`En`）、`resolve(mode, system_lcid)` 纯函数、`tr(language, key)` 与三语静态字典。字典以英文为基准，简中/繁中逐键覆盖，缺失键回退英文。

`src/win32/language.rs` 用 `GetUserDefaultUILanguage` 读取系统 LCID；读取失败回退英文。`App` 持有 `language_mode` 与 `language`，通过 `App::tr(key)` 取词；`view.rs`、`menu.rs`、`update.rs` 与 `commands.rs` 的用户可见文案改为字典键。第三方窗口 `title`/`program`、CLI 输出和错误底层 `io::Error` 文本保持原样。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 单元测试覆盖语言解析、三语键完整性与英文兜底。
- 真机待验：简中/繁中/英文/日文 Windows 显示语言、窄窗布局、Windows 10、ARM64。
- 回退：还原本分支改动，并将 `settings.txt` 的 `language=` 设为 `system`。

项目原则例外：无。
