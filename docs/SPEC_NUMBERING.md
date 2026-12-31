# Spec 编号和目录

使用 `YYYYMMDD-HHMMSS-<slug>`。时间取创建时本地 24 小时制，主题只用小写英文字母、数字和单个连字符。完整目录名是标识，不按时间戳推断依赖顺序，不用自增编号。冲突时重新生成，不覆盖已存在的目录。外部 Issue 编号放在文档内。

```powershell
pwsh -NoProfile -File scripts/new-spec.ps1 -Slug layout-hit-testing
pwsh -NoProfile -File scripts/check-specs.ps1
```

- `spec.md`：使用场景、非目标、可判定的 AC 编号。
- `plan.md`：技术选择、原生接口边界、验证与回退。
- `tasks.md`：按可交付增量拆分任务，关联 AC，保留验证证据与未测项。每个任务使用 Markdown 复选框，新模板优先 `Txx` 编号；存量自定义任务行如 `- [x] AC2、AC4 ...` 也会被检查器接受，不要求回改历史格式。
- 复杂功能可追加 `research.md`、`checklists/`；不要求为每项任务建空目录。Spec 编号不等于分支名。一个交付单元可以关联多个 Spec，按[分支规范](BRANCHING.md)选类型，PR 中列全关联 Spec。

`scripts/check-specs.ps1` 校验时间戳目录、三件套非空且无未展开占位符、`tasks.md` 至少有一个非空复选框任务，以及 `changelog.d/` 碎片的两行双语格式。新增 Spec 使用[任务模板](../.specify/templates/tasks-template.md)，不要用空标题或空复选框绕过校验。

采用 Spec Kit 的目录约定与自定义模板。[初始化选项](../.specify/init-options.json)记录参考配置；日常工作只需 PowerShell 7，无需运行覆盖式初始化或安装代理插件。脚本生成时只替换 `{{slug}}` 和 `{{id}}`。模板由仓库维护，本机集成和当前需求指针不入库。
