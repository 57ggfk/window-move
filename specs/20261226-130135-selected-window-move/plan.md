# 选中窗口移屏与撤销设计

- 继续使用菜单代次和 HWND/PID 校验。鼠标位置取 Win32 屏幕坐标，在菜单打开时保存目标屏幕信息。执行时重新枚举屏幕，避免按变化后的编号移动。
- 使用原生窗口 placement 保存正常恢复矩形和显示状态，保留 Windows 对工作区坐标的解释。普通移动走现有 SetWindowPos 路径。撤销前核对窗口身份和原屏，恢复后检查窗口状态。[PowerToys 的窗口位置处理](https://github.com/microsoft/PowerToys/blob/0aadbb8c8229ad86d92aa143fc94b909ee47d173/src/modules/fancyzones/FancyZonesLib/WindowUtils.cpp)
- 一次拖动共享首次有效移动的快照。键盘路由查询搜索框焦点。回归用模拟屏幕与临时窗口覆盖目标选择、失效、拖动和状态恢复。回退时撤回对应功能变更。
