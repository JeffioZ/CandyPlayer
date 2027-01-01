<div align="center">

<h1>
  <img alt="CandyPlayer logo" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Lightweight native local media player built with Rust and <code>libmpv</code> — unified single-shell Windows 7 SP1–11 &amp; macOS 13+ support.</strong></p>

<p>Zero-copy hardware decoding, accurate 10-bit HDR / 16-bit Metal EDR output, and a restrained GPU-rendered cinema interface<br>for Windows 7 SP1–11 (x86_64) and macOS 13+ (Apple Silicon &amp; Intel) — extract and play with no extra runtime.</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#download--install"><img alt="Supported platforms" src="https://img.shields.io/badge/platform-Windows%207%E2%80%9311%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#license"><img alt="Apache-2.0 license" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Download for Windows and macOS" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>

</div>

> **System requirements:** 64-bit Windows 7 SP1 – 11 (`x86_64`) or macOS 13+ (Apple Silicon `arm64` / Intel `x86_64`).  
> **Release status:** v0.2.0 ships standalone archives with `libmpv` bundled across a single unified cross-platform UI architecture (`~8–9 MB` single `CandyPlayer.exe` for Windows 7 SP1–11; native Metal EDR `.app` for macOS 13+ `arm64` & `x86_64`). Every release includes `SHA256SUMS.txt`.  
> **About this project:** CandyPlayer is a personal project built with AI to scratch the author's own local playback itch — combining zero-copy hardware decoding, accurate 10-bit HDR / Metal EDR output, and a lightweight native GPU interface across Windows and macOS. Feature scope and defaults reflect personal viewing habits; it is shared openly under Apache-2.0, and issues or forks are welcome.

## Download & Install

Download the single-folder archive for your platform from [GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest) (or the latest GitHub Actions CI artifacts) and extract it. No installer or separate VC++ runtime is needed.

| Platform | Architecture | Package | Video Backend & Hardware Decoding |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | Native `D3D11 + DirectComposition` UI + `vo=gpu-next` (D3D11 Flip + `d3d11va` / 10-bit HDR10 & Dolby Vision passthrough) |
| **Windows 7 SP1 / 8 / 8.1** | `x86_64` | *(Same single `CandyPlayer.exe`)* | Automatic fallback to single-window `OpenGL` (3.3 → 2.1) + `vo=libmpv` OpenGL Render API |
| **macOS 13+** | Apple Silicon (`M1`–`M4`) | `CandyPlayer-v*-macos-arm64.zip` | Native single-window `Metal` (`CAMetalLayer` `RGBA16Float` 1600-nit EDR) + zero-copy `IOSurface` + `vo=libmpv` (`VideoToolbox`) |
| **macOS 13+** | Intel (`x86_64`) | `CandyPlayer-v*-macos-x86_64.zip` | Native single-window `Metal` (`CAMetalLayer` `RGBA16Float` EDR) + zero-copy `IOSurface` + `vo=libmpv` (`VideoToolbox`, OpenGL Core fallback) |

> [!NOTE]
> **First launch on macOS:** Current builds use local ad-hoc signing (not yet Apple-notarized). If Gatekeeper warns that the app cannot be verified or is damaged, run once after extracting:
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> Or allow it in **System Settings → Privacy & Security → Open Anyway**.

## At a Glance

| Capability | Details |
| :--- | :--- |
| **HDR / EDR & Color** | Windows 10/11 10-bit HDR10 / Dolby Vision passthrough, macOS 13+ native 16-bit floating-point **Metal EDR (`ExtendedLinearDisplayP3`, up to 1600 nits on XDR displays)** with hardware ST.2084 PQ EOTF, automatic HDR passthrough vs. SDR `bt.2446a` dynamic tone-mapping, Windows HDR desktop SDR Gamma 2.2 PQ washed-out correction, and ~120–140 nits OSD/subtitle dimming (`#D4DAE2`) in HDR mode. |
| **Adaptive Native GPU Backends** | One unified `crates/candy-ui` client dynamically picks the strongest native GPU pipeline per OS: `D3D11 + DirectComposition` on Win10/11, automatic `OpenGL` fallback on Win7 SP1/8 or legacy drivers (with `.d3d11_probe` crash guard), and native `Metal` (`CAMetalLayer` + zero-copy `IOSurface` + `.metal_probe` guard) on macOS 13+ `arm64`/`x86_64` — override anytime via `CANDY_RENDERER=auto\|d3d11\|metal\|opengl`. |
| **Hardware Decode** | Zero-copy `d3d11va` on Windows and `VideoToolbox` on macOS by default, with automatic fallback to software decoding when a stream or driver fails. |
| **Audio Pipeline & Stage** | Native `libmpv` `libswresample` matrix downmix with `+2.5 dB` center dialogue boost and anti-clipping normalization, exclusive HDMI AVR/eARC bitstream passthrough, standalone audio stage with **720 ms linear-light 4-Cloud Gaussian backdrop crossfade** & zero-decode FNV-1a album cover cache, up to 500% volume boost, and compact Mini Music Mode (`Ctrl+M` / `⌘M`). |
| **Cinema Interface** | Borderless native GPU canvas (`Mineral Cobalt Cinema` theme) with macOS transparent traffic-light titlebar / Windows custom caption buttons, multi-monitor work-area clamped window geometry memory (safe when unplugging external displays), 0-FPS idle sleep, optical-centered shortcut badges, context menus (Canvas / Playlist / Timeline), and fullscreen live clock & battery pill. |
| **Playback Tools** | Timeline hover timecode preview, right-click A-B loop, intro/outro skip, sleep timer, six bottom popovers (Speed / Video & Color / Audio / Subtitles / Lyrics / Tools), 2-pass `ffmpeg` GIF clip capture & contact sheet / storyboard export with `Y_avg > 18.0` black-frame filtering, `Ctrl+G` / `⌘G` exact time jump, and `Ctrl+K` / `⌘K` quick search. |
| **Playlist & Search** | Side playlist drawer (`340px`, Playlist / Recent / dynamic Chapters tabs) with collapsible search, multi-select batch bar, natural episode sorting, folder subfolder import dialog, `Ctrl+Z` / `⌘Z` delete undo, and SQLite WAL + FTS5 instant search. |
| **Subtitles & Lyrics** | Automatic encoding repair (`UTF-8` / `GB18030` / `Big5` / `Shift-JIS`), dual-subtitle rendering, sandboxed sibling `Fonts/` loading without modifying system fonts, and built-in `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` lyrics parsing. |
| **Languages & Keymaps** | Four built-in UI languages (`English`, `简体中文`, `繁體中文`, `日本語`), three keymap presets (`PotPlayer`, `IINA`, `VLC`) with interactive keypress recording, and 94 media format file associations. |

## Data Directory & Portable Mode

On startup, CandyPlayer checks whether a `data/` directory exists beside the executable:

- **Portable mode:** If `data/` is present next to the binary, all settings (`config.toml` with automatic migration from legacy `settings.toml`, `keymaps.toml`, `engine.conf`), database (`library.db` with migration from `library.sqlite`), thumbnail cache (`cache/`), and logs stay inside `data/` without writing to system directories.
- **Standard mode:**
  - **Windows:** `%LOCALAPPDATA%\CandyPlayer\`
  - **macOS:** `~/Library/Application Support/CandyPlayer/`

Routine disk logging is off by default (zero daily disk I/O). Only unhandled panics write to `logs/crash.log`; sanitized debug logs can be toggled at runtime under **Preferences → Advanced**.

## Architecture

CandyPlayer is organized into five cleanly layered Rust crates with strict one-way dependencies and **zero third-party library patching**:

```text
candy-ui (Unified cross-platform client: winit 0.30 + egui 0.38, D3D11+DComp / Metal EDR / OpenGL)
  ├──► candy-engine   (libmpv 2.x dynamic bindings, OpenGL/IOSurface Render API, smart A/V & HDR/EDR policy)
  ├──► candy-platform (Win7-clean dynamic Win32 APIs, DualLayerHdrHost, macOS single-window AppKit/EDR host)
  ├──► candy-network  (SMB / NFS / WebDAV / DLNA source abstractions, read-ahead policy, updater state machine)
  └──► candy-core     (pure Rust domain models, SQLite WAL + FTS5, config & keymaps, subtitle/lyrics/tag parsers)
```

<details>
<summary>Engineering notes &amp; repository layout</summary>

### Rendering & Runtime Notes

- **Windows Adaptive Dual-Backend (`D3D11 + DirectComposition` / `OpenGL`):** Uses `winit 0.30` + `egui 0.38` directly without `eframe`. On Win10/11, precompiled DXBC shaders (`build.rs`) drive a native `D3D11 + DirectComposition` renderer (`CreateSwapChainForComposition`, `DXGI_ALPHA_MODE_PREMULTIPLIED`, `FLIP_DISCARD`, with device-lost texture shadow recovery) composited directly over `DualLayerHdrHost`'s 10-bit HDR `video_hwnd`. On Win7 SP1, Win8/8.1, or legacy drivers, it automatically routes to `glutin + egui_glow` OpenGL + `vo=libmpv`. All Win8+/Win10+ APIs (`dcomp.dll`, `GetDpiForMonitor`, `GetDpiForWindow`, `GetSystemMetricsForDpi`) are loaded dynamically; `x86_64-win7-windows-msvc` + `OldWin` (YY-Thunks + VC-LTL5) keeps the static import table 100% Win7 SP1 clean, enforced by `scripts/windows/verify_win7_pe.py --gui`.
- **macOS Single-Window Native Metal EDR Pipeline (`macos_metal_bridge.m`):** Attaches a single native `CAMetalLayer` (`MTLPixelFormatRGBA16Float`, `kCGColorSpaceExtendedLinearDisplayP3`, `wantsExtendedDynamicRangeContent = YES`) directly to the window's `NSView`. Stock unpatched `libmpv` renders via `vo=libmpv` + `VideoToolbox` into a zero-copy `GL_RGBA16F` `IOSurface` texture shared with Metal (`MTLStorageModeShared` on Apple Silicon UMA, `MTLStorageModeManaged` on Intel discrete GPUs), compositing HDR video (ST.2084 PQ EOTF -> Extended Linear P3) and color-managed UI in a single Metal pass with automatic OpenGL Core (`4.1 → 3.2`) fallback.
- **Dynamic `libmpv` loading:** `candy-engine` loads `libmpv-2.dll` / `libmpv.2.dylib` at runtime via `libloading`, searching `CANDY_MPV_DLL` first, then `Contents/Frameworks/` (macOS), the executable directory, workspace `bin/`, and system library paths. If no library is found, it falls back cleanly to `MockPlaybackEngine` without crashing.
- **Isolated domain layer (`candy-core`):** No UI framework, FFI, or OS API dependencies. Includes SQLite WAL storage with `PRAGMA quick_check` recovery, FTS5 search, a 200 MB disk LRU thumbnail cache, and three-tier parameter persistence (global / per-file / session-reset).

### Directory Layout

```text
CandyPlayer/
├── Cargo.toml                  # Unified workspace root (Rust 2024, resolver = "3")
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja locale bundles
│   ├── icons/                  # App & 5 document-type vector icons (Windows/macOS)
│   └── themes/                 # Mineral Cobalt Cinema theme tokens
├── bin/                        # Local libmpv library during development (gitignored)
├── scripts/
│   ├── libmpv/                 # Universal Win7–11 trimmed GPL libmpv build scripts & smoke test
│   ├── windows/                # Win7 PE static import & resource auditor (verify_win7_pe.py)
│   └── macos/                  # Info.plist, media-kit/Homebrew libmpv bundling & .app packaging
└── crates/
    ├── candy-core/             # Domain models, SQLite storage, subtitle/lyrics/tag/playlist parsers
    ├── candy-engine/           # libmpv FFI, OpenGL/IOSurface Render API, smart A/V & HDR/EDR policy
    ├── candy-platform/         # Win7-clean Windows / macOS hosts, display/EDR/audio/power/keychain/file assoc
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS abstractions, read-ahead & updater
    └── candy-ui/               # Unified cross-platform client (D3D11+DComp / Metal EDR / OpenGL)
```

</details>

## Build from Source

### Prerequisites

- **OS:** Windows 7 SP1 – 11 (64-bit) or macOS 13+ (Apple Silicon / Intel, with Xcode Command Line Tools)
- **Rust:** 1.85+ (Rust Edition 2024); nightly + `rust-src` when building the unified `x86_64-win7-windows-msvc` Windows target (`-Zbuild-std`)
- **Runtime `libmpv`:**
  - **Windows:** Place `libmpv-2.dll` (build universal Win7–11 `d3d11+gl+msvcrt` via `.github/workflows/build-libmpv.yml` with `win7_compat=true`, or use compatible builds from `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake`; see [scripts/libmpv/README.md](scripts/libmpv/README.md)) in `bin/libmpv-2.dll` or beside the executable.
  - **macOS:** Fetch the trimmed `libmpv.2.dylib` via `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` and point `CANDY_MPV_DLL` to it, or use Homebrew's `mpv` (`/opt/homebrew/lib/libmpv.2.dylib`).

### Common Commands

```bash
# Lint & test the unified workspace (zero-warning policy)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Run CandyPlayer locally
cargo run -p candy-ui -- [media-path]

# Build unified Windows 7 SP1–11 release binary (Windows with nightly + rust-src)
cargo build --release --target x86_64-win7-windows-msvc \
  -Zbuild-std=std,panic_abort -p candy-ui --bin CandyPlayer

# Audit PE subsystem, embedded icons/manifest/version info, and Win7 SP1 static imports
python scripts/windows/verify_win7_pe.py \
  target/x86_64-win7-windows-msvc/release/CandyPlayer.exe --gui
```

<details>
<summary>Packaging a local macOS <code>.app</code> bundle</summary>

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

</details>

## Current Status & Roadmap

- **v0.2.0 (Current):**
  - **Unified Cross-Platform Architecture (`crates/candy-ui`):** Single codebase and single release track across Windows 7 SP1–11 (`~8–9 MB` single `CandyPlayer.exe`, auto `D3D11 + DirectComposition` 10-bit HDR on Win10/11 & `OpenGL` on Win7/8, strict `verify_win7_pe.py` CI gate) and macOS 13+ (`arm64` / `x86_64` single-window native Metal 16-bit EDR + zero-copy `IOSurface` + `VideoToolbox`).
  - **Audiophile & UX Polish:** 720 ms linear-light 4-Cloud Gaussian audio backdrop crossfade, zero-flicker FNV-1a album cover cache, overhauled Mini Music Mode, unplugged-monitor safe window geometry restoration, full 4-locale i18n, and universal `--win7-compat` (`d3d11` + `gl` + `msvcrt`) `libmpv-2.dll` CI recipe.
  - **Network Foundation:** `WebDAV` / `SMB` / `DLNA` / `NFS` abstractions and 256 MB remote read-ahead engine.
- **Planned:**
  - LAN / NAS bookmark management and remote directory browser UI.
  - Apple Developer notarization and `.dmg` distribution for macOS.

## Candy Family & Credits

CandyPlayer shares its icon geometry and Mineral Cobalt palette with other Candy projects: [CandyKit](https://github.com/JeffioZ/CandyKit) (Windows desktop utility), [CandyTick](https://github.com/JeffioZ/CandyTick) (Android GitHub & app-update tracker), and [CandyPack](https://github.com/JeffioZ/CandyPack) (compact Rust serialization library).

Built on [libmpv](https://mpv.io/), [egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit), [OldWin](https://github.com/nicola-s/oldwin) (YY-Thunks & VC-LTL5), and [media-kit](https://github.com/media-kit/media-kit) libmpv builds on macOS.

## License

CandyPlayer source code is licensed under [Apache-2.0](Cargo.toml). Prebuilt release packages bundle third-party `libmpv` shared libraries under their respective upstream open-source licenses (GPL / LGPL).
