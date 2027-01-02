# CandyPlayer 自定义 `libmpv` 构建管线（GPL 播放精简版 · Win7–Win11 通用）

本目录与 `.github/workflows/build-libmpv.yml` 共同构成 CandyPlayer 的跨平台 `libmpv` 内核定制构建与验收体系，面向 Windows（`libmpv-2.dll`，支持 **Windows 7 SP1 – Windows 11 通用构建**）与 macOS（`libmpv.2.dylib`）。

## 设计目标与裁剪清单

保留本地播放所需的解码、渲染、原盘与音频直通能力，仅裁掉 CandyPlayer 未使用的编码器、脚本引擎与多余组件，将单架构产物控制在约 **55–68 MB（7z/tar.xz 约 16–22 MB）**。

### 必保能力（与代码依赖逐项对齐）
- **画质与双渲染后端**：`vo=gpu-next`、`libplacebo`、`shaderc`、`spirv-cross`、`lcms2`（ICC / 3D LUT）
  - **Windows（单 DLL 双后端通用）**：默认产出 `CandyPlayer-libmpv-windows-x86_64.7z`，同时启用 `d3d11` + `d3d-hwaccel`（`d3d11va`，供 Win10/11 真 10-bit HDR 直通）与 `gl` + `gl-win32`（供 Win7 SP1 及兼容模式 `vo=libmpv` OpenGL Render API）；在 `win7_compat=true` 下禁用 `vulkan` 与 `win32-smtc` 以消除非系统 DLL / WinRT 静态依赖。
  - **macOS**：正式发布与 CI 默认使用精简自包含 `media-kit` `libmpv`（`scripts/macos/bundle_mediakit_libmpv.sh`，`vo=libmpv` 零拷贝 `IOSurface` + 原生 Metal 16-bit EDR 合成 + `VideoToolbox` 硬解，体积约 11 MB）；本目录中的 `build_macos_libmpv.sh` 保留用于需要同时包含 `gl` + `libplacebo` / `MoltenVK` 的自定义构建场景。
- **Windows 7 SP1 通用兼容模式（`--win7-compat`）**：
  - 将 MinGW-w64 交叉工具链默认 CRT 切换为 Windows 7 系统原生 `msvcrt`（彻底消除 `ucrtbase.dll` / `api-ms-win-crt-*` 静态依赖），将默认 API 宏锁定为 `_WIN32_WINNT=0x0601` / `WINVER=0x0601`，并通过 `scripts/libmpv/win7_compat_shims.c` 在链接阶段为 Win8+/Win10+ 系统 API 提供运行时动态透传与 Win7 SP1 回退。
  - 在 CI 验收阶段强制执行 `scripts/windows/verify_win7_pe.py` 严格 PE 导入表审计，确保同一个 `libmpv-2.dll` 可同时在 Windows 7 SP1 ~ Windows 11 上直接加载。
- **原盘与协议**：`libbluray`（`bd://`）、`dvdnav`（`dvd://`）
- **音频与滤镜**：`libswresample`（原生 `audio-swresample-o` 人声增强下混）、`libavfilter`（含 `vf=hflip,vflip` 翻转及自定义滤镜）、`librubberband`、`spdif` 复用器（AC-3 / E-AC-3 / TrueHD / DTS / DTS-HD 源码直通）
- **截图与字幕**：FFmpeg `png` / `mjpeg` 图片编码器（`screenshot-to-file`）、`libass` + `uchardet`（系统字体直连 DirectWrite / CoreText）
- **性能与架构**：GPL + O3 + `--gc-sections` + Release Strip；Windows 默认产出最通用的 `x86-64`（FFmpeg / `dav1d` 内部自动运行时调度 AVX2/FMA），macOS 分架构产出 `arm64` 与 `x86_64`，不打 Universal 胖包。

### 裁剪项（CandyPlayer 未使用的组件）
- FFmpeg 重型视频/音频编码器（`x264`/`x265`/`SVT-AV1`/`aom`/`vpx` 等）与 `fftools` 命令行程序
- `mpv` 自带前端 `cplayer`、`lua`（LuaJIT）、`javascript`（MuJS）
- `egl-angle`、`fontconfig`、`sdl2-gamepad`、`openal`、`sixel`、`libarchive`、`libcurl`、`pdf`/`manpage`

## 使用方式

### 1. 自动定时刷新 & 云端手动触发（GitHub Actions）
- **定时自动刷新（默认开启）**：`.github/workflows/build-libmpv.yml` 每月 1 日 `03:00 UTC` 自动拉取最新上游源码，编译 Win7–11 通用 `libmpv-2.dll`，通过 `smoke_test.py --strict` 与 `verify_win7_pe.py` 双重门禁后自动发布 `libmpv-YYYYMMDD`（设 `make_latest: "false"`，不会抢占播放器本体的 Latest 标签）；之后所有 CI 与正式发版自动切用最新版。
- **发版一键强刷**：在 **Actions → `Release (Windows & macOS)` → Run workflow** 中可勾选 `rebuild_libmpv=true`，发版前先现编当天最新 `libmpv-2.dll` 并发布，再打包播放器；默认不勾选以直接秒级复用最近一次已验证版本。
- **macOS 自动追新**：`scripts/macos/bundle_mediakit_libmpv.sh` 默认自动查询 `media-kit/libmpv-darwin-build` 最新 Release，异常时自动回退至已验证保底版本。
- **手动单独构建 `libmpv`**：进入仓库 **Actions → `Build CandyPlayer libmpv (GPL Audiophile Trimmed)` → Run workflow**：
  - `platforms`：`all` / `windows` / `macos`
  - `windows_upstream`：默认 `shinchiro/mpv-winbuild-cmake`，也可切换为 `zhongfly/mpv-winbuild`
  - `windows_arches`：默认 `x86-64`（可填逗号分隔的 `x86-64,x86-64-v3`）
  - `win7_compat`：默认 `true`（启用 `msvcrt` + `_WIN32_WINNT=0x0601` + `d3d11` + `gl` 通用构建，并通过严格 Win7 PE 审计）
  - `macos_include_x86_64`：默认仅编 Apple Silicon `arm64`，勾选后会追加 Intel `x86_64`
  - `publish_release`：勾选后自动发布 `libmpv-YYYYMMDD` Release（不覆盖仓库 Latest）并附带 `SHA256SUMS.txt`

### 2. 本地检验任意 `libmpv` 动态库
```powershell
# 体检模式（打印完整报告，退出码为 0）
python scripts/libmpv/smoke_test.py bin/libmpv-2.dll

# 严格验收模式（任一项失败即返回非 0，CI 默认模式）
python scripts/libmpv/smoke_test.py bin/libmpv-2.dll --strict

# Windows 7 SP1 静态导入表兼容性审计（CI 在 win7_compat=true 时自动执行）
python scripts/windows/verify_win7_pe.py bin/libmpv-2.dll
```

Smoke Test 与 PE 审计会自动校验：
1. **依赖纯净度与 Win7 兼容性**：Windows 解析 PE Import Table 确认零非系统 DLL 泄漏及零 Win8+/Win10+ 静态符号；macOS 用 `otool -L` 确认零 `/opt/homebrew` 或 `/usr/local` 路径泄漏。
2. **运行时能力**：`mpv_client_api_version >= 2.0`、`libplacebo`、`gpu-api`、`audio-swresample-o`、`audio-spdif`、`vf=hflip,vflip`、`bd://`、`dvd://` 与 `png`/`mjpeg` 截图编码器。

### 3. 本地替换测试
从 Actions Artifacts 或 Release 下载对应平台的压缩包后：
- **Windows**：解压 `libmpv-2.dll` 覆盖放入 `bin/libmpv-2.dll`（开发期）或 `CandyPlayer.exe` 同级目录。
- **macOS**：解压 `libmpv.2.dylib`、`lib/` 与 `vulkan/icd.d/MoltenVK_icd.json` 至 `.app/Contents/Frameworks/` 或运行目录。
