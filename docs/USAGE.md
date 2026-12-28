# 使用说明

## 绿色版（ZIP）

1. 下载 `window-move-<version>-<arch>.zip`。
2. 解压到任意目录（无需管理员权限）。
3. 运行 `window-move.exe`。

## 安装版（Setup）

1. 下载 `window-move-<version>-<arch>-setup.exe`。
2. 双击运行，选择安装路径（默认 `%ProgramFiles%\Window Move`）。
3. 完成后可创建开始菜单/桌面快捷方式。

## 校验

- ARM64 安装包为 x86 引导程序（Windows 10 ARM 无 x64 模拟），安装后交付的是原生 ARM64 应用；x64 安装包仅由 x64 系统安装。

```powershell
# 逐行核对 SHA256SUMS.txt（每行格式：哈希␣␣文件名）
Get-FileHash window-move-0.1.0-x64.zip -Algorithm SHA256
Get-FileHash window-move-0.1.0-arm64.zip -Algorithm SHA256
Get-FileHash window-move-0.1.0-x64-setup.exe -Algorithm SHA256
Get-FileHash window-move-0.1.0-arm64-setup.exe -Algorithm SHA256
```

发布门禁要求四份制品（双架构 ZIP + 双架构安装器）与 SHA256SUMS 一一对应，缺任一包、错架构或错版本即阻断发布。
- 构建产物统一输出到已忽略的 `target/release-artifacts/<arch>/`；旧预览 ZIP 保留在 `release/`（已加入 `.gitignore`，不会误入提交）。
- 每架构构建后写 `RELEASE-META-<arch>.txt`，绑定实际 checkout commit/tree、Cargo 版本、架构与 zip/exe/setup 的 SHA256；门禁会解压 ZIP 核验内部真实 EXE 哈希并与当前 git HEAD 核对源码来源。

## CLI

```powershell
window-move.exe list
window-move.exe move <hwnd> <x> <y>
window-move.exe --move-to-screen <hwnd> <screen>
window-move.exe --window-action <hwnd> maximize
```

## 窗口布局模板与快速排列

选中窗口后，工具栏的「布局模板」提供：

- 单窗口模板：左半屏、右半屏、左上/右上/左下/右下四分屏、居中。
- 快速排列：层叠、堆叠、并排。多窗口排列自动选取鼠标所在屏幕的普通、非置顶窗口（最多 6 个，选中窗口优先）。

所有模板均写入当前窗口位置并纳入单次撤销；目标屏幕默认取鼠标所在屏幕，鼠标不在屏幕上时按选中窗口所在屏幕回退。排列前会显示目标屏幕，无效目标会整组取消。

## 多选与批量操作

在列表或布局视图中按住 `Ctrl` 点击窗口可增减选择；普通点击恢复单选。选中两个及以上普通窗口后，右侧面板切换为「批量操作」：

- **移动到屏幕 N**：把所选窗口移到该屏幕并保持各自大小。
- **布局模板**：为所选窗口套用同一单窗口模板（左半屏、四分屏、居中等）。层叠、堆叠、并排会自行选取窗口，不在此列。
- **保存当前布局 / 恢复已保存布局**：保存只记录本次运行中的窗口位置，不写入文件，重启后失效。

每个批量动作先显示预览，列出将受影响的窗口；点击「确认执行」才会移动窗口，点击「取消」或按 `Esc` 不会改动任何窗口。恢复布局时，若多个窗口同名，预览会列出候选并要求逐项选择；未找到匹配的窗口不会被移动。

执行过程中若某个窗口失败，会立即停止并报告失败项及其后未执行的窗口数，未选中的窗口始终不受影响。一次批量操作只产生一条撤销记录，`Ctrl+Z` 可整组恢复。

## 外部检查 UIA 树

管理器把核心逻辑控件暴露为 Windows UI Automation 树，供 UIA Viewer、Inspect 等外部工具检查：

- 根节点为「Window Move 管理器」，子节点包含视图切换、搜索框、屏幕分组、窗口项、操作按钮和打开的菜单。
- 列表视图与布局视图的卡片使用同一个逻辑窗口项；缩略图、边框、选中框等绘图元素不会成为 UIA 节点。
- 控件名称跟随简中/繁中/English 设置切换；AutomationId 保持稳定，窗口项还携带底层窗口句柄。
- 当前视图、搜索词、选中状态和菜单打开状态会随界面刷新同步到 UIA 树。

这是一个基础 UIA 树，不是完整读屏适配；辅助操作模式与合规认证不在当前范围内。

## 系统托盘

主实例启动后，任务栏通知区会显示 Window Move 图标：

- 左键单击或双击图标唤出管理器；管理器最小化或被覆盖时恢复并置前，已在前台则不重复动作。
- 右键图标打开菜单：「唤出管理器」（默认项）、「检查更新」、「退出 Window Move」，文案跟随界面语言设置。
- 「退出」关闭管理器窗口并结束程序，托盘图标随进程清理，不会残留为「假退出」。重复启动程序时只会唤回已有实例，第二个实例不再创建托盘图标。

## 开机自启

设置中心的「开机自启」开关默认关闭。开启时写入当前用户的注册表 Run 键（`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`，值名 `WindowMove`，数据为带引号的程序完整路径），无需管理员权限；关闭时删除该值且可重复执行。该开关与全局快捷键设置相互独立、互不影响；恢复默认设置会同时关闭自启并清理注册表值。自启后与手动启动一样正常显示管理器窗口。

## 检查更新

设置中心和托盘菜单都提供「检查更新」，检查动作只在点击后发生，应用启动时不自动联网：

- 检查在后台线程请求 GitHub Releases 的最新版本号（连接超时 2 秒、接收超时 3 秒），界面不阻塞、不弹窗。
- 发现新版本时状态栏会显示版本号；请到 GitHub Releases（https://github.com/57ggfk/window-move/releases）手动下载，并逐行核对 SHA256SUMS.txt。
- 已是最新版本、尚未发布任何版本、断网或超时，都只写入状态栏静默提示，可稍后再试。
- 应用不自动下载或安装更新，也不自动打开浏览器；版本比较只用于提示，发布与签名校验仍以 Releases 页面和哈希清单为准。
