# 布局视图窗口右键菜单设计

- 复用 iced-cube 0.0.28 的指针定位、视口约束和子菜单。列表按行承载菜单，布局画布按绘制顺序命中卡片并承载浮层。[组件实现](https://github.com/sam-ruff/iced-cube/blob/636d0d63a5b93ea86b3fef44bdcd6857368086ef/crates/iced-cube/src/overlay/context_menu.rs)
- 列表和布局共享菜单状态、事件代次和窗口命令。画布发布交互消息。目标校验和操作反馈使用现有入口。
- 通过 iced 界面及浮层事件路径验证右键、菜单操作和迟到命令。真实窗口测试在隔离桌面使用临时窗口。
