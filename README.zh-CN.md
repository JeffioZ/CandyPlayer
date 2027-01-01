<div align="center">

<h1>
  <img alt="CandyPlayer 徽标" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>基于 Rust 与 <code>libmpv</code> 的轻量级跨平台本地音视频播放器——单文件覆盖 Windows 7 SP1–11 与 macOS。</strong></p>

<p>支持零拷贝硬件解码、10-bit HDR 色彩输出与克制的原生 GPU 界面，<br>覆盖 Windows 7 SP1–11（x86_64）与 macOS 13+（Apple Silicon / Intel），解压即可播放。</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI 状态" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#下载与安装"><img alt="支持平台" src="https://img.shields.io/badge/platform-Windows%207%E2%80%9311%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#开源协议"><img alt="Apache-2.0 协议" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="累计下载" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="下载 Windows 与 macOS 版本" src="https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <strong>简体中文</strong> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>

</div>

> **系统要求：** 64 位 Windows 7 SP1 – 11（`x86_64`）或 macOS 13 及以上（Apple Silicon `arm64` / Intel `x86_64`）。  
> **版本状态：** v0.2.0 提供内嵌 `libmpv` 的独立绿色便携压缩包，并新增 **Plan C 全系统统一客户端**（约 `8–9 MB` 单 exe 覆盖 Windows 7 SP1 – 11）。每个正式版本均附带 `SHA256SUMS.txt` 校验文件。  
> **关于项目：** CandyPlayer 是作者借助 AI 辅助开发的个人项目，用来满足自己日常本地观影与音频播放习惯——把零拷贝硬解、10-bit HDR 色彩输出和轻量原生 GPU 界面收进同一个跨平台播放器。功能取舍与默认行为偏向个人使用方式，按 Apache-2.0 协议开源，欢迎试用、反馈或自行修改。

## 下载与安装

前往 [GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)（或最新 GitHub Actions CI 产物）下载对应系统的单层压缩包并解压，无需安装器或额外 VC++ 运行库。

| 平台 | 架构 | 安装包 | 视频后端与硬解 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11（Plan C 统一版）** | `x86_64` | `CandyPlayer-Win7-Demo-x86_64.zip` | 自研原生 `D3D11 + DirectComposition` UI + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR 直通） |
| **Windows 7 SP1 / 8.1（Plan C 统一版）** | `x86_64` | *（同一个单 exe）* | 自动回退单窗口 `OpenGL`（3.3 → 2.1）+ `vo=libmpv` OpenGL Render API |
| **Windows 10 / 11（GPUI 经典版）** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `gpui 0.3` + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR 直通） |
| **macOS 13+** | Apple Silicon（`M1`–`M4`）/ Intel（`x86_64`） | `CandyPlayer-v*-macos-{arm64,x86_64}.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox` 硬解） |

> [!NOTE]
> **macOS 首次启动提示**：当前版本使用本地 Ad-hoc 自签名，尚未经过 Apple 公证。若首次打开提示“无法验证开发者”或“已损坏”，解压后在终端执行一次：
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 或前往「系统设置 → 隐私与安全性」点击「仍要打开」。

## 功能一览

| 功能 | 说明 |
| :--- | :--- |
| **HDR&#8288;&nbsp;与&#8288;色&#8288;彩** | Windows 10/11 支持 10-bit HDR10 / Dolby Vision 直通，按显示器色域与峰值亮度在 HDR 直通和 SDR `bt.2446a` 动态色调映射间切换；内置 Windows HDR 桌面 SDR Gamma 2.2 PQ 防发灰修正，以及 HDR 模式下约 140 nits 的 OSD/字幕抑光（`#D4DAE2`）。 |
| **动态双后端（Plan C）** | 约 `8–9 MB` 单一 Windows 可执行文件在 Win10/11 动态加载 `dcomp.dll` 运行原生 `D3D11 + DirectComposition` 透明 UI 与 10-bit HDR 视频叠加，在 Win7 SP1 或老旧驱动上自动无感回退为单窗口 `OpenGL`（内置 `.d3d11_probe` 防崩溃哨兵，支持 `CANDY_RENDERER=auto\|d3d11\|opengl` 强制切换）。 |
| **硬&#8288;件&#8288;解&#8288;码** | Windows 默认启用 `d3d11va`，macOS 默认启用 `VideoToolbox`，解码异常时自动回退到软解。 |
| **音&#8288;频&#8288;与&#8288;舞&#8288;台** | 基于 `libmpv` 原生 `libswresample` 矩阵实现多声道转立体声中置人声 `+2.5 dB` 补偿与防破音归一化；支持 HDMI AVR/eARC 独占源码直通、最高 500% 音量增益、独立纯音频舞台（**720ms 线性光 4-Cloud 高斯环境光平滑过渡** + FNV-1a 同专辑零解码封面缓存）以及重构版迷你音乐模式（`Ctrl+M`）。 |
| **观&#8288;影&#8288;界&#8288;面** | 无边框原生 GPU 画布（`Mineral Cobalt Cinema` 主题），支持多屏拔屏安全的窗口几何记忆、静止 0-FPS 休眠、光学居中热键胶囊、画布/列表/时间轴三类右键菜单与全屏实时时钟/电池状态胶囊。 |
| **播&#8288;放&#8288;工&#8288;具** | 进度条悬停时间预览、右键 A-B 循环、片头/片尾自动跳过、睡眠定时、6 大底部浮层（倍速 / 画面与色彩 / 声音 / 字幕 / 歌词 / 工具）、基于 `ffmpeg` 的两遍调色板 GIF 截取与故事板拼接（内置 `Y_avg > 18.0` 黑帧过滤）、`Ctrl+G` 精确跳转与 `Ctrl+K` 极速搜索。 |
| **列&#8288;表&#8288;与&#8288;检&#8288;索** | `340px` 右侧播放列表抽屉（列表 / 最近 / 动态章节三栏），支持折叠搜索、多选批量栏、自然剧集排序、导入文件夹子目录询问弹窗、`Ctrl+Z` 删除撤销与 SQLite WAL + FTS5 瞬时检索。 |
| **字&#8288;幕&#8288;与&#8288;歌&#8288;词** | 自动修复 `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` 字幕编码，支持双字幕渲染与同目录 `Fonts/` 沙盒挂载（不改动系统字体）；内置 `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 歌词解析。 |
| **语&#8288;言&#8288;与&#8288;热&#8288;键** | 内置简体中文、繁体中文、English、日本語四种全量界面语言，提供 `PotPlayer` / `IINA` / `VLC` 三套快捷键预设、交互式按键录制，以及 94 种媒体格式文件关联管理。 |

## 数据目录与便携模式

启动时，CandyPlayer 会检查可执行文件同级目录是否存在 `data/` 文件夹：

- **便携模式**：若同级存在 `data/`，配置（`config.toml` 并自动兼容迁移旧版 `settings.toml`、`keymaps.toml`、`engine.conf`）、媒体库（`library.db` 并自动迁移 `library.sqlite`）、缩略图缓存（`cache/`）与日志都会保存在该目录内，不写入系统目录。
- **常规模式**：
  - **Windows**：`%LOCALAPPDATA%\CandyPlayer\`
  - **macOS**：`~/Library/Application Support/CandyPlayer/`

日常磁盘日志默认关闭（无日常磁盘写入）。仅在发生未捕获 `panic` 时写入 `logs/crash.log`；需要排障时可在「偏好设置 → 高级」中即时开启脱敏调试日志。

## 架构概览

项目按严格单向依赖分层组织，**零魔改第三方库**：

```text
candy-win7（Plan C Win7–11 / 全平台统一客户端：winit 0.30 + egui 0.38，D3D11+DComp / OpenGL 双后端）
candy-ui  （GPUI 0.3 桌面客户端：Win10/11 & macOS）
  ├──► candy-engine  （libmpv 2.x 动态绑定、OpenGL Render API、macOS CAOpenGLLayer、智能音画策略）
  ├──► candy-platform（Win7 兼容动态 Win32 API、DualLayerHdrHost、macOS NSWindowBelow 与系统集成）
  ├──► candy-network （SMB / NFS / WebDAV / DLNA 数据源抽象、预读策略与更新状态机）
  └──► candy-core    （纯 Rust 领域模型、SQLite WAL + FTS5、配置与快捷键、字幕/歌词/标签解析）
```

<details>
<summary>工程设计说明与目录结构</summary>

### 渲染与运行时实现

- **Plan C 动态双后端（`crates/candy-win7`）**：直接基于 `winit 0.30` + `egui 0.38` 构建（不依赖 `eframe`）。Win10/11 下使用构建期预编译的 DXBC 着色器驱动自研原生 `D3D11 + DirectComposition` 渲染器（`CreateSwapChainForComposition` + `DXGI_ALPHA_MODE_PREMULTIPLIED` + `FLIP_DISCARD`，支持设备丢失纹理影子恢复），将透明 HUD 精准合成在 `DualLayerHdrHost` 的 10-bit HDR `video_hwnd` 之上；Win7 SP1、老旧显卡、macOS 或 Linux 下自动路由至 `glutin + egui_glow` OpenGL + `vo=libmpv`。所有 Win8+/Win10+ API（`dcomp.dll`、`GetDpiForMonitor`、`GetDpiForWindow`、`GetSystemMetricsForDpi`）均采用运行时动态加载，配合 `x86_64-win7-windows-msvc` + `OldWin`（YY-Thunks + VC-LTL5）及 CI 强制 `scripts/windows/verify_win7_pe.py --gui` 审计，确保静态导入表 100% 符合 Windows 7 SP1 规范。
- **macOS 双窗口 OpenGL 管线**：`MacVideoHost` 在透明 Metal 主窗口下方挂载无边框、鼠标穿透的 `NSWindowBelow` 子窗口；`candy-engine` 通过 `vo=libmpv` Render API 与自研 Objective-C `CAOpenGLLayer`（`macos_gl_layer.m`）完成帧调度、Retina `backingScaleFactor` 同步与 `VideoToolbox` 硬解。
- **运行时动态加载 `libmpv`**：`candy-engine` 通过 `libloading` 按「环境变量 `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 可执行文件同级目录 → 工作区 `bin/` → 系统动态库路径」顺序查找 `libmpv-2.dll` / `libmpv.2.dylib`。未找到时平滑降级为 `MockPlaybackEngine`，不会崩溃。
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
│   ├── libmpv/                 # Win7–11 通用 GPL 精简版 libmpv 构建脚本与 Smoke Test
│   ├── windows/                # Win7 PE 静态导入表与资源审计器（verify_win7_pe.py）
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 打包与 .app 封装脚本
└── crates/
    ├── candy-core/             # 领域模型、SQLite 存储、字幕/歌词/标签/列表解析
    ├── candy-engine/           # libmpv FFI、OpenGL Render API、macOS CAOpenGLLayer、智能音画策略
    ├── candy-platform/         # Win7 兼容 Windows / macOS 宿主、显示器/音频/电源/凭据/文件关联
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 协议抽象、预读策略与更新状态机
    ├── candy-ui/               # GPUI 0.3 桌面客户端与视图组件
    └── candy-win7/             # Plan C 全系统统一客户端（D3D11+DComp / OpenGL，约 8–9 MB）
```

</details>

## 从源码构建

### 环境要求

- **操作系统**：Windows 7 SP1 – 11（64 位）或 macOS 13+（Apple Silicon / Intel，需安装 Xcode Command Line Tools）
- **Rust 工具链**：Rust 1.85+（支持 Rust Edition 2024）；编译 `x86_64-win7-windows-msvc`（`-Zbuild-std`）时需 nightly 与 `rust-src` 组件
- **运行时 `libmpv`**：
  - **Windows**：将 `libmpv-2.dll`（可通过 `.github/workflows/build-libmpv.yml` 开启 `win7_compat=true` 一键编出 `d3d11+gl+msvcrt` 全系统通用版，也兼容 `zhongfly/mpv-winbuild` 与 `shinchiro/mpv-winbuild-cmake`，详见 [scripts/libmpv/README.md](scripts/libmpv/README.md)）放入 `bin/libmpv-2.dll` 或可执行文件同级目录。
  - **macOS**：开发期可运行 `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` 获取精简版 `libmpv.2.dylib` 并用 `CANDY_MPV_DLL` 指定，或直接使用 Homebrew 的 `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）。

### 常用命令

```bash
# 核心工作区静态检查与测试（零警告门禁）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Plan C 全系统统一客户端静态检查与测试
cargo clippy --manifest-path crates/candy-win7/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path crates/candy-win7/Cargo.toml

# 构建 Windows 7 SP1–11 统一 Release 版本（Windows + nightly + rust-src）
cargo build --release --manifest-path crates/candy-win7/Cargo.toml \
  --target x86_64-win7-windows-msvc -Zbuild-std=std,panic_abort --bin CandyPlayer-Win7

# 审计 PE 子系统、嵌入图标/清单/版本资源与 Win7 静态导入表
python scripts/windows/verify_win7_pe.py \
  crates/candy-win7/target/x86_64-win7-windows-msvc/release/CandyPlayer-Win7.exe --gui

# 启动或构建 GPUI 客户端
cargo run -p candy-ui -- [可选媒体路径]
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

- **v0.2.0（当前版本）**：
  - **Plan C Windows 7 SP1–11 统一客户端（`crates/candy-win7`）**：`~8–9 MB` 单 exe 动态路由 Win10/11 `D3D11 + DirectComposition`（真 10-bit HDR）与 Win7 `OpenGL`，全套浮层/抽屉/弹窗/设置/热键胶囊与 GPUI 1:1 对齐，4 语言全量本地化，PE 图标/清单/版本资源完备并通过 `verify_win7_pe.py` 严格审计。
  - **发烧级音频与体验打磨**：720ms 线性光 4-Cloud 高斯音频环境光平滑过渡、FNV-1a 同专辑封面零闪烁缓存、重构版迷你音乐模式、拔屏安全窗口记忆，以及 `--win7-compat`（`d3d11` + `gl` + `msvcrt`）通用 `libmpv-2.dll` 云端构建管线。
  - **macOS `arm64` / `x86_64` 独立 `.app`**：CoreText 字体渲染、`vo=libmpv` `CAOpenGLLayer` + `VideoToolbox` 硬解、AppKit 双窗口 Retina 同步与 CI OpenGL 解码冒烟验证。
  - **底层网络协议栈就绪**：`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象与 256 MB 远端预读引擎。
- **后续规划**：
  - Win7 / Win10 / Win11 真机验收完成后，将 Plan C 统一架构切换为主干默认 Windows 发行版。
  - 局域网 / NAS 书签管理与远端目录浏览界面。
  - macOS Apple Developer 公证与 `.dmg` 镜像分发。

## Candy 系列与致谢

CandyPlayer 与 Candy 系列其他项目共用图形语言与矿钴色阶：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows 原生效率工具）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android GitHub 订阅与多商店更新工具）与 [CandyPack](https://github.com/JeffioZ/CandyPack)（轻量级 Rust 序列化库）。

界面与解码内核基于 [libmpv](https://mpv.io/)、[egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit)、[GPUI](https://github.com/zed-industries/zed)、[OldWin](https://github.com/nicola-s/oldwin)（YY-Thunks & VC-LTL5），macOS 预编译内核使用 [media-kit](https://github.com/media-kit/media-kit) 的 `libmpv` 构建。

## 开源协议

CandyPlayer 源码采用 [Apache-2.0](Cargo.toml) 协议发布；预编译压缩包内嵌的第三方 `libmpv` 动态库遵循其各自上游开源协议（GPL / LGPL）。
