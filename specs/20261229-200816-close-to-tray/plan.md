# 管理器生命周期设计

- [qBittorrent 的 closeEvent](https://github.com/qbittorrent/qBittorrent/blob/5bb766141be56ac2597f5457b99c6129b32514ee/src/gui/mainwindow.cpp) 仅在桌面集成可用且用户选择关闭到托盘时隐藏，并记录已提示。采用可用性检查和一次性通知，显式退出走独立路径。
- [OBS 的 changeEvent](https://github.com/obsproject/obs-studio/blob/1aa92f2402ef4ef79c867e412a57ddc2f344e276/frontend/widgets/OBSBasic.cpp) 随窗口状态暂停和恢复预览。本项目在关闭隐藏期间撤销桌面订阅，作废已排队抓取，保留原生监听。
- 由 iced 订阅关闭请求，Win32 检查本进程 HWND 并同步切换可见性。隐藏前用 Shell 确认图标可用，处理 TaskbarCreated 和 WM_ENDSESSION。先恢复可见性，再尝试定位和前台激活。
- 保存关闭偏好和提示记录时复用 settings.txt 原子写入。独立 iced-cube 单选项放在自启开关附近，UIA 暴露稳定 ID 和选中态。
- 验证配置、生命周期、菜单事件、键盘和可访问树。临时 LOCALAPPDATA 关闭常用热键，隔离桌面仅使用自建窗口。发布烟测选择退出模式并核对正常退出，有托盘时另测默认隐藏及菜单 WM_COMMAND 唤回和退出。保留安装包哈希和卸载检查。
- 回退可在设置选择退出，或整体回退本次改动。旧版解析器会忽略新增字段。
