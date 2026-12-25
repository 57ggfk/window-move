# 任务：release-prep

对应需求 `spec.md` 和设计 `plan.md` · `20261224-212313-release-prep`

## 增量 1：调研与方案

- [x] T01 [AC1] 调研 Notepad++/WezTerm，确认 x64/ARM64 双形态与安装器方案。
- [x] T02 [AC1] 编写首发 Spec 与设计文档。

## 增量 2：发布脚本与脚本

- [x] T03 [AC3] 编写 GitHub Actions 发布工作流（`pull_request` 只读验证 + `workflow_dispatch` 受控发布，双架构矩阵）。
- [x] T04 [AC3] 编写 `scripts/release-build.ps1` 打包脚本与 Inno Setup 安装器脚本。
- [x] T05 [AC3] 编写 `scripts/release-verify.ps1` 与 `scripts/release-gate.ps1` 验证/门禁脚本。
- [x] T06 [AC3] 编写发布说明草案与使用说明。

## 增量 3：门禁接线修复

- [x] T07 [AC6] 修复门禁接线：制品汇集到扁平 `release/`、扁平 SHA256SUMS、损坏 ZIP 明确报错。
- [x] T08 [AC6] 修复 `checksums` job 缺 checkout、`pr-verify` 未打 ZIP、版本硬编码等本地缺陷。

## 增量 4：本地真实验证

- [x] T09 [AC2] 本地构建 x64 绿色包并复算 SHA256（ARM64 受工具链限制，如实标注）。
- [x] T10 [AC4] 隔离实测 list、默认与 layout GUI 启动/退出。
- [x] T11 [AC5] 汇总四件哈希与清单，逐项比对下载内容（未完成则按实际 CI 路径阻断）。

## 增量 5：v5 独立复验修复

- [x] T12 [AC7a] 删除仅 ZIP 的 PR 路径，PR 与 dispatch 共用同一双架构矩阵，首次 PR 即编译并验收绿色包与真实安装包。
- [x] T13 [AC6a] 每架构独立 `RELEASE-META-<arch>.txt`（不再扁平覆盖），门禁逐架构核对 commit/tree/版本/哈希，四件齐全无重复。
- [x] T14 [AC6b] publish 创建草稿前对同一组下载文件重跑门禁（`-VerifyOnly`），不重建、不重新生成清单。
- [x] T15 [AC7a] ARM64 安装器保留，按目标应用架构命名，x64 引导程序经模拟运行，架构授权按 Inno 官方 `ArchitecturesAllowed`/`ArchitecturesInstallIn64BitMode`。
- [x] T16 构建输出统一到已忽略 `target/release-artifacts/<arch>/`，留存 ZIP 不动、不纳入提交、不改 `.gitignore`。
- [x] T17 修复 v6 三阻塞：x64.iss 显式 `SetupArchitecture=x64`；publish 从 x64/arm64 子目录收集四件；release-gate 核对 RELEASE-META commit/tree 与 git HEAD/HEAD tree。
- [x] T18 高价值安全：publish 传 `-VerifyOnly`；门禁解压 ZIP 核验内部 EXE 哈希；`.gitignore` 增加 `release/`（旧 ZIP 不入库）。
- [x] T19 Win10 ARM 安装兼容性修复：arm64 安装器改用 x86 引导程序（`SetupArchitecture=x86`），`ArchitecturesAllowed=arm64`，去掉 x64compatible 限制；x64 包限定 x64 OS；构建/校验按架构校验引导程序 PE；新增 `scripts/release-compat-check.ps1` 可复跑检查。
- [x] T20 修复 v7 三处关联问题（本轮）：新增共享库 `scripts/release-artifacts.ps1`，四件文件名由 Cargo 版本+固定架构推导；`-VerifyOnly` 真实读取原清单并严格校验（存在/恰四条唯一裸名/哈希与文件映射/生产端记录），失败不重写；普通模式才生成清单并先清旧副本。
- [x] T21 publish 去掉 find 与无边界通配，用同一份四文件列表从已验证子目录拷入全新空目录（同级四件+原清单），上传参数仅含这五个文件；入口按实际平台做同级校验。
- [x] T22 针对真实 x64 包的可复跑回归（函数级 26 项、门禁/暂存级 18 项，含缺失/篡改/重复/错绑/额外条目/路径/顶层或嵌套 stray/原清单字节未改等负例），未用伪 ARM64/安装器冒充四件。
- [ ] T23 [AC?] 云端 CI 首次 PR 双架构四件与安装卸载实测（本地无 ARM64 工具与 ISCC，未执行，待授权）。
- [ ] T24 [AC?] ARM64 原生安装器/安装/卸载/残留实测（本地无 `windows-11-arm`，待云端）。
- [ ] T25 [AC?] publish 端到端受控发布（未触发，待授权）。

## 证据

- 命令：`cargo build --release --locked --target x86_64-pc-windows-msvc`（+crt-static）。
- 平台：Windows 11 x64（MSVC BuildTools 14.44.35207，SDK 10.0.26100.0）。
- 实际结果：x64 绿色 ZIP 构建成功，PE 架构 0x8664，静态 CRT 导入检查通过。
- 未测项：ARM64 原生构建/安装器、安装卸载（本地缺 ARM64 交叉工具与 Inno Setup）。
