# 首发候选发布准备（Release 环节与打包）

- **Spec ID**: `20261224-212313-release-prep`
- **状态**: 预演（不公开发布）
- **基线**: `57ggfk/window-move main` @ `86fc043315c5866dcf1590cdb843f31dcd91d87d`
- **版本**: 保留 `Cargo.toml` 当前 `0.1.0`，不擅自定正式版号

## 需求

补齐首发所需的 GitHub Release 环节，并准备第一份可发布候选。首发必须提供
Windows x64（AMD64）和 ARM64 各自的绿色 ZIP 与真正安装包。本 Spec 只做私有预演，
产出可移植补丁，不公开发布。

### 验收标准

1. 发布规范确认：版本号沿用 `0.1.0`，不发正式 Tag；首发说明草案不宣称已发布。
2. 绿色包静态链接 CRT（`RUSTFLAGS=-Ctarget-feature=+crt-static`），最终 PE 不导入 VCRUNTIME/MSVCP/api-ms-win-crt，干净系统无需运行库。
3. 本地脚本可复跑：从同一源提交构建 x64/ARM64，生成绿色 ZIP 与安装包；版本以 Cargo.toml 为唯一来源。
4. 双架构制品齐全：x64 与 ARM64 各一个绿色 ZIP + 一个安装包，共四个附件。
5. 自动验证：EXE/DLL/安装载荷架构一致；绿色解压后 list、默认与 layout GUI 可启动/响应/退出；安装与卸载仅在专用 CI 临时 runner 执行。
6a. 门禁每架构核对：zip/exe/setup 的 SHA256 与 `RELEASE-META-<arch>.txt` 独立重算一致，commit/tree/版本跨架构一致且等于 Cargo.toml；四件齐全无重复，缺任一包即阻断。
6b. publish 在创建草稿前对同一组下载文件重跑门禁（不重建、不重新生成清单），拒绝缺件、重复、错来源或改包。
6c. publish 从 `x64/`、`arm64/` 子目录收集四件实际文件（不在顶层通配）；门禁每架构 RELEASE-META 的 commit/tree 与当前 git HEAD 和 HEAD tree 核对，来源错误即 BLOCKED；门禁解压 ZIP 核验内部真实 EXE 哈希，不信任 `exe_sha256` 字段。
6d. `SHA256SUMS.txt` 以 Cargo 版本+固定架构推导唯一四个预期裸名；`-VerifyOnly` 真实读取原清单并校验存在、恰四条唯一裸名、每条哈希与文件映射、生产端记录，不通过不重写、不覆盖；普通模式才允许生成清单，写前清除旧副本。
6e. publish 用同一份明确四文件列表从已验证子目录拷入全新空临时目录，四件与原清单同级，额外文件/元数据与 stray 一律拒绝；上传参数仅含四件+原清单；入口按实际平台做同级校验。
6. 发布门禁：四份制品与 SHA256 一一对应，缺任一包、错架构、错版本或验证失败即阻断发布。
7. PR 只读构建验证（`pull_request`，无写权限、无发布、无仓库凭据）；发布仅受控手动审批（`workflow_dispatch` + `publish=true` + `environment: release`）。
7a. 首次 PR 就在一次性 Windows x64 与 windows-11-arm runner 上分别编译同版本绿色包与真实安装包，PR 与 dispatch 共用同一构建/验收矩阵，绝不使用 `-Installer skip` / `-NoInstall`。
7b. x64 安装器显式 `SetupArchitecture=x64`（Inno 默认 x86 会与 release-build 的 0x8664 引导 PE 检查冲突）；ARM64 安装器 `SetupArchitecture=x86`（Win10 ARM 无 x64 模拟）。
8. 不覆盖现场、不含本地私规、不修改系统、不安装不可信工具；安装器仅在 CI 临时 runner 安装。

## 非目标

- 不包含布局视图右键等尚未验收的新功能。
- 不生成正式 GitHub Release、Tag、PR、提交或公开制品。
- 不下载或执行不可信安装器，不在真实桌面安装/卸载应用。

## 来源与依据

- Notepad++ 最新 Release（`v8.9.9.1`）：x64/ARM64 便携 ZIP + Installer + SHA256 清单。
- WezTerm 最新 Release（`20240203-...`）：`WezTerm-windows-*.zip` + `WezTerm-*-setup.exe`
  + `.sha256`，Inno Setup 安装器。
- Inno Setup 官方：`ArchitecturesAllowed=x64compatible|arm64`，`ArchitecturesInstallIn64BitMode`；
 安装器自身架构由 Inno 编译器决定（`SetupArchitecture=x86|x64`）。Windows 10 ARM 不提供
 x64 模拟，ARM64 载荷必须用 x86 引导程序；ARM64 原生安装器能力受限，交付主应用必须为
 真实原生 ARM64，脚本不得伪造，未实测项如实标注。
