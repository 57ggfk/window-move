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
