# 实施方案

1. 在 `src/win32/single_instance.rs` 保持 `is_foreground` 语义，补充可见性检查到真实前台目标读取；在 `src/app/mod.rs` 增加前台状态与 `Message::ForegroundChanged`，在 `src/app/tracking.rs` 的 `DesktopSnapshot`/watcher 独立采样并仅在前台变化时发送轻量消息。
2. 在 `src/app/tracking.rs`、`src/app/update.rs`、`src/app/commands.rs` 接入基线、`Focus/Blur`、双击激活和菜单操作后的即时前台同步；确保前台变化不进入 `refresh` 或预览抓取路径。
3. 在 `src/app/canvas.rs` 给 `LayoutCanvas` 与 `CanvasKey` 传入前台状态，在卡片循环之后、滚动条之前提交无输入前景描边层；严格按主选中、非批量、可见非最小化、真实 `WindowTarget` 相等判断，复用 `paint_card_stroke` 内描并保留拖动框优先级。
4. 先在 `src/app/menu_tests/rendering/foreground_border.rs` 写旧行为失败回归，再补前台状态/采样单测；使用真实 Tiny Skia 检查交叠卡片逐边像素、内部颜色、命中、缓存切换、同句柄换 PID、多选、搜索、置顶、拖动、裁剪和条带。
5. 更新 Spec 记录与 changelog，先提交文档再提交实现；推送前 fetch 并普通合并 `origin/main`，重跑格式、差异、锁定测试和隔离桌面测试，普通推送分支并核对远端头 SHA。
