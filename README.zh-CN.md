<div align="center">

<h1>
  <img alt="CandyPlayer 徽标" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>基于 Rust、GPUI 0.3 与 <code>libmpv</code> 的轻量级跨平台本地音视频播放器。</strong></p>

<p>支持零拷贝硬件解码、10-bit HDR 色彩输出与克制的原生 GPU 界面，<br>覆盖 Windows（x86_64）与 macOS（Apple Silicon / Intel），解压即可播放。</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI 状态" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#下载与安装"><img alt="支持平台" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#开源协议"><img alt="Apache-2.0 协议" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="累计下载" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="下载 Windows 与 macOS 版本" src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>

</div>

> **系统要求：** 64 位 Windows 10 / 11（`x86_64`）或 macOS 13 及以上（Apple Silicon `arm64` / Intel `x86_64`）。  
> **版本状态：** v0.1.0 提供内嵌 `libmpv` 的独立压缩包，每个版本均附带 `SHA256SUMS.txt` 校验文件。  
> **关于项目：** CandyPlayer 是作者借助 AI 辅助开发的个人项目，用来满足自己日常本地观影与音频播放习惯——把零拷贝硬解、10-bit HDR 色彩输出和轻量原生 GPU 界面收进同一个跨平台播放器。功能取舍与默认行为偏向个人使用方式，按 Apache-2.0 协议开源，欢迎试用、反馈或自行修改。

## 下载与安装

前往 [GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest) 下载对应系统的单层压缩包并解压。压缩包已包含运行所需的 `libmpv` 动态库，无需安装器或额外运行时。

| 平台 | 架构 | 安装包 | 视频后端与硬解 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR 直通） |
| **macOS 13+** | Apple Silicon（`M1`–`M4`） | `CandyPlayer-v*-macos-arm64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox` 硬解） |
| **macOS 13+** | Intel（`x86_64`） | `CandyPlayer-v*-macos-x86_64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox` 硬解） |

> [!NOTE]
> **macOS 首次启动提示**：当前版本使用本地 Ad-hoc 自签名，尚未经过 Apple 公证。若首次打开提示“无法验证开发者”或“已损坏”，解压后在终端执行一次：
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 或前往「系统设置 → 隐私与安全性」点击「仍要打开」。

## 功能一览

| 功能 | 说明 |
| :--- | :--- |
| **HDR&#8288;&nbsp;与&#8288;色&#8288;彩** | Windows 支持 10-bit HDR10 / Dolby Vision 直通，按显示器色域与峰值亮度在 HDR 直通和 SDR `bt.2446a` 动态色调映射间切换；内置 Windows HDR 桌面 SDR Gamma 2.2 PQ 防发灰修正，以及 HDR 模式下约 140 nits 的 OSD/字幕抑光（`#D4DAE2`）。 |
| **硬&#8288;件&#8288;解&#8288;码** | Windows 默认启用 `d3d11va`，macOS 默认启用 `VideoToolbox`，解码异常时自动回退到软解。 |
| **音&#8288;频&#8288;链&#8288;路** | 基于 `libmpv` 原生 `libswresample` 矩阵实现多声道转立体声中置人声 `+2.5 dB` 补偿与防破音归一化；支持 HDMI AVR/eARC 独占源码直通（非 AVR 设备自动回退无损 PCM）、独立纯音频视图与最高 500% 音量增益。 |
| **观&#8288;影&#8288;界&#8288;面** | 基于 `gpui 0.3` 的无边框原生 GPU 画布（`Mineral Cobalt Cinema` 主题），支持 Windows `14px` 屏幕贴边磁吸（按住 `Alt` 临时取消）、三态窗口缩放（适应窗口 / 适应画面 `85%` 去黑边 / 定宽去黑边）、窗口位置记忆与全屏系统时钟。 |
| **播&#8288;放&#8288;工&#8288;具** | 进度条悬停帧预览、右键 A-B 循环与片头/片尾跳过、底部 5 类浮层（倍速 / 画面 / 声音 / 字幕 / 工具）、GIF 截取、故事板拼接（内置 `Y_avg > 18.0` 黑帧过滤）、`Ctrl+G` / `Cmd+G` 精确跳转，以及播完后退出/睡眠/锁屏/关机（附 15 秒倒计时）。 |
| **列&#8288;表&#8288;与&#8288;检&#8288;索** | 侧边播放列表抽屉支持多选、拖拽重排、排序、已播/未播筛选、同目录剧集自动匹配与 SQLite WAL + FTS5 快速检索，并支持切换至迷你音频模式。 |
| **字&#8288;幕&#8288;与&#8288;歌&#8288;词** | 自动修复 `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` 字幕编码，支持双字幕渲染与同目录 `Fonts/` 沙盒挂载（不改动系统字体）；内置 `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 歌词解析。 |
| **语&#8288;言&#8288;与&#8288;热&#8288;键** | 内置简体中文、繁体中文、English、日本語四种界面语言，提供 `PotPlayer` / `IINA` / `VLC` 三套快捷键预设，支持自由改键与退格解绑。 |

## 数据目录与便携模式

启动时，CandyPlayer 会检查可执行文件同级目录是否存在 `data/` 文件夹：

- **便携模式**：若同级存在 `data/`，配置（`config.toml`、`keymaps.toml`、`engine.conf`）、媒体库（`library.db`）、缩略图缓存（`cache/`）与日志都会保存在该目录内，不写入系统目录。
- **常规模式**：
  - **Windows**：`%LOCALAPPDATA%\CandyPlayer\`
  - **macOS**：`~/Library/Application Support/CandyPlayer/`

日常磁盘日志默认关闭（无日常磁盘写入）。仅在发生未捕获 `panic` 时写入 `logs/crash.log`；需要排障时可在「偏好设置 → 高级」中即时开启脱敏调试日志。

## 架构概览

项目按五层 Cargo Workspace 划分，保持严格的单向依赖：

```text
candy-ui（GPUI 0.3 原生 GPU 界面与交互编排）
  ├──► candy-engine（libmpv 2.x 动态绑定、macOS CAOpenGLLayer 桥接、智能音画策略、故事板与 MediaInfo）
  ├──► candy-platform（Win32 HDR 宿主 / macOS NSWindowBelow 宿主、显示器/GPU 探针、音频端点与系统集成）
  ├──► candy-network（SMB / NFS / WebDAV / DLNA 数据源抽象、预读策略与更新状态机）
  └──► candy-core（纯 Rust 领域模型、SQLite WAL + FTS5、配置与快捷键、字幕/歌词/标签解析）
```

<details>
<summary>工程设计说明与目录结构</summary>

### 渲染与运行时实现

- **Windows 双层零拷贝合成**：`candy-platform` 创建 `WS_POPUP | WS_DISABLED` 底层 `video_hwnd`，交由 `libmpv --wid` 运行 `vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`，保留硬解与 10-bit PQ/HLG DirectFlip/MPO 直通；上层 `ui_hwnd` 使用未修改源码的 `gpui 0.3`（`WindowBackgroundAppearance::Transparent` 预乘 Alpha），在 `WM_WINDOWPOSCHANGED` 中 1:1 锁定贴合。
- **macOS 双窗口 OpenGL 管线**：`MacVideoHost` 在透明 Metal 主窗口下方挂载无边框、鼠标穿透的 `NSWindowBelow` 子窗口；`candy-engine` 通过 `vo=libmpv` Render API 与自研 Objective-C `CAOpenGLLayer`（`macos_gl_layer.m`）完成帧调度、Retina `backingScaleFactor` 同步与 `VideoToolbox` 硬解，文字渲染使用 CoreText（`font-kit`）。
- **运行时动态加载 `libmpv`**：`candy-engine` 通过 `libloading` 按「环境变量 `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 可执行文件同级目录 → 工作区 `bin/` → 系统动态库路径」顺序查找 `libmpv-2.dll` / `libmpv.2.dylib`。未找到时自动回退至 `MockPlaybackEngine`，保证纯 Rust 单元测试可独立运行。
- **纯领域层隔离（`candy-core`）**：不依赖 UI 框架、FFI 或系统 API，内置 SQLite WAL 与 `PRAGMA quick_check` 损坏自愈、FTS5 检索、200 MB 磁盘 LRU 缩略图缓存，以及三态参数持久化（全局持久化 / 单片记忆 / 切片归零）。

### 目录结构

```text
CandyPlayer/
├── Cargo.toml                  # Workspace 根配置（Rust 2024, resolver = "3"）
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja 语言包
│   ├── icons/                  # 应用与 5 类文档矢量图标（Windows/macOS 共用）
│   └── themes/                 # Mineral Cobalt Cinema 主题令牌
├── bin/                        # 本地开发期放置 libmpv 动态库（已忽略）
├── scripts/
│   ├── libmpv/                 # 自定义 GPL 精简版 libmpv 构建脚本与 Smoke Test
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 打包与 .app 封装脚本
└── crates/
    ├── candy-core/             # 领域模型、SQLite 存储、字幕/歌词/标签/列表解析
    ├── candy-engine/           # libmpv FFI、macOS CAOpenGLLayer 桥接、智能音画策略与 MediaInfo
    ├── candy-platform/         # Windows / macOS 窗口宿主、显示器/音频/电源/凭据/文件关联
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 协议抽象、预读策略与更新状态机
    └── candy-ui/               # GPUI 0.3 桌面客户端与视图组件
```

</details>

## 从源码构建

### 环境要求

- **操作系统**：Windows 10 / 11（64 位）或 macOS 13+（Apple Silicon / Intel，需安装 Xcode Command Line Tools）
- **Rust 工具链**：Rust 1.85+（支持 Rust Edition 2024）
- **运行时 `libmpv`**：
  - **Windows**：将 `libmpv-2.dll`（可通过 `.github/workflows/build-libmpv.yml` 构建精简版，也兼容 `zhongfly/mpv-winbuild` 与 `shinchiro/mpv-winbuild-cmake`，详见 [scripts/libmpv/README.md](scripts/libmpv/README.md)）放入 `bin/libmpv-2.dll` 或 `CandyPlayer.exe` 同级目录。
  - **macOS**：开发期可运行 `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` 获取精简版 `libmpv.2.dylib` 并用 `CANDY_MPV_DLL` 指定，或直接使用 Homebrew 的 `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）。

### 常用命令

```bash
# 代码静态检查（要求零警告）
cargo clippy --workspace --all-targets -- -D warnings

# 运行全工作区测试
cargo test --workspace

# 启动桌面客户端（支持传入本地媒体文件或目录路径）
cargo run -p candy-ui -- [可选媒体路径]

# 构建 Release 可执行文件
cargo build --release -p candy-ui
```

<details>
<summary>macOS 本地打包 <code>.app</code></summary>

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

</details>

## 当前版本与规划

- **v0.1.0（当前版本）**：
  - Windows `x86_64` 绿色便携版（双窗口 10-bit HDR 合成、`d3d11va` 硬解、文件关联与完整 GPUI 界面）。
  - macOS `arm64` / `x86_64` 独立 `.app`（CoreText 字体渲染、`vo=libmpv` `CAOpenGLLayer` + `VideoToolbox` 硬解、AppKit 双窗口 Retina 同步与 CI OpenGL 解码冒烟验证）。
  - 底层网络协议栈就绪（`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象与 256 MB 远端预读引擎）。
- **后续规划**：
  - 局域网 / NAS 书签管理与远端目录浏览界面。
  - macOS Apple Developer 公证与 `.dmg` 镜像分发。
  - 在线更新 Manifest 与签名校验接入。

## Candy 系列与致谢

CandyPlayer 与 Candy 系列其他项目共用图形语言与矿钴色阶：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows 原生效率工具）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android GitHub 订阅与多商店更新工具）与 [CandyPack](https://github.com/JeffioZ/CandyPack)（轻量级 Rust 序列化库）。

界面与解码内核基于 [GPUI](https://github.com/zed-industries/zed)、[libmpv](https://mpv.io/)，macOS 预编译内核使用 [media-kit](https://github.com/media-kit/media-kit) 的 `libmpv` 构建。

## 开源协议

CandyPlayer 源码采用 [Apache-2.0](Cargo.toml) 协议发布；预编译压缩包内嵌的第三方 `libmpv` 动态库遵循其各自上游开源协议（GPL / LGPL）。
