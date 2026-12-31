# 设计 · 毛玻璃清晰端、白点与强隐私

对应 [需求](spec.md) 和 [任务](tasks.md) · `20261231-192947-glass-aesthetics`

## 交付边界

基线 `origin/main` 的 `ad794190e8e278bbf6c1226e41012beaf6bda3bc`（v0.2.0）。[Aero 预览](../20261231-140832-glass-aero/plan.md) 和 [浅色高光修复](../20261231-181013-glass-highlights/plan.md) 已合入。分支 `57ggfk/glass-aesthetics-spec` 向 `main` 交付 #75 的规格与既有配图。后续实现按[分支规范](../../docs/BRANCHING.md)单独交付，继续使用 Rust、Win32、iced 和现有滤镜，无新增依赖。[项目原则](../../.specify/memory/constitution.md)无例外。

## v0.2.0 源码与测试地图

| 路径 | 现有行为与回归入口 |
| --- | --- |
| [win32/capture.rs](../../src/win32/capture.rs) | `print_surface` 在 `PrintWindow` 前后核对有效性、权限与窗口几何。`capture_glass_grid` 经 `Surface::glass_grid` 裁出可见区域，`glass_grid` 用 `imageops::thumbnail` 面积平均 BGRA，长边为原长边与 512 的较小值，短边按比例取整且至少 1。`GlassGrid::filter` 同尺寸输出。文件内测试覆盖高频条纹、黑窗、极窄窗口和不对称裁剪。 |
| [app/preview.rs](../../src/app/preview.rs) | `request_previews_with` 把档位交给异步 `Preview::capture`，`GlassCapture` 同时携带网格与档位。`Preview::from_grid` 过滤并交换红蓝通道，两视图共享 RGBA 句柄。`preview_ready` 复核代次、来源、身份、忽略与权限，档位过期则按当前值重滤，通过 `accept` 后缓存网格。`blur_slider_refilters_cached_glass_sources_without_printing` 检查修订号、句柄和网格释放。 |
| [app/update.rs](../../src/app/update.rs) · [settings.rs](../../src/settings.rs) | `GlassBlurChanged` 限幅、去重并同步调用 `PreviewCache::refilter`。没有可重滤帧时回到 `capture_previews` 调度。`GlassBlurReleased` 重新加载设置，仅更新 `glass_blur` 后保存。`RestoreDefaults` 经 `Settings::default` 和 `apply_defaults` 一并复位。覆盖 `glass_blur_round_trips_clamps_and_defaults` 与 `only_explicit_glass_opt_in_enables_frosted_capture`。 |
| [app/view.rs](../../src/app/view.rs) · [i18n.rs](../../src/i18n.rs) · [布局测试](../../src/app/menu_tests/rendering.rs) | `settings_panel` 的 `blur_row` 使用 `step(1u32)`、`on_release` 和常驻 `glass_blur_hint`。`settings_glass_blur_keeps_the_same_scroll_extent_in_all_languages` 遍历三语 0–100。 |
| [app/a11y.rs](../../src/app/a11y.rs) · [win32/a11y.rs](../../src/win32/a11y.rs) | `settings_expose_the_glass_blur_slider_label_range_and_value` 检查 0、29、30、100 的三语 Slider。`IRangeValueProvider_Impl` 提供当前值、上下限和步幅。现有 `SetValue` 直接返回成功，滑块由控件驱动，验收用外部读取核对。 |
| [桌面回归](../../src/app/menu_tests/rendering/previews.rs) · [CLI](../../src/cli.rs) | `desktop_glass_uses_the_current_slider_value_when_a_capture_finishes` 验证晚到帧、单次抓取与像素。`desktop_glass_and_compact_use_only_the_requested_source` 检查双窗抓取数。`thumbs` 从设置取档位，经 `capture_window → Surface::glass` 复用 `glass_filter`，见 `desktop_cli_thumbs_honors_legacy_privacy_glass_and_ignore_rules`。 |

### 滤镜与断言

- `GlassParams::for_blur` 将整数 `b` 限制在 0–100。令 `s = b / 100.0`，亮度半径为 `3 + floor(19b / 100)`，色度半径为 `round(2 + 5s + 25s²)`，单位为工作像素。`GLASS_BLUR_DEFAULT = 40`，`AERO` 的 10/8 与 40 档一致。
- `glass_filter` 取 `Y = 0.299R + 0.587G + 0.114B`，对 Y 和 B、G、R 各自减 Y 的三个平面分别用 `box_blur` 横纵分离做三遍。`grade` 以 `v = 模糊后的 Y + 1.60 × 模糊后的通道色差` 重建各通道。平均低通亮度从 175 到 230 时，浅色曲线权重从 0 线性升到 1，区间外取端点。
- 常规曲线为 `v + 0.30 × clamp(v−48, 0, 112) − 0.45 × clamp(v−160, 0, 95)`。浅色曲线为 `0.88v + 25 × max((v−210)/45, 0)²`。混合后再减 `(tint + 10 × depth) × v / 255`，BGR 的 `tint` 为 0/6/14，纵向 `depth` 从 0 到 1，最后舍入限幅，alpha 255。以纯白整窗为例，按公式从顶部 RGB 235/243/249 降到底部 225/233/239。亮度与对比度由曲线斜率和偏移共同决定。
- [glass_tests.rs](../../src/win32/capture/glass_tests.rs) 的 `glass_keeps_neutral_ramps_ordered_on_dark_mixed_and_pale_windows` 检查灰阶、黑点和高光余量。`glass_preserves_light_panels_and_adds_a_subtle_cool_highlight` 在 0/40/52/100 检查 224/240/248/255 面板相邻绿通道差 ≥ 6、白底 B > G > R 且 B < 255、R ≥ 200，纵向绿通道差 5–20。`glass_default_keeps_the_report_colors_vivid` 要求蓝 B ≥ 230 且 R < 40，橙 R ≥ 230 且 B < 40，绿 G ≥ 190 且 R < 40。
- 同文件 `blur_slider_trades_clarity_for_privacy_monotonically` 比较有字与空白网格的蓝通道最大绝对差，0/20/40/60/80/100 依次不增且首尾严格下降。两项 `glass_obscures_*` 只在 100 档调用 `check_glass`。800×500 GDI 夹具含 98/44/22 像素字高的中英文、数字和细线，分别用黑字、饱和绿字与无字图配对。
- `check_glass` 用 Triangle 缩放到 74×46、109×68、320×200、640×400，在文字区逐通道计算有字与空白之差。相邻差值的最大变化 `largest_step` 分别 ≤ 18、13、6、6，最大绝对差 `residual` 为 30–145。保留 `separation ≥ 185`、`contrast ≥ 130`、橙绿边界交点位置和过渡宽度 ≤ `ceil(宽 × 7%)`。

## 增量设计与判定

### 1. 清晰端和文字分层（AC1、AC2）

先固定 0、50、75、100 的体验，再用同一批网格调半径。首轮候选在 0 档施加轻微的非零低通。50 档试用亮度半径 1–2、色度半径 1，75 档试用 3/2，100 档沿用 22/32。半径与曲线形状待实测，默认值 50 和强隐私要求固定。同步检查直接传入 `AERO` 的用例，避免与 `for_blur(50)` 分叉。

小半径直接取整会让滑块前半段出现很长的无变化区间。可用分段单调插值，在小半径处对盒式核两端按小数权重取样，沿用前缀和与边缘归一化。高段平滑加速到旧最大档。全程从同一份源网格单次生成，避免叠加上帧模糊或在两套完整滤镜间逐帧切换。0 档仍经过低通和调色。

- **曲线**　在 512 宽的中性阶跃和等亮色阶上，按两侧平台归一化，插值量取低通后 20%–80% 的过渡宽度。101 档核宽无倒退，四个锚点严格递增，新 75 与旧 0 两种宽度各相差不超过 10%。保留原六档残差测试并加 50、75，实窗同帧复核新 50 比旧 0 更容易辨出大字和输入。
- **盲读**　保留原夹具，再生成随机中英文与数字短串，正文 22、大字 98、输入行 44 像素，实窗用编辑器或本地表单实际输入。每类每档换 10 组等难度的四字符短串，打乱图片，隐藏档位和答案，按完整抄对计数。先确认同尺寸正常预览能读出对照组。布局用 640×400 和实窗大卡，列表另用能在正常缩略图读出的独立样例，记录实际字号与尺寸。按 AC2 逐项判定，另记部分泄露。100 档在原四种尺寸和两视图均检查可辨字形。
- **断言**　0 和 50 有意保留不同字号的笔画，用盲读通过的样本标定分字号残差与边缘变化回归区间，记录上下界及失败样本。100 档原夹具、采样区域和全部阈值固定。黑字和饱和色文字分别核验，任一泄露即退回高档候选重调。

### 2. 白点、颜色和材质（AC3、AC4）

优先对低色差、高亮区域保亮。把浅色曲线在 210 附近的压暗量减小，用单调、柔和的高光过渡给接近白点的灰阶留余量。降低高亮处的蓝红偏差和纵向扣减，保留轻微、连续的明暗变化。混合窗口中的白面板也要检查，避免全窗均值被彩色侧栏拉低。保持黑点、alpha 255 与彩色区域的饱和度和对比度，避免全局压暗、降饱和、叠灰或叠纯白。光泽只取自低通结果和位置，禁止叠回原图锐边。每次调色重跑强隐私断言。

- 使用相同输入和卡片尺寸。在整窗 PNG 的预览内容区内缩约 5 个逻辑像素，排除边框和遮挡，记录矩形与缩放。对整块统计 Y 的 P10/P50/P90、RGB 同为 255 的比例和平均通道跨度 `C = max(R,G,B) − min(R,G,B)`。另在输入图上预先圈定无字白底，同坐标映射到输出，单独取 Y、C 的中位数，避免用整张卡片的阴影衡量白点。
- 中性斜坡保持单调，各通道保留高光余量。224/240/248/255 面板在上中下三处按亮度严格递增，相邻至少相差 3 级作为起测目标。原冷色排序、固定纵向落差与绿通道间距可随白点重标，须给出灰阶和整窗证据。即使纯白占比为零，若 248 和 255 融为一块也失败。
- 彩色报表与合成夹具分别比较新 0/50/75/100 对旧 0/40/0/100，使用同主题、同尺寸、同取样区。旧默认 40 的 100% 布局平均 C 分别为 196.3、108.5。保留色块断言，整窗检查渐变平滑度、深色区域与图标色区。观感目标可凭用户并排评审修订，强隐私和裁白回归独立把关。

### 3. 设置和拖动（AC5–AC7）

- `Settings::serialize` 每次写出数值，旧 40 无法区分自动写入与手选。决定保留所有合法数值，不迁移。`0/40/55/100` 读写往返，能解析为 `u32` 的超范围值如 250 限为 100，无有效值用 50。恢复默认后隐私模式回到正常，再选毛玻璃显示 50。仅 `privacy_mode=true` 且 `frosted_glass=true` 才启用毛玻璃，旧版仅开启隐私仍完全隐藏。
- 三语实际分发按下、移动、松开事件，覆盖 50 → 0 → 29 → 30 → 75 → 100 和反向。记录滚动范围、轨道与下方控件坐标、设置文件和重启读数，模拟写入失败。外部检查 `window-move:settings:glass-blur` 的名称与 RangeValue 随控件更新。
- 同机 Release、相同 3 窗和 6 窗场景分别预热，再按相同节奏往返拖动至少三轮。记录变值、缓存重滤耗时、首次呈现对应帧的时间和 `PRINTS`，按视图比较输入到绘制的 P95 与最长停顿。`PRINTS` 是线程局部计数，需在实际抓取线程采集后汇总。P95 目标 ≤ 旧版 × 1.10 + 2 ms，记录丢帧和松手最终值。缓存齐全时新增抓取为零，另测冷启动在途抓取，避免将首帧计入拖动重抓。
- 在私有桌面验证双窗正常/完全隐藏/毛玻璃/紧凑列表抓取数 2/0/2/0、撤权清缓存、旧代次拒收、CLI 和晚到帧。保护失败或目标失效时撤下相应内容，禁止回退显示原帧。

## 证据与回退（AC1–AC8）

按[真机清单](../../docs/MANUAL_TEST.md)用 `CreateDesktopW` 隔离测试窗，为测试程序与所有子进程指定临时 `LOCALAPPDATA`、`APPDATA` 和浏览器配置。仅采集自建文档、浅色设置样例、彩色报表和测试文本。实窗经过抓取、缓存、`App::view` 完整渲染，再用相同网格回放两版。每个主题、视图和比例保留整窗组图，标明基线、候选值、输入摘要与尺寸。并排放入 [Aero 参考](assets/win7-aero-reference.png)，有可用的 HyperOS 4 参考时同时比对白底并标注来源。

证据放在 `target/glass-aesthetics-evidence/`，脚本和日志按[任务清单](tasks.md)登记。报告区分 Windows 10/11、100%/125% 实体 DPI 和软件渲染倍率、单屏/多屏、控件事件和物理鼠标、内部树和外部 UIA。缺实机或参考素材时列明未测项。

高档泄露时连同调色恢复旧 100 路径。过曝或发灰时分别回退白点和色调增量，重比灰阶、白窗、彩色窗。若性能或 DPI 差异导致拖动卡顿或文字可读性偏离目标，保留失败样本，恢复上次通过验收的曲线和模糊核。必要时整体回退到 v0.2.0 的滤镜及默认值，现有配置格式仍可读取，同时保留抓取权限复核和 PR #73 的晚到帧处理、固定布局。
