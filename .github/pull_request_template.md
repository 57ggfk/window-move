## 变化与范围

工作分支 → 目标分支：

基线提交或 Tag、关联 Issue、Spec 或免建原因；写明用户可观察的变化及非目标。目标为 `main` 的常规 PR 默认 Squash Merge；历史 Merge Commit 不重写。迭代或发布 PR 另列各增量、验收结果和回移来源。

## 验证

- [ ] `pwsh -NoProfile -File scripts/check-specs.ps1`
- [ ] `cargo fmt --check` 与 `cargo test --locked`（附实际结果）
- [ ] 涉及打包/发布时验证 `cargo build --release --locked` 或 Release workflow（附结果）
- [ ] `git diff --check`
- [ ] 涉及真实窗口或界面时，按 `docs/MANUAL_TEST.md` 记录 Windows 版本、屏幕/DPI、实际行为与未测项；不适用请注明
- [ ] 发布碎片和文档已更新，或已解释为何不需要

## 风险和回退

涉及依赖时附特性、体积与授权变化；说明失败信号和可独立回退的边界。
