# 设计：R6 基础无障碍树

## 方案

逻辑树构建放在 `src/app/a11y.rs`，只依赖 App 快照与既有 i18n，不接触 Win32 或 COM：`A11yNode` 描述 AutomationId、名称、控件类型、父子关系、焦点、可用与选中状态；`App::accessibility_tree()` 生成完整快照。这样树结构可以用确定性单元测试覆盖，并在列表与布局视图复用同一批窗口项。

Win32/UIA 桥放在 `src/win32/a11y.rs`，使用 `windows` crate 的 UIA COM 接口实现自定义 Fragment Provider。管理器拿到原生 HWND 后安装窗口 subclass；`WM_GETOBJECT` 且请求 UIA 根时返回 `UiaReturnRawElementProvider`。Provider 持有共享树的读写锁，按节点索引创建 COM 对象，并通过 Fragment Root / Fragment 接口支持父子导航。

## 关键决策

- **逻辑树与 UIA 桥分离**。业务测试不需要 COM 或真实窗口；UIA 桥只负责属性、导航和生命周期，避免把界面状态复制进多个 COM 对象。
- **布局卡片复用窗口项**。列表与布局都调用同一份窗口快照，视图差异只影响根节点名称，不创建画布绘图节点。
- **打开的菜单是一个 Menu 节点**。R6 要求外部工具能识别菜单已打开；菜单条目属于 iced-cube 内部状态，本增量不逐条复制，避免绑定私有结构。
- **共享树 + 重建发布**。每次 App update 后生成新树并替换共享快照，同时向 UIA 发结构变更事件；Provider 对象继续存在，读取时取最新快照。
- **使用 `windows` crate**。手写 COM vtable、VARIANT 与 SAFEARRAY 容易出错，官方绑定可约束 ABI；只启用 UIA、COM 与基础类型 feature。

## 代码结构

1. `src/app/a11y.rs`：节点模型、树构建、状态与 i18n 映射；单元测试。
2. `src/win32/a11y.rs`：COM Provider、HWND subclass、`WM_GETOBJECT` 与结构变更事件。
3. `src/app/mod.rs`、`src/app/update.rs`：模块接入、原生 HWND 捕获、每次更新后发布快照。
4. `src/i18n.rs`：新增三语词条。
5. `docs/ROADMAP.md`、`docs/USAGE.md`、`changelog.d/20261228-230653-a11y-tree.added.md`：交付说明与用户文档。

## 回退

移除 `a11y` 模块接入和 Cargo 依赖后，应用回到 R5.5 行为；UIA 树为只读快照，不影响窗口操作，可单独 revert。
