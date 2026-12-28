# 任务：R7 系统托盘、开机自启与更新检查

对应需求 `spec.md` 和设计 `plan.md` · 20261229-002348-tray-autostart-update

## 增量 1：Win32 托盘、自启与更新通道

- [x] T01 [AC1] 实现托盘窗口、图标生命周期、右键菜单与三语事件桥接，接入主实例启动流程。
- [x] T02 [AC2] 实现 HKCU Run 值读写/删除与设置中心独立开关、默认关闭与恢复默认清理。
- [x] T03 [AC3, AC4] 实现版本比较、`tag_name` 解析、后台线程 WinInet 检查与状态栏静默提示。

## 增量 2：测试、文档与交付

- [x] T04 [AC1–AC6] 补单元测试与 ignored 桌面测试（注册表往返、真实网络检查、托盘创建）。
- [x] T05 [AC1–AC6] 更新 Roadmap、Usage、Task Plan 与 changelog 碎片，执行全部验证命令并记录结果。

## 证据

- 基线：`origin/main` = `02a873d3e4a0a811f6cd8c68d8b8ae6e8392be98`。
- `cargo fmt --check`：通过。
- `cargo test --locked -q`：130 passed，15 ignored。
- `cargo test --locked -q -- --ignored --test-threads=1`：15 passed（真实桌面；含托盘创建/清理、HKCU Run 写删往返、真实 GitHub 更新检查）。
- `cargo build --release --locked`：通过（`Finished release profile [optimized] target(s) in 1m 08s`）。
- `git diff --check`：通过，无输出。
- 真实网络检查（`--ignored --nocapture`）：0.88 秒返回 `latest release tag: v0.1.0`。
- 真实 GUI 冒烟：Release 版启动 3 秒后进程存活、主窗口标题为 `window-move · Window Move`、`WindowMoveTray` 窗口存在（46468290，证明托盘图标添加成功）；进程退出后托盘窗口为 0，图标随进程清理。
- 未真机验证项：托盘左键/右键菜单的鼠标点击路径、Explorer 重启后的 TaskbarCreated 重加、托盘「退出」的实际进程退出、设置中心开关写入注册表后的重启生效，以及 ARM64 构建（依赖 CI）。
