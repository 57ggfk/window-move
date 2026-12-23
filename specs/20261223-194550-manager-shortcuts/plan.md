# 设计：管理器内快捷键

对应需求 `spec.md` · 20261223-194550-manager-shortcuts

## 交付边界

独立增量从 main 5315b3a 派生到 feat/in-app-shortcuts，目标 main。叠加 R1、R2.1、R2.2 的组合增量在全新临时副本验证。组合版依赖 20261223-134843-iced-cube-controls 的菜单及身份检查。

## 现状与选择

- [Flow Launcher v1.19.5](https://github.com/Flow-Launcher/Flow.Launcher/blob/v1.19.5/Flow.Launcher/MainWindow.xaml.cs) 在搜索界面将方向键交给上一项、下一项命令并消费事件。这里沿用结果导航，跨屏顺序取自渲染输入，无需 WPF 或全局键。
- [iced 0.14.0 Todos](https://github.com/iced-rs/iced/blob/0.14.0/examples/todos/src/main.rs) 以稳定控件 ID 和 focus 操作切换编辑，订阅键盘事件。本项目另需识别已捕获按键、输入法和菜单，沿用锁定版本的组件操作读取实际布局，避免固定行高。纯版开启 iced advanced 接口，沿用原依赖和锁文件。

## 增量设计

1. src/main.rs 复用分组、搜索和列表控件。src/shortcuts.rs 处理按键与滚动，方向键将焦点交给列表，按实际可视边界调节滚动。
2. src/win32.rs 核实前台身份、可见性和 PID，走共享 Activate。Windows 拒绝前台切换时返回错误，移除原有模拟 Alt 及放宽前台授权的回退，侧栏与 CLI 同步反馈失败。HWND 与 PID 的组合仍无法完全区分同一进程快速复用句柄的情况。组合版复用 run_command，在 src/list_menu.rs 的浮层处理菜单优先级。失败在状态栏显示。项目原则无例外。
3. UIA 试验在产品进程外只读执行，保留脱敏结果。双语碎片记录用户可见操作。

## 验证与回退

AC1–4 先用确定性测试覆盖焦点、修饰键、重复、输入法、目标和滚动，再在隔离桌面用自建窗口核对实际前台与样式，检查组合版菜单。错窗、误触或无法滚动均阻止验收。AC5 对照原生编辑框与管理器，记录实际可见的 Edit 数。两版分别运行 Spec、格式、锁定测试和 release、烟测。回退时撤下对应增量，在原基线上重新构建。
