# 贡献 Window Move

在 Windows 10/11 上准备 Rust stable（MSVC）、Visual Studio C++ 构建工具、Windows SDK、PowerShell 7 和 Git。使用仓库锁文件，除非有意调整依赖。

## 从需求到验收

1. 阅读[项目原则](.specify/memory/constitution.md)、[代码结构](README.md#代码结构)和[任务路线](docs/TASK_PLAN.md)。按[分支与发布规范](docs/BRANCHING.md)选择基线及工作树：日常开发从最新 `main` 分出，相关短任务可复用同一 `iter/` 分支，已发布版本的紧急修复从对应 Tag 分出。
2. 新功能、较大改动或选型先执行 `pwsh -NoProfile -File scripts/new-spec.ps1 -Slug window-search`。在生成目录依次填写需求与验收、设计与回退、可独立验证的增量任务。参见[编号规则](docs/SPEC_NUMBERING.md)和[评估示例](specs/20261223-125220-iced-cube-evaluation/spec.md)。纯文档、小修复不强制新建 Spec。
3. 每次只做一个能运行的增量。行为修复附复现和回归测试，保留 GUI 与 CLI 共享的操作语义。涉及用户可见变化，附[发布碎片](changelog.d/README.md)。
4. 在仓库根运行下列检查。桌面行为另按[真机清单](docs/MANUAL_TEST.md)验证，写明未覆盖项。不要上传含私人窗口标题、截图或绝对路径的日志。

```powershell
pwsh -NoProfile -File scripts/check-specs.ps1
cargo fmt --check
cargo test --locked
cargo build --release --locked
git diff --check
```

5. PR 链接 Spec 或说明免建原因，列出实际结果、风险与回退。工具链或依赖变化附前后数据。发布时按上一版本到当前版本的用户可见净变化整理 `CHANGELOG.md`，删除已合并的碎片。

## 提交、检查与合并

- 提交说明使用英文 Conventional Commits，例如 `fix: prevent clicks from moving windows`；一个提交只包含同一目的的变化。
- `.github/workflows/checks.yml` 在推送 `main` 和 PR 时运行 Spec 校验、格式与测试；`.github/workflows/release.yml` 在 PR 和手动触发时验证 x64/ARM64 构建、安装包和发布门禁，避免重复构建同一平台。
- 当前常规 PR 合入 `main` 使用 Squash Merge。仓库早期保留 Merge Commit 的迭代历史不回写；发布或回移 PR 在说明中记录来源、验收提交与同步范围。

## 文档归档

路线图、设计、调研、验收和复盘等项目文档默认放在 `docs/`，并更新[文档索引](docs/README.md)。根目录仅保留仓库通用入口和工具约定文件，如 `README.md`、`LICENSE`、`CONTRIBUTING.md`、`CHANGELOG.md`、`AGENTS.md` 和 `CLAUDE.md`。Spec、模板、发布碎片和 GitHub 协作文件分别沿用 `specs/`、`.specify/`、`changelog.d/` 和 `.github/`，不在两处维护副本。
