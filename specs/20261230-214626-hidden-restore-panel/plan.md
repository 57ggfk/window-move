# 设计：事项 45 隐藏恢复面板

## 实施方案

1. 保留 src/hidden.rs 的旧账本编解码、HiddenId 与 observe，删除 fallback_rect、restore_rect 和专用几何助手。以 src/win32/hidden.rs 的 probe_hidden 做一次操作前复核，显示后再验身份及可见性。试验 SWP_SHOWWINDOW、SWP_NOACTIVATE、SWP_NOMOVE、SWP_NOSIZE 和 SWP_NOZORDER，按真窗结果定案。激活限托盘单项。
2. src/app/hidden.rs 的恢复按代次组批，报告包含已由外部显示的项和失败项，保存时同步选择、撤销和托盘。复用事项 46 的保存重试和终态隔离。去掉恢复路径的屏幕依赖，保留隐藏时采集和恢复后 DwmFlush。
3. src/app/view.rs 的浮层使用固定操作区和单一滚动区。按 HiddenId 跟踪勾选、焦点与异步图标，处理启动自动展开、对账删除和迟到结果。通过 src/app/input.rs、shortcuts.rs、update.rs 和 a11y.rs 对齐键盘与辅助功能语义。沿用 Cargo.toml 的 iced 0.14、现有 Win32 接口及三语资源。
4. 更新 docs/USAGE.md 的隐藏恢复段和 changelog.d。历史 Spec 的替代条款记在新 spec.md。

## 验证与回退

- 先用 src/app/menu_tests/hidden.rs:53,193,356 和 rendering/interaction.rs:315,337 验证旧行为差异，再补齐空态、单项、64 项、键盘、滚动、隐私、部分失败与旧账本覆盖。
- 父子进程隔离 LOCALAPPDATA 与 APPDATA，真窗只在独立非输入桌面运行。执行 cargo fmt --check、git diff --check、cargo test --locked，单列 ignored 执行结果与未测边界。
- 实现独立提交，可单独回退。账本格式沿用事项 46。
