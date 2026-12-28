# 设计：R7 系统托盘、开机自启与更新检查

## 方案

托盘放在 `src/win32/tray.rs`：主实例启动时创建一个不可见、非 message-only 的隐藏窗口，注册窗口类 `WindowMoveTray` 并用 `Shell_NotifyIconW` 添加应用图标（复用 winresource 资源 1）。托盘窗口与 `GlobalHotKey` 的隐藏窗口一样运行在主线程，由 iced 事件循环泵消息。左键单击/双击、右键菜单选择通过静态 mpsc Sender + iced Subscription 桥到应用层，与既有全局快捷键、系统主题订阅同构。

开机自启放在 `src/win32/autostart.rs`：用 `RegSetKeyValueW`/`RegDeleteKeyValueW` 维护 HKCU Run 值 `WindowMove`，数据为带引号的当前 EXE 路径；读取复用现有 `RegOpenKeyExW` + `RegQueryValueExW` 模式。开关由设置中心触发，先改注册表再持久化 `settings.txt` 的 `startup` 字段。

更新检查拆两层：`src/update_check.rs` 负责结果模型、版本比较、`tag_name` 解析、订阅桥接与线程调度；`src/win32/update_feed.rs` 用 WinInet（`InternetOpenW`/`InternetOpenUrlW`/`InternetReadFile`）请求 GitHub `releases/latest`，连接 2 秒、接收 3 秒超时，正文最多读 16KB 后停止。请求在 `std::thread` 中执行，结果经订阅回到状态栏。

## 关键决策

- **不新增依赖**。托盘与菜单直接用已启用的 `windows` crate Shell/WindowsAndMessaging 绑定；WinInet 与注册表写入按仓库惯例手写 `extern "system"`，`Cargo.toml` 与锁文件不变。
- **托盘窗口独立于热键窗口**。`TrackPopupMenu` 前需要可前台化的隐藏窗口；托盘自建普通隐藏窗口，不与 `HWND_MESSAGE` 热键窗口耦合，失败时应用降级运行（仅打印错误，不退出）。
- **检查更新只在后台线程联网**。UI 线程零网络等待；超时与 `INTERNET_FLAG_NO_UI` 抑制系统弹窗；404 视为「尚未发布」，其余非 200 视为失败。检查中防重入，结束后按钮恢复。
- **自启以注册表为准、偏好存 settings.txt**。开关先写/删 Run 值，成功后保存偏好，失败时状态提示且不翻转内存状态；恢复默认设置同时移除 Run 值。
- **提示全部走状态栏**。所有 R7 状态文案用 i18n 三语词条，不新增任何模态对话框。

## 代码结构

1. `src/win32/tray.rs`：托盘窗口、图标增删、右键菜单、语言静态量、事件通道与订阅；菜单 ID 映射等纯函数单测。
2. `src/win32/autostart.rs`：Run 值写入/删除/查询；命令行引号拼接单测，真实注册表往返为 ignored 测试。
3. `src/win32/update_feed.rs`：WinInet 抓取与状态码处理；真实网络为 ignored 测试。
4. `src/update_check.rs`：`UpdateOutcome`、版本比较、`tag_name` 解析、evaluate、订阅与线程调度；纯逻辑单测。
5. `src/main.rs`、`src/app/{mod,update,view}.rs`、`src/i18n.rs`：托盘创建、新消息与状态、设置中心开关与按钮、三语词条。

## 回退

托盘、自启、更新检查三个模块相互独立：删除对应 `mod` 接线与消息分支即可回退单项功能，其余行为不变。无依赖与数据格式变更；注册表值删除即回到无自启状态。
