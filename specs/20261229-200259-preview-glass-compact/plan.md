# 设计：预览与图标按模式调度

从 main 的 e381c960a5e5fa61b8413ede9f8161ad3c7efddd 在 57ggfk/preview-glass-compact 开发，目标 main。

- [PowerToys Window Walker](https://github.com/microsoft/PowerToys/blob/e7b3346affb3085fd55701aae9fc80bb586437bd/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.WindowWalker/Components/Window.cs) 用限时 WM_GETICON 和窗口类图标。复用本项目的这两级和可执行文件回退，后台按窗口身份返回图标，缺失时用统一应用图形。
- [BlurHash](https://github.com/woltapp/blurhash/blob/c747c919eb142115f9db01ef6a12e1a342711905/TypeScript/src/decode.ts) 从低频色彩重建轮廓。本地预览无需传输编码，直接对临时 DIB 使用 [image 0.25.10 的块均值和高斯模糊](https://github.com/image-rs/image/blob/76e57184f22772dad1138e96954e57945406b15e/src/imageops/sample.rs)。该库已由 iced 锁定，直接引用关闭默认特性，沿用 MIT 或 Apache-2.0 许可。
- [iced_tiny_skia 0.14.1](https://github.com/iced-rs/iced/blob/0ecf60664df7b8ac7d7aef5f7279d5323027f693/tiny_skia/src/raster.rs) 按图像 ID 缓存并用双线性插值放大。仅把处理后的图像制成句柄。主题切换复用已模糊内容，布局缩放不会增加毛玻璃采样精度。
- 设置、预览请求、画布缓存和列表使用一致的策略，按窗口和代次拒收失效结果。显式选择毛玻璃时保留旧版可读的 privacy_mode=true。缩略图诊断也遵从排除和隐私选择。

验证用自建窗口和脱敏控件截图对照，覆盖配置往返、色块、细节、图标、排除和过期请求。回退本次 PR 后，旧版将毛玻璃当作完全隐藏。项目原则例外无。
