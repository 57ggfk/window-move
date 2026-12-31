# 发布碎片

每个用户可见的变化使用一个 `YYYYMMDD-HHMMSS-<slug>.<added|changed|fixed>.md` 文件。优先复用 Spec 编号；小修复没有 Spec 时用创建时间和主题。文件只有两行非空内容，中文在前，英文在后，不加标题或列表符。

示例：`20261223-130000-window-search.added.md`

```text
支持按程序名搜索窗口。
Find windows by application name.
```

内部重构、文档、测试和选型试验无需碎片。发布时按用户体验合并重复项，写入 [CHANGELOG](../CHANGELOG.md) 后删除已采用的碎片。
