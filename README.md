# GlassGroups · 悬停分组

把 Windows 11 桌面上的文件、文件夹和快捷方式收进透明的小方块。鼠标移到方块中央，分组就在原地放大；点进文件夹找文件，移开鼠标，桌面便收回成原来的紧凑排列。

**[下载 Windows 11 x64 安装版](https://github.com/emt-faze/GlassGroups/releases/download/v0.5.1/GlassGroups-0.5.1-x64-Setup.exe)**　·　[下载免安装 ZIP](https://github.com/emt-faze/GlassGroups/releases/download/v0.5.1/GlassGroups-0.5.1-windows-x64.zip)　·　[所有版本与校验值](https://github.com/emt-faze/GlassGroups/releases)

| 收起时，可从边缘拖动 | 移到中央，展开同一个分组 |
| :---: | :---: |
| <img src="docs/images/compact.png" alt="课程资料收起为一个方块，显示九枚圆角预览图标" width="134"> | <img src="docs/images/expanded.png" alt="课程资料在原处展开，显示文件夹、文档、图片和录音" width="570"> |

*截自 Windows 上运行的 GlassGroups 0.5.1。图中使用示例文件。*

## 第一次使用

1. 运行上方的安装程序，从开始菜单打开「悬停分组」。使用 ZIP 的话，先把整个压缩包解压到一个文件夹，再双击里面的 `GlassGroups.exe`。
2. 桌面会出现「课程学习」「创作素材」「常用工具」等分组。自动分类引用文件的原路径。先找一个含有文件夹的分组，把鼠标移到方块中央试试。
3. 想回到普通桌面时，在任务栏通知区域右击应用图标，选择「退出」。也可以用启动参数 `--no-hide-icons` 在保留原桌面图标的情况下试用。

### 鼠标和键盘

| 想做什么 | 怎么操作 |
| --- | --- |
| 看组内文件 | 移到方块中央。中央约占宽、高各 60%，悬停阈值为 1 毫秒，动画首帧取决于屏幕刷新率。 |
| 移动分组 | 按住方块四周约 20% 的边缘区域，或按住下方组名拖动。 |
| 进入文件夹 | 单击，或用方向键选中后按 Enter。鼠标经过下级文件夹只会高亮。 |
| 返回或打开文件 | 按 Backspace 或点上方路径可返回上级。单击文件会交给 Windows 默认应用打开。 |
| 收回分组 | 将鼠标移出面板。展开期间可以盖住邻组，邻组保持原位。 |

<details>
<summary>查看进入子文件夹后的界面</summary>

<img src="docs/images/folder.png" alt="进入高等数学目录后，同一面板显示路径、两个子目录和两个文件" width="700">

</details>

## 安装、卸载和配置

- 当前提供 **Windows 11 x64** 预览版。设置窗口使用 Microsoft Edge WebView2 Runtime。安装包尚未做发行者签名，Windows 可能显示「未知发布者」。可在版本页下载 `SHA256SUMS.txt` 校验安装包。
- 配置默认保存在 `%LOCALAPPDATA%\GlassGroups`。如希望配置和便携版一起移动，在解压目录运行 `.\GlassGroups.exe --portable`，配置会写入同目录的 `Data`。
- 可从 Windows「设置 → 应用 → 已安装的应用」卸载。卸载会保留原有文件和个人配置。

## 开发与反馈

原生桌面窗口、文件导航和绘制位于 Rust 工作区，Windows 启动器与安装脚本位于 `glassgroups/`。欢迎在 Issues 报告问题，附上版本号、显示缩放比例和可以复现的操作顺序。[构建指南](glassgroups/BUILD.md) · [完整使用说明](glassgroups/使用说明.txt) · [提交反馈](https://github.com/emt-faze/GlassGroups/issues)

GlassGroups 是基于 PecoFence v0.5.4 的独立衍生项目，增加了紧凑的桌面分组、原地展开和手动逐级导航。项目使用 Apache-2.0 许可证，第三方组件沿用各自的许可证。[上游 PecoFence](https://github.com/DayuanJiang/PecoFence/tree/v0.5.4) · [LICENSE](LICENSE) · [版权与修改声明](NOTICE) · [第三方组件](third_party/README.md)

## English quick start

GlassGroups is a native Windows 11 x64 desktop organizer. Download the installer above, or extract the entire portable ZIP and run `GlassGroups.exe`. Hover over the **center** of a tile to expand it in place. **Drag its edge or label** to reposition it. Click a folder to go deeper, press Backspace to go back, and move the pointer away to collapse. Exit from the system tray to return to your usual desktop. The current preview is unsigned.
