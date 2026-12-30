# 实施计划

1. 在 src/app/menu_tests/batch.rs 通过 iced UserInterface 路径复现同批启动和组合被当作普通输入的问题。扩展现有快捷键与设置测试。
2. 在 src/global_hotkey.rs 复用键表和序列化，区分键名与存储串。用布局对应的 Windows 虚拟键处理物理字母数字键。录制层校验保留键，旧设置加载沿用 src/settings.rs 的 parse_hotkey。
3. 以已配置组合和 win32::Bindings 分别反映配置与注册。src/app/hotkeys.rs 的 save_global_hotkey 先校验和查重，再调用 Bindings::replace，成功后更新显示。启动错误保留重试入口。恢复默认接入 App::apply_defaults。
4. 在 InputLayer 中同步跟踪录制和焦点，同批截获候选，保留现有 Tab 揭示滚动。原生窗口投递时标记会话；按当前注册 ID 找到候选，完成后丢弃旧会话消息。保留原注册可避免临时释放时被其他进程占用。
5. 在 settings_panel、i18n 和 accessibility_tree 共享动作与键名。依据 src/app/mod.rs 的窗口尺寸验证缩放、语言、主题、键盘及 UIA 逻辑树。
6. 运行格式检查、差异检查和锁定依赖的测试。在独立 Win32 桌面和隔离应用数据目录核对冲突、写入失败、重载、Win 键和动作抑制。记录可用布局和未验证范围，避免将合成输入计为实机按键。
