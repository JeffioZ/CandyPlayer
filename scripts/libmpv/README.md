# CandyPlayer 自定义 `libmpv` 构建管线（GPL 播放精简版）

本目录与 `.github/workflows/build-libmpv.yml` 共同构成 CandyPlayer 的跨平台 `libmpv` 内核定制构建与验收体系，面向 Windows（`libmpv-2.dll`）与 macOS（`libmpv.2.dylib`）。

## 设计目标与裁剪清单

保留本地播放所需的解码、渲染、原盘与音频直通能力，仅裁掉 CandyPlayer 未使用的编码器、脚本引擎与多余渲染后端，将单架构产物控制在约 **55–68 MB（7z/tar.xz 约 16–22 MB）**。

### 必保能力（与代码依赖逐项对齐）
- **画质与渲染**：`vo=gpu-next`、`libplacebo`、`shaderc`、`spirv-cross`、`lcms2`（ICC / 3D LUT）
  - Windows：`d3d11` + `d3d-hwaccel`（`d3d11va`）+ `vulkan`
  - macOS：正式发布与 CI 默认使用精简自包含 `media-kit` `libmpv`（`scripts/macos/bundle_mediakit_libmpv.sh`，`vo=libmpv` OpenGL `CAOpenGLLayer` + `VideoToolbox` 硬解，体积约 11 MB）；本目录中的 `build_macos_libmpv.sh` 保留用于需要 `libplacebo` / `MoltenVK` 的自定义构建场景
- **原盘与协议**：`libbluray`（`bd://`）、`dvdnav`（`dvd://`）
- **音频与滤镜**：`libswresample`（原生 `audio-swresample-o` 人声增强下混）、`libavfilter`（含 `vf=hflip,vflip` 翻转及自定义滤镜）、`librubberband`、`spdif` 复用器（AC-3 / E-AC-3 / TrueHD / DTS / DTS-HD 源码直通）
- **截图与字幕**：FFmpeg `png` / `mjpeg` 图片编码器（`screenshot-to-file`）、`libass` + `uchardet` + `subrandr`（系统字体直连 DirectWrite / CoreText）
- **性能与架构**：GPL + O3 + ThinLTO + Release Strip；Windows 产出 `x86-64-v3`（主力，AVX2/FMA）与 `x86-64`（兜底），macOS 分架构产出 `arm64` 与 `x86_64`，不打 Universal 胖包。

### 裁剪项（CandyPlayer 未使用的组件）
- FFmpeg 重型视频/音频编码器（`x264`/`x265`/`SVT-AV1`/`aom`/`vpx` 等）与 `fftools` 命令行程序
- `mpv` 自带前端 `cplayer`、`lua`（LuaJIT）、`javascript`（MuJS）
- `gl` / `egl-angle`（仅 Windows 裁剪，macOS `vo=libmpv` 依赖 OpenGL/CGL）、`fontconfig`、`sdl2-gamepad`、`openal`、`sixel`、`libarchive`、`pdf`/`manpage`

## 使用方式

### 1. 云端触发构建（GitHub Actions）
进入仓库 **Actions → `Build CandyPlayer libmpv (GPL Audiophile Trimmed)` → Run workflow**：
- `platforms`：`all` / `windows` / `macos`
- `windows_upstream`：默认 `shinchiro/mpv-winbuild-cmake`，也可切换为 `zhongfly/mpv-winbuild`
- `windows_arches`：默认 `x86-64-v3,x86-64`
- `macos_include_x86_64`：默认仅编 Apple Silicon `arm64`，勾选后会追加 Intel `x86_64`
- `publish_release`：勾选后自动发布 `libmpv-YYYYMMDD` Release 并附带 `SHA256SUMS.txt`

### 2. 本地检验任意 `libmpv` 动态库
```powershell
# 体检模式（打印完整报告，退出码为 0）
python scripts/libmpv/smoke_test.py bin/libmpv-2.dll

# 严格验收模式（任一项失败即返回非 0，CI 默认模式）
python scripts/libmpv/smoke_test.py bin/libmpv-2.dll --strict
```

Smoke Test 会自动校验：
1. **依赖纯净度**：Windows 直接解析 PE Import Table 确认零非系统 DLL 泄漏；macOS 用 `otool -L` 确认零 `/opt/homebrew` 或 `/usr/local` 路径泄漏。
2. **运行时能力**：`mpv_client_api_version >= 2.0`、`libplacebo`、`gpu-api`、`audio-swresample-o`、`audio-spdif`、`vf=hflip,vflip`、`bd://`、`dvd://` 与 `png`/`mjpeg` 截图编码器。

### 3. 本地替换测试
从 Actions Artifacts 或 Release 下载对应平台的压缩包后：
- **Windows**：解压 `libmpv-2.dll` 覆盖放入 `bin/libmpv-2.dll`（开发期）或 `CandyPlayer.exe` 同级目录。
- **macOS**：解压 `libmpv.2.dylib`、`lib/` 与 `vulkan/icd.d/MoltenVK_icd.json` 至 `.app/Contents/Frameworks/` 或运行目录。
