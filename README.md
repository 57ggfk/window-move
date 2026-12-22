# window-move

Windows 10/11 屏幕布局管理器：把任意窗口快速移动到任意屏幕/位置，并管理窗口状态。

> 术语约定：**屏幕**指物理显示器；**虚拟桌面**是 Windows 原生概念，仅作为未来扩展点，本项目暂不实现。

## 功能

- 枚举所有可见窗口及其所在屏幕
- 把指定窗口移动到任意 `(x, y)` 坐标（跨屏），保留大小、不抢焦点
- 屏幕画布：按虚拟桌面坐标保留屏幕相对位置
- 拖拽窗口卡片到目标屏幕即可移动真实窗口
- 列表视图：分组/不分组、大/小/紧凑缩略图、关键字检索
- 布局视图：真实尺寸比例、响应式横/竖排列、检索弱化+匹配置顶
- 右键菜单：移动到屏幕、最大化/还原/最小化、居中
- CLI：`list` / `move`

## 快速开始

```bash
cargo build --release
target/release/window-move.exe            # 打开屏幕布局管理器
target/release/window-move.exe gui       # 同上
target/release/window-move.exe list      # 列出可见窗口
target/release/window-move.exe move 0xd0a46 1920 0   # 移动到第二屏左上角
```

Windows 下也可用：

```powershell
./scripts/build.ps1 -Release
```

## 规划与规约

- 规约与任务拆解：[`docs/SPEC-screen-manager.md`](docs/SPEC-screen-manager.md)
- 迭代：M0 空壳 → M1 枚举 → M2 移动 → M3 操作 → M4 列表视图 → M5 布局视图 → M6 数据服务 → M7 收尾

## 工作原理

- `EnumWindows` 枚举顶层窗口，过滤不可见/无标题/零尺寸
- `EnumDisplayMonitors` + `GetMonitorInfoW` 获取屏幕矩形/主屏/DPI
- `SetWindowPos`（`SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`）移动窗口
- Web 原型（`web/`）做交互演示，纯前端、不接真实 Win32

## 说明

- 仅支持 Windows 10/11
- 管理员窗口、系统保护窗口可能无法控制
- Web 页面是原型展示，不作为最终产品
