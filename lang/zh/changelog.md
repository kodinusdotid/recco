# 更新日志

Recco 的所有重要改动都记录在这里。格式遵循 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循[语义化版本](https://semver.org/lang/zh-CN/)。

## [Unreleased]

### Added

- 新增马来语、俄语和简体中文。

### Changed

- 录制预览占用的处理器资源更少。
- 视频队列占用的内存现在设有上限，编码器跟不上时不会再持续增长。
- 印尼语和英语文本的术语更加统一。

### Fixed

- 质量设置现在对仅支持恒定质量的 VA-API 编码器生效。
- 录制暂停期间输入的按键不会再出现在视频中。
- Recco 保存输出时不会覆盖文件，也不会跟随符号链接。
- 过大的徽标或图像不会再耗尽内存。
- 打开文件按钮只打开视频或图像文件。

## [0.5.1] - 2026-12-23

### Added

- “关于”页面的更新日志现在跟随应用语言：印度尼西亚语或英语。

### Changed

- 所有版本的更新日志改写为简短、统一的条目。

### Fixed

- AppImage 现在可以在未设置 `XDG_DATA_DIRS` 的系统上启动。

## [0.5.0] - 2026-12-23

### Added

- “视频”页面新增“徽标和水印”选项：关、角标徽标或水印栏。
- 可以把自己的徽标（透明 PNG 或 JPG）放在任一角落，并设置其高度。
- 视频下方可加水印栏，高度为 10%，颜色自选。视频会相应缩小，画面不会被遮挡。
- 水印栏左侧显示录制时间（不计暂停，使用 JetBrains Mono 字体），右侧显示 Recco 徽标或你的徽标。
- 可在任一角落显示 FPS 计数器。它统计每秒来自屏幕的新帧数，因此画面静止时数值较低。
- 以上内容都会出现在视频和预览中，默认关闭。位于底部边缘的按键显示会移到水印栏上方。
- 每次录制结束后，日志会记录屏幕帧数和视频帧数。

### Changed

- 按键显示中的鼠标标签（单击和滚动）跟随应用语言。
- 印度尼西亚语界面文字更简洁，术语前后一致。
- 说明文字的行距更宽松。
- 录制更轻量，1080p60 下丢帧更少。相同比特率下，x264 的画面略微柔和。
- `.deb` 和 RPM 软件包推荐安装硬件编码器插件和 JetBrains Mono 字体。

### Fixed

- 使用 VA-API 编码器（例如 Intel 核显上的 `vah264lpenc`）录制时，不会再无法开始。对仅支持恒定质量的编码器，
  比特率不起作用。
- 在 Linux 上，Recco 会立即复制每一帧屏幕画面，避免 GNOME 跳过它。

## [0.4.1] - 2026-12-20

### Fixed

- 当全局快捷键需要系统授权时，Recco 启动或保存快捷键时不会再崩溃。在 0.4.0 中，授权之后每次启动都会出现
  这一问题。

## [0.4.0] - 2026-12-20

### Added

- 新增“报告问题”页面（Alt+8）：介绍如何在 GitHub 上报告，可复制系统信息、打开日志文件夹。Recco 本身不发送
  任何内容。
- GitHub 报告表单会询问版本、软件包类型、发行版和系统信息。
- 面向其他发行版的 x86_64 AppImage（`make build:appimage`），不含 x264、FFmpeg 和 fdk-aac。系统装有相应编码器时
  可使用 MP4/MOV。尚未附在 Releases 中。
- 系统信息（Ctrl+D）显示软件包类型、GStreamer 和 PipeWire 版本、发行版、会话、桌面环境和门户。
- 缺少组件的提示会给出你所用发行版（apt、dnf、pacman、zypper）对应的软件包名称。
- 实验性的 Windows 和 macOS 代码，界面相同。从未在真实设备上运行过。
- Flatpak 配方、Arch PKGBUILD 和 RPM spec，均尚未构建过。
- 用快捷键控制录制且 Recco 未获得焦点时，发送录制状态通知。开关位于“常规”中。
- 新增 `recco --toggle-record`、`--pause` 和 `--screenshot` 命令，可绑定到桌面环境的按键。

### Changed

- “Recco 未获得焦点时也生效”现改为“其他应用处于活动状态时”：自动（默认）、开或关。
- 在系统授权对话框出现之前，“主页”会先给出**继续**和**以后再说**供选择。
- 快捷键由系统管理时，**更改…** 会打开系统快捷键设置。
- 系统信息新增快捷键部分。

### Fixed

- 录制快捷键在其他应用处于活动状态时即可使用，无需打开开关。
- 快捷键连接丢失时会显示在快捷键页面上，自动重试一次，也可以点击**重试**恢复。
- 按一次快捷键不会再同时开始和停止录制。
- 在系统设置中更改的按键会立即显示在 Recco 中。

## [0.3.4] - 2026-12-20

### Fixed

- 按键显示能正确显示用 Shift 输入的大写字母和符号，例如“Hello!”。

## [0.3.3] - 2026-12-20

### Changed

- `.deb` 软件包会安装 MP4 和 MOV 编码器，因此使用 `--no-install-recommends` 安装时不会缺少 MP4。

## [0.3.2] - 2026-12-20

### Fixed

- 更改语言后立即应用到所有页面，无需重启 Recco。

## [0.3.1] - 2026-12-20

### Added

- 发布步骤已写成项目技能，使每次发布都按相同顺序进行。

## [0.3.0] - 2026-12-20

### Added

- 界面提供印度尼西亚语和英语。当时更新日志仍为印度尼西亚语。
- `apt remove` 会关闭 Recco 并保存正在进行的录制。`apt purge` 还会删除设置、日志和缩略图。录制和截图会保留。

### Changed

- 按键显示将打字内容以单词形式显示在一个面板中。组合键和特殊键仍显示为按键。
- 字母按美式键盘布局处理，暂不处理 Caps Lock。
- “主页”上的模式卡片更紧凑。

## [0.2.2] - 2026-12-20

### Added

- “关于”页面显示各版本的更新日志。

### Changed

- “主页”和录制列表中的描述改为完整句子。
- 编码器名称改得通顺易读，例如“软件 VP9（vp9enc）”。
- Recco 在录制、恢复和截图之后释放未使用的内存。

### Fixed

- “视频”标签页上的缩略图宽度重新保持一致。

## [0.2.1] - 2026-12-20

### Added

- “主页”新增“截图”标签页，显示最近八张截图及其详细信息。

### Changed

- “主页”现在有三个标签页：录制、视频和截图。
- “录制”标签页显示四个模式方块和一张模式说明卡片。
- “开始录制”和“截图”合为一个按钮组。
- “视频”标签页包含最近的录制、文件夹和空间不足警告。

## [0.2.0] - 2026-12-20

### Added

- 可选择截图格式：PNG、JPG、JPEG、GIF 或 WebP。
- 按键显示：按下的按键绘制到视频中，位置、大小、颜色和持续时间均可调整。
- 在 Wayland 上，按键显示需要 `input` 用户组。按下的按键不会保存到文件或日志。

### Changed

- 侧边栏现在是圆角面板。
- “视频”页面分为“录制区域”和“视频输出”。
- 录制文件夹和文件名归为一组。
- 工具栏中的音频来源改为带电平表的图标按钮。
- 窗口更小：760 × 600，最窄 640 px。
- 卡片以细边框代替阴影。

## [0.1.0] - 2026-12-19

首次发布。

### Added

#### 录制

- 通过 XDG ScreenCast 门户和 PipeWire 录制屏幕、窗口或区域。
- “鼠标周围”模式：跟随指针的固定尺寸区域，可使用预设或自定义尺寸。
- 支持 MP4、MOV、MKV 和 WebM 格式，可自动选择。
- 系统音频和麦克风，可混合或分为两条音轨。
- 暂停、倒计时、录制计时器和音频电平表。
- 中断的录制可以恢复。

#### 界面

- 控制面板，包含工具栏、侧边栏和设置页面。
- 橙色与藏青配色，支持跟随系统、深色或浅色主题。
- “主页”显示最近的录制。
- 可配置的键盘快捷键，包括全局快捷键。
- 带前缀的文件命名规则。绝不覆盖现有文件。
- “系统信息”和“致谢”对话框。
- Recco 应用图标和 Font Awesome Free 图标。

#### 发布

- `make build:release` 生成 `.deb` 软件包、校验和与 `build-info.txt`。
- GitHub Actions 检查每个拉取请求，并为 `v*` 标签附上 `.deb`。

### Changed

- “鼠标周围”的尺寸以屏幕为上限，而不是 4096 像素。
- 该模式启用时，“鼠标周围”设置移到“视频”页面顶部。

### Fixed

- 可以保存“全屏”的“鼠标周围”尺寸。
- 在宽度或高度字段中输入的数字不会再丢失。
- 不可用的模式不再能被选中。
- x264 不再拒绝奇数尺寸。
- 修正了“关于”对话框中的许可证文本。

### 开发

- `scripts/dev-env.sh` 可以安全地重复加载，不再添加不需要的 clang 头文件。
- rust-analyzer 使用单独的构建文件夹。
- 无需 root 的构建、crate 边界检查和测试脚本。

[Unreleased]: https://github.com/kodinusdotid/recco/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.5.1
[0.5.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.5.0
[0.4.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.4.1
[0.4.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.4.0
[0.3.4]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.4
[0.3.3]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.3
[0.3.2]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.2
[0.3.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.1
[0.3.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.3.0
[0.2.2]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.2
[0.2.1]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.1
[0.2.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.2.0
[0.1.0]: https://github.com/kodinusdotid/recco/releases/tag/v0.1.0
