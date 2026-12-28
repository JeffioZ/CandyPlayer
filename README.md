# CandyPlayer

CandyPlayer 是一款基于 Rust、GPUI 与 `libmpv`（`libplacebo` / `gpu-next`）构建的桌面本地音视频播放器。Windows 端已完成首期架构与核心功能，跨端平台抽象、macOS 底层服务与局域网协议底层也已就绪，局域网浏览界面与 macOS 真机交互将在后续阶段接入。

## 架构概览

项目采用 Cargo Workspace 五层单向依赖划分，禁止反向或跨层循环引用：

```text
candy-ui (GPUI 0.3 原生 GPU 界面与交互编排)
  ├──► candy-engine (libmpv 2.x 动态绑定、智能音画策略、缩略图与 MediaInfo)
  ├──► candy-platform (Win32 双窗口 HDR 宿主、DXGI 探针、字体/电源/音频端点/文件关联)
  ├──► candy-network (SMB / NFS / WebDAV / DLNA 数据源抽象、预读策略与静默更新状态机)
  └──► candy-core (纯 Rust 领域模型、SQLite WAL + FTS5、配置与快捷键、字幕/歌词/标签解析)
```

### 核心工程设计

- **双层零拷贝 10-bit HDR 合成（Windows）**：`candy-platform` 创建 `WS_POPUP | WS_DISABLED` 底层 `video_hwnd` 交由 `libmpv --wid` 独占运行 `vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`，保留显卡硬件解码与 10-bit PQ/HLG DirectFlip/MPO 直通；上层 `ui_hwnd` 由原版 `gpui 0.3` 以 `WindowBackgroundAppearance::Transparent`（DirectComposition 预乘 Alpha）创建，通过 `GWLP_WNDPROC` 子类化钩子在 `WM_WINDOWPOSCHANGED` 中将视频层严格锁定在 `ui_hwnd` 下方 1:1 贴合，并在 `WM_NCCALCSIZE` 中消除非客户区白边，无需分支修改 `gpui` 源码。
- **运行时动态加载 `libmpv`**：`candy-engine` 通过 `libloading` 在运行时优先读取环境变量 `CANDY_MPV_DLL`，其次按「可执行文件同级目录 → 工作区 `bin/` → 系统 `PATH`」顺序查找 `libmpv-2.dll`。编译期无需安装 C/C++ 工具链或导入库；未检测到动态库时自动回退至 `MockPlaybackEngine`，保证全量纯 Rust 单元与集成测试可独立运行。
- **纯领域层隔离（`candy-core`）**：不依赖任何 UI 框架、FFI 或平台 API。内置 SQLite WAL 存储与 `PRAGMA quick_check` 损坏自愈、FTS5 快速检索、200MB 磁盘 LRU 缩略图/波形缓存、三态参数持久化（全局持久化 / 单片记忆 / 切片归零）、同目录智能剧集匹配、多编码字幕自动修复（UTF-8 / GB18030 / Big5 / Shift-JIS）及 LRC / ELRC / TTML / YRC / QRC / SRT / VTT / ASS 歌词解析。
- **智能音画策略（`candy-engine`）**：支持基于显示器色域与峰值亮度的 HDR/SDR 色调映射切换、HDR 模式下 OSD/字幕 120 nits 抑光（`#CDD2DA`）、基于 `libmpv` 原生 `libswresample` 矩阵的多声道转立体声中置人声 `+2.5 dB` 补偿与防破音归一化、HDMI AVR/eARC 独占源码直通（非 AVR 设备自动回退无损浮点 PCM）、以及 `Y_avg > 18.0` 黑帧过滤和 MPC 故事板网格拼接。
- **Mineral Cobalt Cinema 界面体系（`candy-ui`）**：基于 `gpui 0.3` 构建无边框画布：
  - **窗口与画布**：支持贴边磁吸（`14px` 阈值，按住 `Alt` 临时取消）、全屏自动去除圆角描边与全屏系统时钟、三态窗口尺寸策略（适应窗口 / 适应画面 `85%` 上限去黑边 / 定宽去黑边）及窗口位置记忆。
  - **播控与播放列表**：播控区提供停止播放、进度条悬停视频帧预览与右键 A-B/片头片尾快捷菜单；底部 5 类浮层覆盖倍速、画面（支持单滑块复位）、声音（支持输出设备直切与延迟一键归零）、字幕及工具（含 GIF 动图截取、`Ctrl+G` 精确时间跳转与定时关闭）；侧边抽屉支持多选、拖拽重排、排序、已播/未播筛选与单项右键菜单。
  - **偏好设置与系统集成**：支持自定义快进/快退步长、截图保存目录、播完后动作（退出/睡眠/锁屏/关机 + 15 秒安全倒计时）、最小化/锁屏自动暂停、单/多实例切换、快捷键退格解绑、5 类语义化文件关联图标与 Windows 资源管理器右键菜单集成，内置跟随系统及中/繁/英/日界面语言与 `PotPlayer` / `IINA` / `VLC` 三套快捷键预设。

## 目录结构

```text
CandyPlayer/
├── Cargo.toml                  # Workspace 根配置（Rust 2024, resolver = "3"）
├── assets/
│   ├── i18n/                   # zh-CN / zh-TW / en / ja 语言包
│   ├── icons/                  # 应用矢量图标资源
│   └── themes/                 # Mineral Cobalt Cinema 主题令牌定义
├── bin/                        # 本地开发期放置 libmpv-2.dll（已加入 .gitignore）
├── scripts/                    # libmpv 定制构建脚本、Smoke Test 与 macOS 打包配置
└── crates/
    ├── candy-core/             # L1 领域模型、SQLite 存储、字幕/歌词/标签/列表解析
    ├── candy-engine/           # L2 libmpv FFI、智能音画策略、故事板与 MediaInfo
    ├── candy-platform/         # OS 窗口宿主、DXGI/DirectWrite/WASAPI/注册表适配
    ├── candy-network/          # 远端协议抽象、大码率预读策略与更新状态机
    └── candy-ui/               # L3 GPUI 0.3 桌面客户端与视图组件
```

## 构建与运行

### 环境要求

- Windows 10 / 11（64-bit）
- Rust 1.85+（支持 Rust Edition 2024）
- 运行真实音视频解码需准备 `libmpv-2.dll`（推荐使用本仓库 `.github/workflows/build-libmpv.yml` 自动构建的 **GPL 播放精简版**，保留蓝光原盘 `libbluray`、`dvdnav`、`librubberband`、`vulkan`、`libavfilter` 与 `x86-64-v3` 优化，裁掉视频编码器与脚本引擎后约 55–68 MB；亦兼容 `zhongfly/mpv-winbuild`、`shinchiro/mpv-winbuild-cmake` 全量版及 `media-kit` 精简版，详见 [scripts/libmpv/README.md](scripts/libmpv/README.md)），放置于以下任一路径：
  - `bin/libmpv-2.dll`（开发期 `cargo run` 自动识别）
  - `target/debug/libmpv-2.dll` 或 `target/release/libmpv-2.dll`（与 `CandyPlayer.exe` 同级）

### 常用命令

```powershell
# 代码静态检查（零警告要求）
cargo clippy --workspace --all-targets -- -D warnings

# 运行全工作区测试（L1 领域测试 + L2 引擎与 HDR10 真机解码测试 + L3 UI 控制器测试）
cargo test --workspace

# 启动桌面客户端（支持传入本地媒体文件或目录路径）
cargo run -p candy-ui -- [可选媒体路径]

# 构建 Release 可执行文件
cargo build --release -p candy-ui
```

## 数据目录与便携模式

CandyPlayer 启动时自动检测可执行文件同级目录是否存在 `data/` 文件夹：

- **便携模式**：若 `CandyPlayer.exe` 同级存在 `data/`，所有配置（`config.toml`、`keymaps.toml`、`engine.conf`）、数据库（`library.db`）、缩略图缓存（`cache/`）与崩溃日志均写入该 `data/` 目录，不读写系统目录。
- **常规模式**：默认使用 `%LOCALAPPDATA%\CandyPlayer\`（macOS 预留路径为 `~/Library/Application Support/CandyPlayer/`）。

日志系统默认关闭磁盘写入（零日常磁盘 I/O），仅在发生 `panic` 时写入 `logs/crash.log`，或在「偏好设置 → 高级」中手动开启调试日志后输出脱敏运行日志。

## 当前实现范围说明

- **已完成（Phase 1 · Windows 客户端）**：Windows 双窗口 10-bit HDR 宿主与贴边磁吸、`libmpv-2.dll` 硬件解码与音频增益链路、SQLite WAL + FTS5 媒体库与断点记忆、94 种音视频/原盘/列表格式分类与 Windows `HKCU` 文件关联、字幕编码自愈与多格式歌词引擎、完整 GPUI 界面组件与四语/三套快捷键预设。
- **已完成（Phase 2 · 跨端平台与底层能力）**：
  - `candy-platform` + `candy-ui`：统一跨平台 `VideoHost` 接口；完成 macOS 原生 `NSWindowBelow` 双窗口视频宿主、AppKit 窗口管理（置顶、原生拖拽、居中缩放、全屏 Space 适配、迷你音频模式、平衡计数光标隐藏与 `CGSession` 锁屏检测）、Retina 物理像素显示器/GPU 探针、Keychain 凭据、防休眠/电量/`flock` 单实例锁、Finder 文件关联打开（`on_open_urls` / `on_reopen`）、标题栏交通灯避让、模态子窗口及全仓 `Cmd+` 快捷键提示；配置 Windows + macOS 双端 GitHub Actions CI 及 macOS `CandyPlayer.app` 自动构建打包。
  - `candy-network` + `candy-engine` + `candy-core`：实装纯 Rust WebDAV（`PROPFIND` 与 Basic Auth）、SMB（Windows 原生 UNC / macOS `/Volumes` 映射）、DLNA/UPnP（SSDP 发现与 ContentDirectory 解析）、NFS 挂载点映射与统一 `MediaSourceRegistry`；引擎支持远端 URI 播放、256 MB 缓冲与 HTTP 请求头透传，SQLite 升级至 v2 增加 `remote_bookmarks` 持久化表（密码仅存系统凭据管理器/钥匙串）。
- **待后续阶段接入（Phase 3 · 界面与真机打磨）**：
  - 局域网 / NAS 书签管理与远端目录浏览 UI。
  - macOS 真机实测验收与公证分发流程。
