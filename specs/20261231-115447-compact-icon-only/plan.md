# 实施计划

对应需求：`specs/20261231-115447-compact-icon-only/spec.md` · 20261231-115447-compact-icon-only

1. **先锁定回归**：
   - 在 `src/app/preview/placeholder.rs` 增加 `IconCanvas` 的透明背景、图标透明边、矢量缺省图标和缩放单测；
   - 在 `src/app/menu_tests/rendering/` 增加紧凑/非紧凑、深浅色、100–200%、三语、等待/缺图标/失败/最小化/隐藏/隐私的合成渲染回归；
   - 在 `src/app/menu_tests/rendering/interaction.rs` 测量大/小/紧凑行高并验证紧凑行点击命中；
   - 增加最小化条带和隐藏面板不受紧凑模式影响的对照回归。
2. **提取共享图标绘制**：在 `src/app/preview/placeholder.rs` 将 `draw_window_placeholder` 的图标绘制部分提取为 `draw_app_icon`，保持 `icon_bounds`、透明边、源尺寸上限和矢量回退语义。
3. **接入紧凑行**：新增 `IconCanvas` 并从 `preview.rs` 导出；`src/app/list.rs` 的 `window_card` 仅在 `ThumbnailMode::Compact` 使用它，保留原 32×32 槽位和行布局，非紧凑分支保持原样。
4. **验证与交付**：运行针对性回归、合成矩阵、隔离 `cargo test --locked`、`cargo fmt --check` 和 `git diff --check`；更新 `tasks.md` 证据，普通推送当前分支，不创建 PR、不合并、不打标签。

## 回退与风险

- 回退只需撤回 `list.rs` 的紧凑分支、`IconCanvas`/`draw_app_icon` 提取和对应测试，不涉及预览请求或隐私路径。
- 图标拟合与矢量回退复用事项 48 已验证逻辑，避免在列表层重复实现尺寸或主题策略。
- 所有子进程使用 `target/isolated-env` 下的临时 `LOCALAPPDATA`/`APPDATA`，不触碰真实用户桌面。
