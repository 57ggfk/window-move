# 事项 52 · 布局卡片的真实 Z 序

对应 GitHub #50。采用用户确认的方案 A。范围为布局重叠、输入命中及同步，前台专用完整边框留给事项 51，预览内容与采集策略分别归事项 48、50。

## 已核实的起点

- 2026-12-31 启动时 fetch 后 HEAD 与 origin/main 均为 `7a364d0729fb584f09ae61f13c829ef64087516e`（#55）。下列行号指此提交。Astra 复核报告的行号属于更早基线。
- `src/win32/windows.rs:148–228 window_cb / enumerate_windows_excluding` 按标题、可见性、cloaked、尺寸、忽略规则筛选，返回回调序。`src/model.rs:172–184 WindowTarget` 包含 HWND 与 PID。
- 独立非输入桌面，三扇同进程 STATIC 窗口，按创建索引 0、1、2 标识。依次把 0、2 放到底部、0 置顶、1 放到底部、2 置顶，过滤后 GetTopWindow(NULL) → GetWindow(GW_HWNDNEXT) 和 EnumWindows 分别都读到 210、102、012、021、201。另一次 NOACTIVATE + HWND_TOP 后实际 012，与预想 102 有差异。方向为本机观察，系统链是排序依据。
- `src/layout.rs:186–209 layout_draw_order / layout_dim_alpha` 按搜索、选择提升，`:319–342 hit_test` 逆序命中。`src/layout/tests.rs:263,833` 与 `src/app/interaction_tests.rs:596` 固化了旧预期。列表分组、范围选择和最小化行依赖原窗口集合及索引，见 `src/app/list.rs window_groups`、`src/app/multi_select.rs visible_rows`、`src/app/strip.rs:70–78 layout_strips` 及 `src/app/canvas.rs:620–625 hit`。
- `Cargo.toml:11,28–31` 与 `Cargo.lock:1046,1086` 锁定 Tiny Skia 0.14.1、iced_widget 0.14.2。`src/app/canvas.rs:410–537 LayoutCanvas::draw` 用同一个 Frame 画所有卡片。依赖 iced_tiny_skia 的 `src/lib.rs:131–180,328–361` 先图元再图像，iced_widget 的 `src/canvas.rs:299–308` 仅循环提交几何，`src/stack.rs:350–362` 为叠层调用 with_layer。
- `src/app/tracking.rs:26–58,77–120,131–175` 每 150 ms 比较有序目标，换序触发 refresh 并结束拖动。`src/app/update.rs:134–138,521–556` 主动刷新清预览，自动刷新受 `src/app/preview.rs:318–355` 的复用条件约束。`src/app/mod.rs:307,463–470`、`hotkeys.rs:119–154`、`hidden.rs:178,302` 串起启动、可见订阅、唤回和恢复。

## 判断与验收约束

1. 旧顺画和二次提升均可造成重叠反转。布局保存过滤后目标的前到后快照，遍历有限且去重，身份不全时保留仍在集合中的最近有效相对序，新目标暂用稳定回退顺序，随后重采。列表、范围和条带沿用原数据路径。
2. 实体从底到顶，每张卡片的背景、图像、图钉和普通框应整体参与遮挡，利用独立渲染层解决后窗图片可能盖住前窗图元的问题。以相反顺序命中，选择、多选、搜索、拖动只影响反馈。未命中项按原透明度淡化，完全被遮住的搜索结果允许无法直接点中。最小化窗口由条带处理。
3. 首次、唤回、主动刷新、成员或屏幕变化重建，激活、置顶和恢复后校准实际顺序。轮询按身份同时检查顺序和位置、状态、置顶。纯换序走布局更新并使过期菜单命令失效，预览请求数及拖动上下文保持稳定。拖动期间延至松手重新采样，迟到观察不能覆盖新顺序或同句柄新进程。
4. 三图交叠同时核对像素和左右键、拖动目标，验证条带、混合变化、批量最小化、重用与不完整采样。实机跨屏切焦、手动刷新、隐藏恢复、条带和弹窗需单独记录。隔离桌面与合成图仅作为对应环境证据。
