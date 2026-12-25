# 设计：按职责拆分 Window Move

对应需求 [spec.md](spec.md) · 20261225-125628-project-structure

## 源码参考与取舍

- [GlazeWM 平台层](https://github.com/glzr-io/glazewm/blob/5709ad0a3c7c386bbc3e38166a865ffc12937515/packages/wm-platform/src/lib.rs) 将显示器、原生窗口、监听等分为模块。这里用私有 Win32 子模块和显式导出，不引入多平台抽象或多个 Cargo 包。
- PowerToys FancyZones 分离 [布局计算](https://github.com/microsoft/PowerToys/blob/0aadbb8c8229ad86d92aa143fc94b909ee47d173/src/modules/fancyzones/FancyZonesLib/Layout.cpp) 和 [工作区操作](https://github.com/microsoft/PowerToys/blob/0aadbb8c8229ad86d92aa143fc94b909ee47d173/src/modules/fancyzones/FancyZonesLib/WorkArea.cpp)。这里提取可独立验证的坐标映射与检索逻辑，保留现有物理屏幕语义。
- [iced Gallery](https://github.com/iced-rs/iced/blob/1778a675d3183f40c2e7cc2ab3234fe03cdba734/examples/gallery/src/main.rs) 在消息和视图之外独立组织外部数据源。这里继续使用锁定版本的 update、view 和订阅，让异步预览和窗口观察通过消息更新状态。

## 依赖与回退

1. 从入口分离命令行；提取共享模型、布局、检索。模型不负责判定真实窗口是否还有效。
2. 按原生绑定、枚举、窗口操作、图标和截图拆分系统层，保留 Win10 动态解析、GDI 资源释放和原始 ABI。
3. 在 app 内按状态、更新、命令、列表、布局画布、拖动、观察与预览拆分。菜单与快捷键共享命令，绘制路径不执行窗口操作。
4. 每个增量运行原有回归。对照基线核查原测试、公开 CLI 行为和构建配置。若发生回归，按相反顺序撤下相应增量并在上一可运行版本复测。内部重构无面向用户的发布碎片。
