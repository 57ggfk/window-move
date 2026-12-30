# 实施计划

对应需求：`specs/20261231-000102-vector-placeholder-icons/spec.md` · 20261231-000102-vector-placeholder-icons

1. **补齐可测边界**：在 `src/app/preview.rs` 增加列表三档图标上限、布局三档判定、图钉尺寸和请求像素尺寸的纯函数，并用单元测试锁定 120×76、200×126、320×200 及边界值。
2. **先写失败回归**：
   - 在 `src/app/preview/placeholder.rs` 用合成 RGBA 图标验证透明边、居中/左上、主题表面和通用矢量图标；
   - 在 `src/win32/capture.rs` 用测试自建 16/32px ICO 夹具核对 `draw_icon` 的透明彩边与源尺寸上限；
   - 在 `src/app/menu_tests/rendering.rs` 和 `src/app/menu_tests/rendering/previews.rs` 扩展列表三档行高、等待/失败/最小化、浅深主题、100–200%、图钉和布局自适应像素断言；
   - 增加缩放/宽度请求逻辑回归，确认失败和最小化刷新只发图标请求，布局成功缩略图仍按比例重抓。
3. **实现占位与图标绘制**：删除 `pending_preview`、32px 位图 `fallback_icon` 和 `notepad_placeholder`；新增缓存的矢量通用图标、基于 `ThemePalette` 的 `draw_window_placeholder`、透明原生尺寸拟合以及列表占位 widget。保持 `private_preview` 和 `pushpin` 不变。
4. **拆分预览与图标状态**：让 `Preview` 保存失败态独立图标，新增显示态枚举区分真实图像、占位和隐私纹理；`Preview::capture` 在普通抓取失败时仅请求图标，缺图返回无位图状态。
5. **收紧请求与缓存**：为请求区分整帧抓取和仅图标，缓存 `icon_width`；`DisplayScale` 在列表/紧凑/最小化只刷新图标，布局缩放仅对成功帧重抓；迟到与升级保护继续保留。只在合成夹具证实必要时修正 `draw_icon` 的 alpha 恢复。
6. **接入视图**：列表卡片使用主题占位画布、按行高限幅图标并按外框放置图钉；布局画布按卡片实际尺寸选择摆放；条带和隐藏面板保留异步 22px 槽位并共享矢量缺省图标。
7. **验证与交付**：执行 `cargo fmt --check`、`git diff --check`、隔离应用数据目录下的 `cargo test --locked`，单跑合成图夹具并目视核对浅深主题与三语窄窗；在隔离非输入桌面运行相关 ignored 测试并单列真实通过/失败/未跑数量。补充变更碎片与 `tasks.md` 证据，再普通推送当前分支。

## 回退与风险

- 占位与真实帧分支由显示态枚举隔离，可独立撤回绘制层而不影响成功缩略图和隐私纹理。
- 请求流保留现有代次、窗口身份和升级保护；若是源图标尺寸探测导致兼容问题，最小回退到请求尺寸但仍保留透明边与独立图标绘制。
- 不触碰事项 50/52、真实用户窗口或用户配置；全部子进程使用 `target/isolated-env` 下的临时 `LOCALAPPDATA`/`APPDATA`。
