# CandyPlayer

[![Release](https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?style=flat-square)](https://github.com/JeffioZ/CandyPlayer/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&label=CI&style=flat-square)](https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20(arm64%20%2F%20x86__64)-2563EB?style=flat-square)](#下载与安装)
[![License](https://img.shields.io/badge/license-Apache--2.0-10B981?style=flat-square)](#开源协议)

CandyPlayer 是一款基于 **Rust**、**GPUI 0.3** 与 **`libmpv`** 构建的轻量级跨平台本地音视频播放器，现已支持 **Windows（x86_64）** 与 **macOS（Apple Silicon `arm64` / Intel `x86_64`）**，主打零拷贝硬件解码、10-bit HDR 精准色彩与克制流畅的原生 GPU 观影界面。

## 下载与安装

前往 [**GitHub Releases**](https://github.com/JeffioZ/CandyPlayer/releases/latest) 下载对应系统的单层压缩包（解压即用，均已内嵌运行时所需的 `libmpv` 动态库，无需额外安装依赖）：

| 平台 | 架构 | 安装包 | 视频后端与硬解 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR 直通） |
| **macOS 13+** | Apple Silicon (`M1`–`M4`) | `CandyPlayer-v*-macos-arm64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox` 硬解） |
| **macOS 13+** | Intel (`x86_64`) | `CandyPlayer-v*-macos-x86_64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox` 硬解） |

> **macOS 首次启动提示**：当前版本采用本地 Ad-hoc 自签名（尚未经过 Apple 公证）。若首次打开提示“无法验证开发者”或“已损坏”，解压后在终端执行一次：
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 或在「系统设置 → 隐私与安全性」中点击「仍要打开」即可正常使用。

## 核心特性

- **高性能画质与智能音画策略**
  - **Windows 10-bit HDR / Dolby Vision 直通**：支持基于显示器色域与峰值亮度的 HDR 直通 / SDR `bt.2446a` 动态色调映射切换、Windows HDR 桌面 SDR Gamma 2.2 PQ 防发灰修正，以及 HDR 模式下约 140 nits OSD/字幕抑光（`#D4DAE2`）。
  - **硬件零拷贝解码**：Windows 默认启用 `d3d11va`，macOS 默认启用 `VideoToolbox`，异常时自动无缝回退软解。
  - **发烧级音频链路**：支持基于 `libmpv` 原生 `libswresample` 矩阵的多声道转立体声中置人声 `+2.5 dB` 补偿与防破音归一化、HDMI AVR/eARC 独占源码直通（非 AVR 设备自动回退无损 PCM）、以及独立音频模式与 500% 音量增益。
- **Mineral Cobalt Cinema 原生 GPU 界面**
  - 基于 `gpui 0.3` 打造无边框画布，支持贴边磁吸（`14px` 阈值，按住 `Alt` 临时取消）、三态窗口缩放策略（适应窗口 / 适应画面 `85%` 去黑边 / 定宽去黑边）、窗口位置记忆与全屏系统时钟。
  - 进度条悬停视频帧预览、右键 A-B 循环与片头/片尾跳过、底部 5 类浮层（倍速 / 画面 / 声音 / 字幕 / 工具）、GIF 动图截取、故事板拼接（内置 `Y_avg > 18.0` 黑帧过滤）、`Ctrl+G` / `Cmd+G` 精确时间跳转与播完后定时动作（退出/睡眠/锁屏/关机 + 15 秒安全倒计时）。
  - 迷你音频模式与侧边播放列表抽屉（多选、拖拽重排、排序、已播/未播筛选、同目录剧集自动匹配与 FTS5 快速检索）。
- **字幕、歌词与多语言**
  - 多编码字幕自动修复（UTF-8 / GB18030 / Big5 / Shift-JIS），支持双字幕渲染与同级 `Fonts/` 沙盒挂载（不污染系统字体）；内置 LRC / ELRC / TTML / YRC / QRC / SRT / VTT / ASS 歌词解析。
  - 内置简体中文、繁体中文、English、日本語四语界面，以及 `PotPlayer` / `IINA` / `VLC` 三套快捷键预设，支持自由改键与退格解绑。

## 架构概览

项目采用 Cargo Workspace 五层单向依赖划分，禁止反向或跨层循环引用：

```text
candy-ui (GPUI 0.3 原生 GPU 界面与交互编排)
  ├──► candy-engine (libmpv 2.x 动态绑定、macOS CAOpenGLLayer 桥接、智能音画策略、故事板与 MediaInfo)
  ├──► candy-platform (Win32 HDR 宿主 / macOS NSWindowBelow 宿主、显示器/GPU 探针、音频端点与系统集成)
  ├──► candy-network (SMB / NFS / WebDAV / DLNA 数据源抽象、预读策略与更新状态机)
  └──► candy-core (纯 Rust 领域模型、SQLite WAL + FTS5、配置与快捷键、字幕/歌词/标签解析)
```

### 核心工程设计

- **双层零拷贝合成（Windows）**：`candy-platform` 创建 `WS_POPUP | WS_DISABLED` 底层 `video_hwnd` 交由 `libmpv --wid` 独占运行 `vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`，保留显卡硬解与 10-bit PQ/HLG DirectFlip/MPO 直通；上层 `ui_hwnd` 由原版 `gpui 0.3` 以 `WindowBackgroundAppearance::Transparent`（DirectComposition 预乘 Alpha）创建，在 `WM_WINDOWPOSCHANGED` 中 1:1 锁定贴合并消除非客户区白边，无需分支修改 `gpui` 源码。
- **双窗口 OpenGL 渲染管线（macOS）**：`MacVideoHost` 在 GPUI 透明 Metal 主窗口下方挂载无边框、鼠标穿透的 `NSWindowBelow` 子窗口；`candy-engine` 通过 `libmpv` 官方 `vo=libmpv` Render API + 自研 Objective-C `CAOpenGLLayer`（`macos_gl_layer.m`）完成离屏/在屏帧调度、Retina `backingScaleFactor` 同步与零拷贝 `VideoToolbox` 硬解，同时启用 `gpui_platform` 的 `font-kit`（CoreText `AppleTextSystem`）原生渲染中英日字体。
- **运行时动态加载 `libmpv`**：`candy-engine` 通过 `libloading` 在运行时优先读取环境变量 `CANDY_MPV_DLL`，其次按「应用内 `Contents/Frameworks/`（macOS）→ 可执行文件同级目录 → 工作区 `bin/` → 系统动态库路径」顺序查找 `libmpv-2.dll` / `libmpv.2.dylib`。未检测到动态库时自动回退至 `MockPlaybackEngine`，保证纯 Rust 单元测试可独立运行。
- **纯领域层隔离（`candy-core`）**：不依赖任何 UI 框架、FFI 或平台 API，内置 SQLite WAL 存储与 `PRAGMA quick_check` 损坏自愈、FTS5 快速检索、200 MB 磁盘 LRU 缩略图缓存及三态参数持久化（全局持久化 / 单片记忆 / 切片归零）。

## 目录结构

```text
CandyPlayer/
├── Cargo.toml                  # Workspace 根配置（Rust 2024, resolver = "3"）
├── assets/
│   ├── i18n/                   # zh-CN / zh-TW / en / ja 语言包
│   ├── icons/                  # 应用与 5 类文档矢量图标（Windows/macOS 共用）
│   └── themes/                 # Mineral Cobalt Cinema 主题令牌定义
├── bin/                        # 本地开发期放置 libmpv 动态库（已加入 .gitignore）
├── scripts/
│   ├── libmpv/                 # 自定义 GPL 精简版 libmpv 构建脚本与 Smoke Test
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 打包与 .app 封装脚本
└── crates/
    ├── candy-core/             # L1 领域模型、SQLite 存储、字幕/歌词/标签/列表解析
    ├── candy-engine/           # L2 libmpv FFI、macOS CAOpenGLLayer 桥接、智能音画策略与 MediaInfo
    ├── candy-platform/         # Windows / macOS 原生窗口宿主、显示器/音频/电源/凭据/文件关联适配
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 协议抽象、预读策略与更新状态机
    └── candy-ui/               # L3 GPUI 0.3 桌面客户端与视图组件
```

## 从源码构建与运行

### 环境要求

- **操作系统**：Windows 10 / 11（64-bit）或 macOS 13+（Apple Silicon / Intel，需 Xcode Command Line Tools）
- **Rust 工具链**：Rust 1.85+（支持 Rust Edition 2024）
- **运行时 `libmpv`**：
  - **Windows**：将 `libmpv-2.dll`（推荐使用 `.github/workflows/build-libmpv.yml` 构建的 GPL 播放精简版，亦兼容 `zhongfly/mpv-winbuild` 与 `shinchiro/mpv-winbuild-cmake`，详见 [scripts/libmpv/README.md](scripts/libmpv/README.md)）放入 `bin/libmpv-2.dll` 或与 `CandyPlayer.exe` 同级目录。
  - **macOS**：开发期可通过 `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` 获取精简版 `libmpv.2.dylib` 并通过 `CANDY_MPV_DLL` 指定，或直接使用 Homebrew `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）。

### 常用命令

```bash
# 代码静态检查（零警告要求）
cargo clippy --workspace --all-targets -- -D warnings

# 运行全工作区测试
cargo test --workspace

# 启动桌面客户端（支持传入本地媒体文件或目录路径）
cargo run -p candy-ui -- [可选媒体路径]

# 构建 Release 可执行文件
cargo build --release -p candy-ui
```

#### macOS 本地打包 `.app`

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

## 数据目录与便携模式

CandyPlayer 启动时自动检测可执行文件同级目录是否存在 `data/` 文件夹：

- **便携模式**：若可执行文件同级存在 `data/`，所有配置（`config.toml`、`keymaps.toml`、`engine.conf`）、数据库（`library.db`）、缩略图缓存（`cache/`）与崩溃日志均写入该 `data/` 目录，不读写系统目录。
- **常规模式**：
  - Windows：`%LOCALAPPDATA%\CandyPlayer\`
  - macOS：`~/Library/Application Support/CandyPlayer/`

日志系统默认关闭日常磁盘写入（零日常磁盘 I/O），仅在发生 `panic` 时写入 `logs/crash.log`，或在「偏好设置 → 高级」中手动开启调试日志后输出脱敏运行日志。

## 当前版本与后续规划

- **v0.1.0（当前正式版）**：
  - Windows x86_64 绿色便携版（双窗口 10-bit HDR 合成、`d3d11va` 硬解、文件关联与完整 GPUI 界面）。
  - macOS `arm64` / `x86_64` 独立 `.app`（CoreText 字体渲染、`vo=libmpv` `CAOpenGLLayer` + `VideoToolbox` 硬解、AppKit 双窗口与 Retina 适配、CI 实机 OpenGL 解码冒烟验证）。
  - 底层网络协议栈就绪（WebDAV / SMB / DLNA / NFS 抽象与 256 MB 远端缓冲引擎）。
- **后续版本规划**：
  - 局域网 / NAS 书签管理与远端目录浏览 UI。
  - macOS Apple Developer 公证与 `.dmg` 镜像分发。
  - 在线更新 Manifest 与签名校验接入。

## 开源协议

CandyPlayer 自身源码采用 [Apache-2.0](Cargo.toml) 协议发布；预编译发布包中内嵌的第三方 `libmpv` 动态库遵循其上游开源协议（GPL / LGPL）。
