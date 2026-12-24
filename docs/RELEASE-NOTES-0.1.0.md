# Window Move 0.1.0 发布说明（草案，未发布）

> 本文件为预演草案。正式发布前需经授权核对版本标签、提交与制品后手动发布。

## 首发功能

- 枚举所有可见窗口及其所在屏幕，按屏幕分组浏览。
- 将窗口移动到任意屏幕/位置，保留大小、不抢焦点。
- 布局视图：物理屏幕相对坐标、自动/竖屏排列、拖拽移动真实窗口。
- 列表视图：缩略图、选中高亮、关键字检索、应用图标。
- 右侧操作面板：移动、居中、激活、最大化/最小化/还原、置顶/取消置顶、关闭。
- 列表右键菜单：选中、移动、执行侧栏操作。
- 搜索与快捷键：Ctrl+F、上下键、Enter 激活、Esc 清空。
- CLI：`list` / `move` / `--move-to-screen` / `--window-action`。

## 平台与运行时

- Windows 10/11，x64（AMD64）与 ARM64。
- 绿色 ZIP 与 Inno Setup 安装包；未签名（首发无代码签名）。
- **静态链接 CRT（`+crt-static`）**：绿色包无需安装 VC++ 运行库即可运行，干净 Windows 10/11 可直接使用。
- 架构明确标识：`window-move-0.1.0-{arch}.zip` / `window-move-0.1.0-{arch}-setup.exe`，x64 与 ARM64 不可混用。
- ARM64 安装包由 Inno Setup **x86** 引导程序构建（`SetupArchitecture=x86`），在 Windows 10 ARM 上经 x86 模拟运行；Windows 10 ARM 不提供 x64 模拟，故不能用 x64 引导程序。安装后落盘的是原生 ARM64 应用，载荷架构以安装后的应用 EXE 为准，不以引导程序架构判断。
- x64 安装包仅由 x64 系统安装（`ArchitecturesAllowed=x64compatible and not arm64`）。

## 制品

- `window-move-0.1.0-x64.zip`
- `window-move-0.1.0-arm64.zip`
- `window-move-0.1.0-x64-setup.exe`
- `window-move-0.1.0-arm64-setup.exe`
- `SHA256SUMS.txt`

## 校验

- 每架构构建后写 `RELEASE-META-<arch>.txt`，绑定实际 checkout commit/tree、Cargo 版本、架构与 zip/exe/setup 的 SHA256。
- `SHA256SUMS.txt` 由发布门禁对四件制品逐件独立重算生成；publish 前对同一组下载文件重跑门禁，缺件、错架构、错版本或哈希不符即阻断，不重建、不换包。
- 门禁 `-VerifyOnly`（publish 复验用）会真实读取原 `SHA256SUMS.txt`：校验存在、恰四条唯一预期裸名、每条哈希与文件映射和生产端记录一致；失败同样阻断，且无论成败都不重写清单。普通模式是唯一允许生成清单的模式，写前先清掉旧副本避免残留。
- 发布暂存用同一份由 Cargo 版本+固定架构推导的四个确定文件名，从已验证的 `x64/`、`arm64/` 子目录拷入全新空目录，四件与原清单同级；不带 find 或通配，也不带额外文件或元数据。发布参数只含这五个文件。
- x64 安装器显式 `SetupArchitecture=x64`（x64 引导程序）；ARM64 安装器 `SetupArchitecture=x86`（Windows 10 ARM 无 x64 模拟，经 x86 模拟安装原生 ARM64 载荷）。
- 门禁额外解压 ZIP 核验内部真实 EXE 哈希，并与当前 git HEAD/HEAD tree 核对源码来源，来源错误即阻断。

## 已知限制

- 管理员窗口、系统保护窗口可能无法控制。
- 缩略图通过 `PrintWindow` 抓取，GPU/UWP/管理员窗口可能返回空白并回退占位。
- 独立布局右键菜单仍待实现（不在本版）。
