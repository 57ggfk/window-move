# Changelog

## Unreleased

## 0.1.0

### 首次发布

- 按屏幕浏览窗口缩略图，或切到布局视图查看屏幕的相对位置。两种视图共享搜索结果和选中窗口，窄窗口下工具栏会自动换行。
- 拖动布局卡片即可跨屏移动窗口。点击时的轻微抖动不会移动窗口，重叠时优先选中最前方的卡片。移动失败时会显示错误和实际位置。
- 通过列表右键菜单或侧栏移动、激活、最大化、最小化、还原、置顶或关闭窗口。管理器与选中窗口的置顶状态互不影响。
- 用应用内快捷键搜索、选择并激活窗口。列表滚动、应用失焦或输入法开始组词后，按回车不会执行旧菜单命令。
- 可用命令行列出窗口、移动窗口或更改窗口状态。标题栏、任务栏、Alt+Tab 和文件资源管理器使用统一的蓝绿双窗口图标。
- Windows x64（AMD64）与 ARM64 各提供绿色版和安装版，附 SHA-256 校验清单。

### First release

- Browse window thumbnails by screen or use the layout view to see how your screens are arranged. Both views keep your search and selection, and the toolbar wraps in narrow windows.
- Drag a card to move a window between screens. Small pointer movements during a click leave the window in place. Overlapping cards select the frontmost window. If a move fails, the app shows the error and the actual position.
- Right-click a list entry or use the sidebar to move, activate, maximize, minimize, restore, pin, or close a window. The manager and the selected window have independent always-on-top settings.
- Search, select, and activate windows with in-app shortcuts. Pressing Enter after scrolling, losing focus, or starting IME composition does not trigger a stale menu command.
- List, move, and control windows from the command line. A consistent blue and green icon identifies Window Move in the title bar, taskbar, Alt+Tab, and File Explorer.
- Choose a portable ZIP or installer for Windows x64 (AMD64) or ARM64. A SHA-256 manifest covers all four downloads.
