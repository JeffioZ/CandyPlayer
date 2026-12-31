# CandyPlayer Windows 7 SP1 x64 技术演示版 (Win7 Technical Demo)

本版本是在独立分支 `feat/win7-demo` 上构建的 **Windows 7 兼容架构技术演示版**，用于验证在彻底移除 Win8+ `DirectComposition` / `GPUI` 依赖后，通过单窗口 OpenGL 合成实现与 CandyPlayer 视觉与功能高度一致的跨代兼容方案。

## 技术架构亮点

1. **单窗口 OpenGL 2.1+ 渲染 (`eframe 0.38` + `glow`)**
   - 彻底取消双窗口 `DirectComposition` 合成与 `DX12` / `WebView2` 依赖。
   - `libmpv` 通过 `vo=libmpv` + OpenGL Render API 直接将视频绘制到主窗口帧缓冲，`egui` 在同一窗口上直接叠加真透明毛玻璃悬浮标题栏、底部控制胶囊与播放列表抽屉。
2. **原生 Windows 7 SP1 x64 二进制兼容 (`x86_64-win7-windows-msvc` + `OldWin`)**
   - 使用 Rust 官方 `x86_64-win7-windows-msvc` 目标重新编译标准库 (`-Zbuild-std`)。
   - 集成 **YY-Thunks 1.2.4**（自动垫片补齐 `WaitOnAddress`、`GetSystemTimePreciseAsFileTime`、`GetDpiForWindow` 等 Win8+/Win10+ API）与 **VC-LTL5 5.3.1**（重定向至 Windows 7 系统自带 `msvcrt.dll`，免安装 VC++ Redistributable）。
   - PE Subsystem 版本自动锁定为 `6.00`，并由 CI 中的 `verify_win7_pe.py` 自动审计静态导入表。
3. **100% 复用 CandyPlayer 核心能力**
   - 共享 `candy-core`（音频元信息解析、封面提取、自然排序目录扫描、LRC/ELRC/TTML/SRT 歌词引擎）与 `candy-engine`（跨平台 `libmpv` OpenGL 宿主）。
   - 内置 **640×360 线性光空间 4-Cloud 高斯音频环境光 + TPDF IGN 抖动** 与 **720ms 切歌正弦缓入缓出过渡**、FNV-1a 同专辑封面防闪烁缓存、迷你音乐模式（`Ctrl+M`）以及系统微软雅黑 (`msyh.ttf`) 自动中文渲染。

## 如何快速体验

1. 解压压缩包后，直接双击运行 **`CandyPlayer-Win7.exe`**。
2. 点击首页 **「▶ 体验音频舞台 / 歌词演示」**，即可立即体验：
   - 3 首不同色调的演示曲目切换与 720ms 线性光高斯环境光过渡
   - 双语同步歌词滚动与点击歌词行跳转
   - `Ctrl+M` 一键切换悬浮置顶的迷你音乐模式
   - 右上角 **「Win7 诊断」** 查看当前显卡 OpenGL 版本、`libmpv` 引擎状态与系统字体加载情况
3. **播放本地视频与音乐**：直接将本地 `.mp4` / `.mkv` / `.flac` / `.mp3` 文件或文件夹拖入窗口，或点击 **「打开文件」/「添加文件夹」**。

## 关于 Windows 7 上的 `libmpv-2.dll` 说明

- 本演示包默认附带了 `libmpv-2.dll`，在 Windows 10 / 11 上可直接播放视频与音频；
- 在纯 **Windows 7 SP1** 上，如果系统提示 `libmpv-2.dll` 缺少较新系统 API，`CandyPlayer-Win7.exe` **不会崩溃**，会自动平滑降级为演示模式，你依然可以完整验证 UI、OpenGL 渲染、中文显示、纯音频舞台与迷你模式；
- 若需在纯 Windows 7 SP1 上开启真实视频/音频解码，只需将一个基于 Windows 7 (`_WIN32_WINNT=0x0601` / GCC MinGW) 编译的 `libmpv-2.dll` 替换到 `CandyPlayer-Win7.exe` 同目录后重启即可。

## 常用快捷键

| 快捷键 | 功能 |
|---|---|
| `Space` | 播放 / 暂停 |
| `←` / `→` | 快退 / 快进 5 秒 |
| `↑` / `↓` | 音量 +5% / -5%（最高 200% 增益） |
| `M` | 静音 / 恢复 |
| `Ctrl + M` | 切换迷你音乐模式 |
| `P` | 显示 / 隐藏播放列表抽屉 |
| `F` / `F11` | 全屏切换 |
| `I` | 打开 Win7 兼容性与渲染管线诊断面板 |
| `Esc` | 退出全屏 / 关闭弹窗或抽屉 |
