# 发布准备设计

## 方案

采用 **Inno Setup 7** 作为安装包方案，绿色包为 ZIP（Notepad++ 同款）。GitHub Actions
在 `pull_request` 与 `workflow_dispatch` 共用同一构建/验收矩阵（双架构绿色 ZIP + 真实安装器 + 安装卸载），
仅 `publish`（手动 `publish=true` + `environment: release`）创建 draft Release。

### 架构策略（v5）

- x64：原生 `windows-latest` 构建（`+crt-static`），Inno x64 安装器
  （`ArchitecturesAllowed=x64compatible and not arm64`，64 位安装模式）。
-- ARM64：原生 `windows-11-arm` 构建（`+crt-static`），安装器用 **x86** 引导程序
  （`SetupArchitecture=x86`；Windows 10 ARM 仅提供 x86 模拟，无 x64 模拟），
  `ArchitecturesAllowed=arm64`、`ArchitecturesInstallIn64BitMode=arm64`，
  安装包名按目标应用架构 `-arm64-setup.exe`。交付主应用必须为真实原生 ARM64，
  不得降级为模拟运行应用；引导程序架构与载荷架构分别校验。
- 静态 CRT：`RUSTFLAGS=-Ctarget-feature=+crt-static` 注入构建，消除 VCRUNTIME/MSVCP 依赖。
- 版本：`Cargo.toml` 唯一来源；`build.rs` 用 `env!("CARGO_PKG_VERSION")`；安装器经 `/DMyAppVersion`。

### 构建与发布路径（v5 定稿）

- `build`：PR 与 dispatch 共用，双架构原生 runner，绿色 ZIP + 真实安装器 + `-CiInstall` 验收。
- `checksums`：按架构隔离子目录组装（不再扁平覆盖），`release-gate.ps1` 逐架构核对下载内容
  与生产端记录，生成最终四件 SHA256SUMS。
- `publish`：仅 dispatch + `publish=true` + `environment: release`，下载后以 `-VerifyOnly` 对同一组
  文件重跑门禁（不重建、不重写清单），版本取自 Cargo.toml；
  `scripts/release-publish-stage.ps1` 用同一份由 Cargo 版本+固定架构推导的四个确定文件名，
  从已验证的 `x64/`、`arm64/` 子目录把原文件拷入全新空目录 `target/release-publish/`，
  四件与原清单同级；上传参数仅由这五个文件组成，无 find、无通配、无额外文件或元数据。
- 门禁：四件文件名仅由 Cargo 版本+固定架构推导；每架构 RELEASE-META 的 commit/tree 与
  `git rev-parse HEAD`/`HEAD^{tree}` 核对；解压 ZIP 核验内部 EXE 哈希，不信任 `exe_sha256` 字段；
 顶层或嵌套 stray zip/setup 一律拒绝；`-VerifyOnly` 真实读取原清单并严格校验
  （存在、恰四条唯一裸名、每条哈希与文件映射及生产端记录一致），失败不重写。
- 共享库 `scripts/release-artifacts.ps1` 承载推导、清单解析/校验、stray 检测与暂存拷贝，
 门禁与暂存脚本共用同一路径规则；入口按实际平台做同级校验。
- 脚本执行平台：所有 PE/安装/卸载脚本在 Windows runner（`pwsh`）；publish 仅在 ubuntu 做
  `gh release create`（不调用 Windows API）。

### 制品命名

- `window-move-0.1.0-x64.zip` / `window-move-0.1.0-arm64.zip`
- `window-move-0.1.0-x64-setup.exe` / `window-move-0.1.0-arm64-setup.exe`（按目标应用架构命名）
- `SHA256SUMS.txt`（四个附件哈希，逐件独立重算）

### 验证

1. `scripts/release-build.ps1` 从同一源提交构建指定架构，写 `RELEASE-META-<arch>.txt`（含 zip/exe/setup 三哈希）。
2. `scripts/release-verify.ps1` 验证 EXE/DLL/安装载荷架构、绿色解压运行、安装卸载、
   安装后 EXE SHA256 与绿色包 EXE 一致。
3. `scripts/release-gate.ps1` 逐架构核对 commit/tree/版本/哈希（`setup_sha256` 必填），生成最终 SHA256SUMS；
   publish 以 `-VerifyOnly` 重跑不重写。
4. 发布仅受控手动审批，不自动创建公开 Release。

## 回退

- 安装包方案若不可行，回退为仅绿色 ZIP + 说明安装器待 CI 验证。
- Inno Setup 若被判定不可信，改用 WiX MSI 或仅提供脚本。
