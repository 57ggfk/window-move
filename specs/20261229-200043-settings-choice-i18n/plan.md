# 设计与回退

[PowerToys 设置页](https://github.com/microsoft/PowerToys/blob/main/src/settings-ui/Settings.UI/SettingsXAML/Views/GeneralPage.xaml) 用语言列表和选中索引绑定当前值，[Windows Terminal](https://github.com/microsoft/terminal/blob/main/src/cascadia/TerminalSettingsEditor/GlobalAppearance.xaml) 将主题选项绑定到当前主题。这里以已有配置枚举为标识，显示名称独立翻译。

复用锁定的 iced-cube 0.0.28。单选 toggle-group 使用必选和紧凑尺寸。四项语言超出侧栏单排空间，启用同版本 select 特性，利用控件的选中标记、弹层和键盘处理。接入 iced 焦点遍历。共用窗口状态和屏幕格式化，语言切换重建含标签的状态并使旧菜单失效。系统错误保留诊断代码，CLI 沿用原始输出。

用自建窗口及隔离配置回放事件，比较三语宽窄、明暗截图及 UIA，执行 locked 测试和 Release 构建。回退可整体撤回本次改动，旧版可读取保存的设置。
