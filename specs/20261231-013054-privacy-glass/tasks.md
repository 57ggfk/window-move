# 任务及验证记录

- [x] T1　核对 69d914b、事项 48 组件、#48、复核报告以及事项 52 的集成安排，提交需求和计划。
- [x] T2　AC1　补合成文字和色区夹具，记录同源对照并选择玻璃参数。
- [x] T3　AC2　补占位和本地化断言，接入独立图标与状态文字。
- [x] T4　AC3–4　补许可、迟到和拖动测试，实现每窗合并、冻结及安全替换。
- [x] T5　AC5　核对隔离桌面计数、合成渲染、旧配置与 CLI 边界。
- [x] T6　合入最新 main，复跑 cargo fmt --check、git diff --check、cargo test --locked 和私有桌面回归，记录未验证项。

## 基线及实现

- 起点为 69d914b（#56）。在首个实现提交 08df3cb 后普通合并 b6d9176（#57），合并提交 3491778。以下位置指合入后的工作树。
- src/win32/capture.rs:142 的 Surface::glass 将临时 DIB 的可见区域聚合到长边 clamp(floor(edge/32), 1, 20)，再以 σ 1.20 模糊、三角插值至长边 256、加固定 ±3 颗粒和 alpha 194。少于 32 像素的长边聚合为 1 格。BI_RGB 的保留字节在模糊前统一，黑窗及近单色窗保留。src/app/list.rs:98 和 src/app/canvas.rs:569 在两视图用稳定的主题底色承接玻璃。列表切隐私时整行重绘，原有 partial_redraw_preserves_untouched_pixels 逐像素校验第一帧。
- src/app/preview.rs:157、165、180 的 request_source、picture、status 将完全隐藏映射到图标请求，仍按完整视图显示。状态进入列表元数据和中大卡片标题栏，小卡片保留居中图标。失败、隐藏、紧凑与最小化共享事项 48 的图标和矢量窗路径。src/i18n.rs 增加简中、繁中和英文字符串。隐藏窗口面板沿用标题掩码。
- src/win32/capture.rs:190、196 的 may_capture 和 capture_allowed 复核身份、规则及系统显示保护。src/app/preview.rs:369、446、453、490、553 的 defer、refresh_previews、preview_ready、check_previews、request_previews_with 分别负责取消旧任务、主动刷新、复核交付、稳定/超时处理及按窗口派工。旧玻璃仅在来源相容且允许采集时展示，替换请求发出后设 1 秒期限，由下一次观察处理超时。
- src/app/tracking.rs:92、265、337 的 WatchDesktop::run、refresh、apply_placement 复用 150 ms 轮询，外部变化静止 175 ms 后由下次轮询触发最新目标，窗口成员变化同时带来的移动也合并。独立检查系统保护变化可撤下静止窗口的内容。src/app/drag.rs:331 的 finish_drag 让整体刷新收尾时避免遗留已丢弃任务的票据。src/app/update.rs:561 处理复查消息。事项 52 的纯换序路径由原来的 Z 序测试覆盖。

## 合成对照

src/win32/capture/glass_tests.rs:9、82 在 800×500 DIB 绘制 98、44、22 像素字号的高对比中英文与数字、1 像素交替细线、深色标题区、蓝色侧栏、橙绿底部区。对照试验只替换网格上限和 σ，固定缩放、颗粒、alpha。测量主题合成前的 8 位通道，按 74×46、109×68、320×200、640×400 排列，前两项对应列表小/大框内按比例缩放，后两项对应布局 1×/2×。色区差为侧栏与橙区的蓝通道差，标题区差为正文与顶部红通道差。笔画指标为有字与无字参考图的绿色通道差在相邻像素间的最大变化，含细线区域。

| 长边格数与 σ | 色区差 | 标题区差 | 笔画最大变化 |
| --- | --- | --- | --- |
| 16 / 1.45 | 162、163、161、161 | 96、95、95、96 | 7、5、3、2 |
| 20 / 1.20 | 184、185、183、182 | 128、126、128、130 | 14、9、4、3 |
| 24 / 1.05 | 188、188、187、186 | 140、138、141、142 | 16、12、6、3 |

20 格时已能区分标题区、侧栏和下方两个色区，24 格时标题暗块更明显。选择 20 格限制笔画残差，同时保留明显的色区改善。另用随机中英文与数字临时替换固定文本，只看四档脱敏结果，模型目视未能读出字符，最大变化依次为 13、9、4、3。可设置 WM_UI_SHOTS 并运行 cargo test --locked glass_obscures -- --nocapture 导出固定夹具的四张脱敏 PNG。

## 验收与限制

- src/app/menu_tests/rendering/previews.rs:99、262、360、495 检查正常、完全隐藏、玻璃、紧凑双窗 PrintWindow 为 2/0/2/0，拒采等待前撤帧、标题忽略、快速切换、普通与玻璃模式打印后交付前开启 WDA_EXCLUDEFROMCAPTURE、随后重放迟到消息。第 533 行 在隔离桌面经 cli::dispatch 执行 thumbs，旧配置、玻璃加一条标题忽略、普通分别抓 0、1、2 次。
- 第 560 行 在真实私有桌面上通过 WatchDesktop 观察四次 SetWindowPos，连续移动期间零打印，稳定后一次。时间注入模拟超时，随后开启保护并验证静止窗口撤帧。第 631 行 验证两视图三语状态与隐藏内容像素，另目视抽查深浅色截图。第 691 行 同时采样两视图的 Picture 选择，记录 8 步外拖、8 步内拖、松手和主动刷新时的状态及打印次数。
- 默认测试和私有桌面测试各自隔离 LOCALAPPDATA/APPDATA，子进程继承。使用 CreateDesktopW 和 STARTUPINFO.lpDesktop 运行 cargo test --locked --no-run 生成的测试程序，私有桌面保持在后台。开发中首次隔离全组发现完全隐藏请求标记与图标缩放两处回归，统一用 Icon 来源并只对已有清晰内容的整帧请求启用升级保护，相关用例已单独复跑通过。
- 人工盲读、物理高 DPI、多屏跨 DPI 拖动和交互桌面逐帧录屏仍待实机验证。私有桌面为单屏 96 DPI。帧统计使用应用交付两视图的图像选择。跨屏、变尺寸、换 PID、状态变化与失败回落另有合成失效测试。

## 最终回归

- 合入 b6d9176 后，cargo fmt --check、git diff --check 和相对 origin/main 的差异检查均通过。
- cargo test --locked 共 381 项，305 通过、0 失败、76 忽略。重入子进程计入父项。
- 私有桌面测试程序参数 `--ignored --test-threads=1 --nocapture desktop_ shortcut_native ignore_settings_center_lists choice_persistence --skip desktop_move_to_cursor_uses_the_pointer_screen`，63 通过（57 项 desktop_ 和 6 项原生快捷键/设置），0 失败。拖动及手动刷新共 23 个采样时点，两个视图均为内容帧，占位切换 0 次。外拖最后一步走完整列表事件，稳定后一次打印，内拖松手后一次，主动刷新双窗两次。兄弟窗口在拖动期维持原请求代次。
- 单独私有桌面渲染矩阵 `--ignored --test-threads=1 --nocapture render_ screenshot_matrix`，10 通过、0 失败。
- 76 个默认忽略项单独通过 73 个。desktop_move_to_cursor_uses_the_pointer_screen 会调用 SetCursorPos，tray_icon_survives_create_and_drop 会创建真实托盘图标，fetch_latest_tag_fails_fast_or_returns_a_release 会联网，以上 3 项未跑。总计 378 通过、0 失败、3 未跑。
