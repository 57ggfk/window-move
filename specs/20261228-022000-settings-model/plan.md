# 设计：设置模型与设置中心底座

对应需求 `spec.md` · 20261228-022000-settings-model

## 交付边界

基线 `origin/main` = `da04e738ebc8977a60455091abceb30ad4a21db7`，工作分支 `feat/settings-model`，PR 目标 `main`，关联路线图 R4.1。

## 现状与选择

当前 `src/global_hotkey_config.rs` 仅读写 `toggle=` 与 `move_foreground=`，设置中心仅两个输入框。新增 `src/settings.rs` 作为统一模型与持久化层，迁移 `global_hotkey_config` 的调用到 `settings::Settings`，保留 `global_hotkey.rs` 的解析/规范化逻辑。

配置仍使用 `%LOCALAPPDATA%\Window Move\settings.txt`，采用 `key=value` 行格式，新增 `theme=`、`language=`、`startup=`、`exclude_rules=`、`thumb_mode=`、`layout_direction=`；忽略未知键与非法值，映射回默认值。写入使用同目录临时文件 + `std::fs::rename`，替换失败时清理临时文件并返回错误。

设置中心从 `Settings` 初始化输入与偏好，快捷键保存调用 `win32::register_global_hotkey` 后整份保存；视图偏好直接写模型并保存；“恢复默认”在注销冲突快捷键后写入默认配置并刷新输入框。

## 验证与回退

- `cargo fmt --check`、`cargo test --locked -q`、隔离桌面测试、`cargo build --release --locked`、`git diff --check`、规范检查。
- 单元测试覆盖解析、非法回退、序列化往返、恢复默认、原子写入与不含截图/坐标。
- 真机待验：重启后偏好保留、Windows 10、ARM64。
- 回退：还原本分支改动。

项目原则例外：无。
