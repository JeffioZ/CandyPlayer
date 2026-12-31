# CandyPlayer 全系统统一版（Windows 7 SP1 – Windows 11 x64 · Plan C）

`crates/candy-win7` 实现了 CandyPlayer 的 **Plan C 全系统统一架构**：**单个 ~8.4 MB 的 `.exe` 原生覆盖 Windows 7 SP1、Windows 8.1、Windows 10 与 Windows 11**（以及 macOS / Linux），在不魔改任何第三方库的前提下，实现与 GPUI 1:1 一致的视觉、交互与全套浮层功能。

## 核心技术架构（Plan C 动态双后端）

1. **运行时按系统自动路由双后端（无任何静态 Win8+/Win10+ 导入）**
   - **Windows 10 / 11（主力路径）**：通过 `winit 0.30`（`WS_EX_NOREDIRECTIONBITMAP`）+ 动态加载 `dcomp.dll` 启动自研原生 **`D3D11 + DirectComposition`** 渲染后端（预编译 DXBC 着色器，0ms 着色器冷启动、支持 `DXGI_ERROR_DEVICE_REMOVED` 自动重建），下层挂载 `candy-platform` 的 `DualLayerHdrHost`（`vo=gpu-next` + `d3d11-flip`），**完整保留零拷贝硬解与真 10-bit HDR10 / Dolby Vision 直通**。
   - **Windows 7 SP1 / 兼容模式 / macOS / Linux**：自动回退至单窗口 **`glutin + egui_glow` OpenGL**（3.3 → 3.0 → 2.1 逐级回退）+ `libmpv` 官方 `vo=libmpv` OpenGL Render API，同一窗口原生叠加半透明 Obsidian Glass 悬浮界面。
   - **启动防崩溃哨兵与手动覆盖**：内置 `.d3d11_probe` 探测机制（若极老驱动在首帧前异常退出，下次启动自动切换 OpenGL）；也支持环境变量 `CANDY_RENDERER=auto|d3d11|opengl` 手动指定渲染后端。
2. **原生 Windows 7 SP1 x64 二进制与完整 PE 资源**
   - 使用 `x86_64-win7-windows-msvc` 目标配合 `-Zbuild-std=std,panic_abort` 与 `OldWin`（YY-Thunks + VC-LTL5），链接至系统自带 `msvcrt.dll`，免装 VC++ Redistributable。
   - [`build.rs`](build.rs) 嵌入完整 PE 资源：6 组多分辨率图标（主图标 `ID 1` + 5 类媒体文件图标 `101..105`）、`RT_MANIFEST`（Win7–Win11 `<supportedOS>` + PerMonitorV2 DPI + Common-Controls v6 + `longPathAware`）与 `VS_VERSION_INFO`。
   - CI 强制执行 `scripts/windows/verify_win7_pe.py --gui` 严格门禁：锁定 `Subsystem=2 (6.00)`、校验 4 类 PE 资源齐全，并保证静态导入表 **0 条** Win8+/Win10+ DLL 或符号违规。
3. **100% 复用核心引擎与 1:1 GPUI 视觉/交互对齐**
   - 共享 `candy-core`、`candy-engine`、`candy-platform`（已通过 `win_compat.rs` 彻底去除 Win8.1+/10+ 静态导入）与 `candy-network`。
   - 完整实现 1:1 GPUI `Mineral Cobalt Cinema` 视觉体系、640×360 线性光 4-Cloud 高斯音频环境光与 720ms 正弦平滑过渡、FNV-1a 同专辑封面零闪烁缓存、全套 6 大底部浮层（倍速 / 画面与色彩 / 音频 / 字幕 / 歌词 / 工具）、右侧播放列表抽屉（列表 / 最近 / 章节、多选批量栏、空态）、全套弹窗（导入文件夹子目录询问、网络流、时间跳转、`Ctrl+K` 极速搜索、故事板预览墙、GIF 截取）、6 标签设置中心（含交互式快捷键录制与 94 格式文件关联）、画布/列表/时间轴三类右键菜单、光学居中热键胶囊（`galley.mesh_bounds`）与拔屏安全窗口位置记忆。

## 如何快速体验

1. 解压压缩包后，直接双击运行 **`CandyPlayer-Win7.exe`**。
2. 点击首页 **「▶ 体验音频舞台 / 歌词演示」**，可零门槛体验：
   - 3 首演示曲目切换与 720ms 线性光高斯环境光平滑过渡
   - 双语同步歌词滚动与点击歌词行跳转
   - `Ctrl+M` 一键切换悬浮置顶的迷你音乐模式
   - 按 **`Tab`** 或点击右上角规格胶囊，打开媒体规格与系统渲染诊断卡片（查看当前命中的 `D3D11 + DirectComposition` 或 `OpenGL` 后端、`libmpv` 状态与 GPU 信息）
3. **播放本地视频与音乐**：将本地媒体文件或文件夹拖入窗口（左侧 70% 区域立即播放，右侧 30% 区域追加到列表），或点击首页 **「打开文件」** 下拉菜单。

## 关于 `libmpv-2.dll` 兼容性说明

- 打包的 `libmpv-2.dll` 在 Windows 10 / 11 上可直接启用硬解与 10-bit HDR 播放；
- 在纯 **Windows 7 SP1** 上，若尚未替换为 Win7 通用版 `libmpv-2.dll`，`CandyPlayer-Win7.exe` **不会崩溃**，会自动降级为内置演示模式以便完整体验界面、音频舞台与迷你模式；
- 可通过仓库 Actions 的 **`Build CandyPlayer libmpv (GPL Audiophile Trimmed)`**（默认 `win7_compat=true`）一键编译同时启用 `d3d11` + `gl` 且链接 `msvcrt`（`_WIN32_WINNT=0x0601`）的 **Win7–Win11 通用 `libmpv-2.dll`**，替换至同目录即可在 Win7 SP1 上全功能硬解/软解播放。

## 常用快捷键

| 快捷键 | 功能 |
|---|---|
| `Space` | 播放 / 暂停（空态时续播上次或打开文件） |
| `←` / `→` | 快退 / 快进 |
| `↑` / `↓` | 音量 +5% / -5%（支持最高 500% 增益） |
| `M` | 静音 / 恢复 |
| `[` / `]` / `Backspace` | 减速 / 加速 / 重置 1.0x |
| `PgUp` / `PgDn` | 上一集 / 下一集 |
| `L` | 切换循环模式 |
| `P` | 显示 / 隐藏播放列表抽屉 |
| `Tab` | 打开媒体规格与渲染后端诊断卡片 |
| `Ctrl + O` / `Ctrl + Shift + O` | 打开文件 / 打开文件夹 |
| `Ctrl + U` | 打开网络流 / NAS 地址 |
| `Ctrl + G` | 精确跳转至指定时间 |
| `Ctrl + K` | 极速搜索（播放列表 + 历史记录） |
| `Ctrl + M` | 切换迷你音乐模式 |
| `Ctrl + Z` | 撤销最近一次播放列表删除 / 清空 |
| `S` | 截图 |
| `F` / `F11` | 全屏切换 |
| `Esc` | 关闭菜单 / 弹窗 / 浮层 / 退出全屏 |
