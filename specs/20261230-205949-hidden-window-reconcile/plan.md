# 设计：事项 46 隐藏窗口对账

## 方案

1. 在 `src/hidden.rs` 沿用 HiddenStore（基线 279–400）和原子替换。按记录分配进程内代次，旧文件可读取，重载重新分配。按 HWND 和代次提交探测及恢复结果。终态冲突随原记录保存，退出可操作集合、容量和崩溃计数。读失败隔离到下次探测，拒绝恢复后仍隐藏的目标保留重试。保留可审计记录并阻止相同 HWND 覆盖。
2. `src/win32/hidden.rs` 共用探测入口，查 IsWindow、PID、read_identity、verify_identity、IsWindowVisible。读不到身份与确认销毁分开，写入前再确认。恢复走原有 placement、屏幕回退和置顶复核（基线 163–274），入口已可见则跳过写入。
3. `src/app/hidden.rs` 提供 App::reconcile_hidden 供后续面板复用，联动选中、最近一次撤销及托盘。隐藏预检重复与容量，成功逐项写盘，保存失败保留错误并在下一次对账重试，即使活动集合为空也可重试。退出根据剩余未决项决定会话标记。
4. `src/app/mod.rs:307–325` 在生成崩溃通知前完成复核。`src/app/update.rs:278–325,718–744` 和 `src/app/hotkeys.rs:130–155` 接入面板、托盘与唤回。`src/app/tracking.rs:79–95` 随既有可见订阅触发，独立于普通枚举结果。
5. `src/win32/tray.rs:231–320` 打开菜单时从快照筛选仍可恢复项，发送复核信号。TrackPopupMenu 返回命令，在本地快照解析单项或全部，应用再次验证代次和实况。沿用 Cargo.toml:14–22 的 WindowsAndMessaging 和原有三语提示体系。

## 验证与回退

- 扩展 `src/hidden.rs:595–675`、`src/app/hidden.rs:267`、`src/win32/tray.rs:415` 与 `src/app/menu_tests/hidden.rs:40`。验证暂停契约见 `src/app/interaction_tests.rs:90`。先记录失败，再跑完整默认集及私有桌面 ignored 集。
- 实现独立提交可单独回退。旧版解码器忽略未知字段（`src/hidden.rs:144–172`），降级前需核对遗留冲突记录，旧版无法解释新增隔离状态。
