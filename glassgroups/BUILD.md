# 悬停分组 · GlassGroups 0.5.1

Windows x64 桌面分组应用。基线为 PecoFence v0.5.4，提交 `eb59ce416a9e268d4cf89df7d107305315445931`。桌面集成、目录导航和渲染位于 Rust 工作区。本目录包含产品启动器、安装器、使用说明和图标素材。

## 此版的交互约定

- 桌面方块的玻璃面中央 60% 宽、60% 高为 1 ms 悬停展开区。四边和组名可直接拖动。实际首帧取决于 Windows 调度和显示器刷新率。初始排列按收起的方块占位，打开的面板覆盖邻组。
- 文件分组从 96 DIP 的方块放大。默认 240 ms 展开、167 ms 收回。可用空间充足时四边围绕原中心向外移动，接近任务栏或屏幕边缘时只在必要的方向避让。关闭回到保存的方块位置。
- 第一层展示文件图标。进入下级目录后在同一窗口显示整行文件和顶部路径，路径和返回键可回到上级。文档沿用系统默认程序，单击打开。
- 组内文件夹和标签页均需主动切换。鼠标经过文件夹只更新高亮，单击或按 Enter 才进入。移出面板有 110 ms 回移宽限，返回时可以从当前动画位置继续。Windows 的减少动画设置仍然生效。

## 原生前端与目录后端

Gemini 4 Hydrogen 为 0.4 设计了七种原创矢量图形和原生玻璃材质。文件夹、文档、照片、音频、视频和归档采用同一光源；应用和快捷方式沿用各自的 Shell 图标。0.5 的文件分组使用透明合成层，仅绘制玻璃光泽、图标与文字。文件分组不会将壁纸图片铺进窗口。矢量源与导出工具在 `glassgroups/artwork`，运行时共享内存中的位图及 GPU 缓存。材质规则在 `crates/render/src/group_visuals.rs`，Direct2D 绘制在 `crates/render/src/group_paint.rs`。

外观参考 [Apple 的 iOS 26 主屏实图](https://www.apple.com/newsroom/2025/06/apple-elevates-the-iphone-experience-with-ios-26/) 及 [Apple 的材质设计指南](https://developer.apple.com/design/human-interface-guidelines/materials)。Windows 版本使用本机窗口合成。

目录读取位于 `crates/app/src/app/group_reads.rs`，目录枚举、Shell 显示名和新目录监听在工作线程完成。界面最多同时读取两个目录，同一组只保留最近一次待处理导航。回写时核对请求、来源目录和窗口。磁盘变更会合并刷新，新目录在首次读取期间有变化时会再读取一次。分组保存、文件启动和安装继续使用本地 Windows 接口。

## 构建 Windows x64 版本

在 Windows x64 上安装稳定版 Rust（MSVC 工具链）、Visual Studio C++ Build Tools 和 Windows SDK，然后从仓库根目录运行下列命令。打包需要 Python 3、.NET Framework 4.x 自带的 C# 编译器、NSIS 3 和[上游 v0.5.4 的 Windows x64 portable ZIP](https://github.com/DayuanJiang/PecoFence/releases/tag/v0.5.4)。打包器校验上游文件的 SHA-256，仅使用其中的 WebView2Loader.dll 和第三方声明。

```powershell
cargo +stable-x86_64-pc-windows-msvc build --locked --release -p pecofence -p pecofence-watchdog -p pecofence-cli
python glassgroups/package.py target/release C:/Downloads/pecofence-v0.5.4-x64-portable.zip dist
```

本机 GNU 链使用 `scripts/build-gnu.ps1 -Offline`，输出在 `target/release`。GNU 包需在打包命令末尾追加 MinGW 运行库声明文件和 Rust sysroot 两个路径。安装包和 ZIP 会一并携带相应的许可证。

## 试用和验证

解压便携版并打开 `GlassGroups.exe`，或运行安装版并从开始菜单启动。当前用户的配置在 `%LOCALAPPDATA%\GlassGroups`，`--portable` 将配置放在启动器旁的 Data 目录。`--quit` 保存并退出。

开发测试可提供独立的 `GLASSGROUPS_PROFILE` 绝对路径和 `GLASSGROUPS_INSTANCE` 名称，并以 `--no-hide-icons` 启动。在临时目录创建两个嵌套文件夹和一个有默认打开程序的文件，用以下路径验收。

1. 在桌面中央与靠近边缘处分别移入一组，采样同一 HWND 的窗口矩形，确认尺寸逐帧变化、边缘避让和收回后的坐标。
2. 在根层和每个下级目录的文件夹上分别停留一秒，确认路径不变，再单击或按 Enter 逐层进入。观察顶部路径，单击文件验证系统启动动作。回到上级后移出，再次移入应回到根层。
3. 在独立目录运行安装和卸载，核对当前用户的快捷方式、注册记录和用户文件保留情况。

平台层的 `one_ms_deadline_delivers_its_request_to_the_owning_window` 使用隐藏的真实 HWND 测试线程通知与阈值。窗口和导航测试位于 `crates/app/src/fence_window`，删除分组的独立窗口测试位于 `glassgroups/tests/delete_group.py`。
