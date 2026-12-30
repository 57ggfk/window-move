# 事项 44 · 在设置中心录制全局快捷键

依据为 [issue #42](https://github.com/57ggfk/window-move/issues/42)、Astra 复核第 44 节及 2026-12-30 核对的 origin/main e623cf5383f19837af42d69e11bb085a49e744c2。

## 已核实

- src/app/view.rs:548–574、624–634 的 settings_panel 显示三个编辑框和保存按钮。src/app/mod.rs:232–236、267–275 将配置转为草稿，src/app/update.rs:162–173 在提交前就修改草稿。src/app/hotkeys.rs:34–97 失败时提前返回，显示可能偏离实际注册。
- src/global_hotkey.rs 的 HotKey::parse、to_storage、registration_id 和 flags 定义按键集合、规范化格式、组合 ID 和 MOD_NOREPEAT。src/settings.rs:267、308 区分关闭与格式错误。src/win32/single_instance.rs:235–291 的 Bindings::replace 先注册再保存，失败撤回新增注册。
- src/app/input.rs:232–340、454–480 在一批事件中同步处理菜单、查找和焦点。src/win32/single_instance.rs:116–132 独立投递 Pressed 与 Show。src/app/hotkeys.rs:99–128 按注册 ID 执行动作。src/app/a11y.rs 的 accessibility_tree 已有设置分组。

## 验收条件

- AC1 三个动作各有可聚焦的录制按钮，显示键帽、未设置或未生效及重试。简中、繁中、英文均有清楚的名称、状态、焦点和可用性。警告和状态栏显示可读键名。
- AC2 单击、Enter、Space 启动唯一录制。修饰键预览，首个有效组合直接保存。仅接受至少一个修饰键和可按 Windows VK 往返的字母、数字或已有命名键。过滤自动重复、保留组合和无法映射的输入。
- AC3 裸 Esc、失焦、开始 IME 组合、离开控件取消。Tab 和 Shift+Tab 取消并导航。裸退格、删除或清除按钮单独停用，保存 off。
- AC4 录制先于菜单、查找和应用快捷键，同批生效。已注册组合只作为候选，重复和过期消息无副作用。独立的 Show 仍可唤回管理器。
- AC5 查重覆盖未生效的配置并指出占用动作。注册或写入失败保留原配置和注册。旧配置、重启与恢复默认沿用现有格式。

## 推断与待验证

Windows 可能仅投递已注册组合的 WM_HOTKEY，且订阅和控件消息可能交错。需要验证双路径、迟到和取消。真实键盘布局、系统抢键、读屏及物理 DPI 的证据单列。
