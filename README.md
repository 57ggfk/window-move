# window-move

一个轻量的 Windows 10 / 11 窗口移动工具：把任意窗口快速移到指定显示器，或移到屏幕上的任意位置。

## 功能

- 枚举当前所有可见窗口及其所在显示器
- 把指定窗口移动到任意 `(x, y)` 坐标（跨显示器）
- 保留窗口大小，不改变层级、不抢焦点

## 构建

```bash
cargo build --release
```

产物：`target/release/window-move.exe`

## 使用

列出可见窗口与显示器数量：

```bash
window-move.exe list
```

输出示例：

```
monitors: 2
1920	Google Chrome	0xd0d66
0	Untitled - Notepad	0x1056a
```

第一列是窗口所在显示器的 `monitor_rect.left`（第二屏从 1920 开始），第二列是窗口标题，第三列是窗口句柄（十六进制）。

移动窗口到第二屏左上角（1920, 0）：

```bash
window-move.exe move 0xd0d66 1920 0
```

移动窗口到任意坐标（x, y）：

```bash
window-move.exe move 0xd0d66 100 100
```

## 工作原理

- `EnumWindows` 枚举所有顶层窗口，过滤掉不可见/无标题/零尺寸的窗口
- `MonitorFromWindow` + `GetMonitorInfoW` 判断窗口当前所在显示器
- `SetWindowPos`（`SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE`）移动窗口，保留大小与层级，不抢焦点

## 说明

- 仅支持 Windows 10 / 11（依赖 Win32 API）
- 需要知道目标窗口句柄；`list` 输出的第三列即句柄
- 坐标是屏幕虚拟桌面上的物理像素，第二块显示器从 1920 开始（主屏 1920x1080 时）
