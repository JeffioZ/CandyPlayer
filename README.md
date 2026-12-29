<div align="center">

<h1>
  <img alt="CandyPlayer logo" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Lightweight native local media player built with Rust, GPUI 0.3, and <code>libmpv</code>.</strong></p>

<p>Zero-copy hardware decoding, accurate 10-bit HDR playback, and a restrained GPU-rendered cinema interface<br>for Windows (x86_64) and macOS (Apple Silicon &amp; Intel) — extract and play with no extra runtime.</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI status" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#download--install"><img alt="Supported platforms" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#license"><img alt="Apache-2.0 license" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="Total downloads" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Download for Windows and macOS" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><strong>English</strong> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>

</div>

> **System requirements:** 64-bit Windows 10 / 11 (`x86_64`) or macOS 13+ (Apple Silicon `arm64` / Intel `x86_64`).  
> **Release status:** v0.1.0 ships standalone archives with `libmpv` bundled. Every release includes `SHA256SUMS.txt`.  
> **About this project:** CandyPlayer is a personal project built with AI to scratch the author's own local playback itch — combining zero-copy hardware decoding, accurate 10-bit HDR output, and a lightweight native GPU interface across Windows and macOS. Feature scope and defaults reflect personal viewing habits; it is shared openly under Apache-2.0, and issues or forks are welcome.

## Download & Install

Download the single-folder archive for your platform from [GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest) and extract it. The required `libmpv` shared library is bundled — no installer or separate runtime is needed.

| Platform | Architecture | Package | Video Backend & Hardware Decoding |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `vo=gpu-next` (D3D11 Flip + `d3d11va` / 10-bit HDR passthrough) |
| **macOS 13+** | Apple Silicon (`M1`–`M4`) | `CandyPlayer-v*-macos-arm64.zip` | `vo=libmpv` (`CAOpenGLLayer` + `VideoToolbox`) |
| **macOS 13+** | Intel (`x86_64`) | `CandyPlayer-v*-macos-x86_64.zip` | `vo=libmpv` (`CAOpenGLLayer` + `VideoToolbox`) |

> [!NOTE]
> **First launch on macOS:** Current builds use local ad-hoc signing (not yet Apple-notarized). If Gatekeeper warns that the app cannot be verified or is damaged, run once after extracting:
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> Or allow it in **System Settings → Privacy & Security → Open Anyway**.

## At a Glance

| Capability | Details |
| :--- | :--- |
| **HDR & Color** | Windows 10-bit HDR10 / Dolby Vision passthrough, automatic HDR passthrough vs. SDR `bt.2446a` dynamic tone-mapping based on display gamut and peak luminance, SDR Gamma 2.2 PQ washed-out correction on Windows HDR desktops, and ~140 nits OSD/subtitle dimming (`#D4DAE2`) in HDR mode. |
| **Hardware Decode** | Zero-copy `d3d11va` on Windows and `VideoToolbox` on macOS by default, with automatic fallback to software decoding when a stream or driver fails. |
| **Audio Pipeline** | Native `libmpv` `libswresample` matrix downmix with `+2.5 dB` center dialogue boost and anti-clipping normalization, exclusive HDMI AVR/eARC bitstream passthrough (auto-fallback to lossless PCM on non-AVR devices), standalone audio view, and up to 500% volume boost. |
| **Cinema Interface** | Borderless GPUI 0.3 native GPU canvas (`Mineral Cobalt Cinema` theme) with `14px` screen-edge snapping on Windows (hold `Alt` to bypass), three window scaling modes (fit window / fit video 85% borderless / fixed-width borderless), remembered window geometry, and fullscreen system clock. |
| **Playback Tools** | Timeline hover frame preview, right-click A-B loop, intro/outro skip, five bottom popovers (Speed / Video / Audio / Subtitles / Tools), GIF clip capture, contact sheet / storyboard export with `Y_avg > 18.0` black-frame filtering, `Ctrl+G` / `Cmd+G` exact time jump, and end-of-playback actions (quit / sleep / lock / shutdown with a 15-second countdown). |
| **Playlist & Search** | Side playlist drawer with multi-select, drag-to-reorder, sorting, played/unplayed filtering, automatic sibling episode matching in the same folder, SQLite WAL + FTS5 instant search, and a compact mini audio mode. |
| **Subtitles & Lyrics** | Automatic encoding repair (`UTF-8` / `GB18030` / `Big5` / `Shift-JIS`), dual-subtitle rendering, sandboxed sibling `Fonts/` loading without modifying system fonts, and built-in `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` lyrics parsing. |
| **Languages & Keymaps** | Four built-in UI languages (`English`, `简体中文`, `繁體中文`, `日本語`) and three keymap presets (`PotPlayer`, `IINA`, `VLC`) with custom rebinding and Backspace unbinding. |

## Data Directory & Portable Mode

On startup, CandyPlayer checks whether a `data/` directory exists beside the executable:

- **Portable mode:** If `data/` is present next to the binary, all settings (`config.toml`, `keymaps.toml`, `engine.conf`), database (`library.db`), thumbnail cache (`cache/`), and logs stay inside `data/` without writing to system directories.
- **Standard mode:**
  - **Windows:** `%LOCALAPPDATA%\CandyPlayer\`
  - **macOS:** `~/Library/Application Support/CandyPlayer/`

Routine disk logging is off by default (zero daily disk I/O). Only unhandled panics write to `logs/crash.log`; sanitized debug logs can be toggled at runtime under **Preferences → Advanced**.

## Architecture

CandyPlayer is organized as a five-crate Cargo workspace with strict one-way dependencies:

```text
candy-ui (GPUI 0.3 native GPU UI & interaction orchestration)
  ├──► candy-engine (libmpv 2.x dynamic bindings, macOS CAOpenGLLayer bridge, smart A/V policy, storyboard, MediaInfo)
  ├──► candy-platform (Win32 HDR host / macOS NSWindowBelow host, display/GPU probes, audio endpoints, OS integration)
  ├──► candy-network (SMB / NFS / WebDAV / DLNA source abstractions, read-ahead policy, updater state machine)
  └──► candy-core (pure Rust domain models, SQLite WAL + FTS5, config & keymaps, subtitle/lyrics/tag parsers)
```

<details>
<summary>Engineering notes &amp; repository layout</summary>

### Rendering & Runtime Notes

- **Dual-layer zero-copy compositing (Windows):** `candy-platform` creates a `WS_POPUP | WS_DISABLED` `video_hwnd` driven directly by `libmpv --wid` (`vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`) to preserve hardware decoding and 10-bit PQ/HLG DirectFlip/MPO passthrough. The upper `ui_hwnd` runs unmodified `gpui 0.3` with `WindowBackgroundAppearance::Transparent` (DirectComposition premultiplied alpha) and locks 1:1 to the video window in `WM_WINDOWPOSCHANGED`.
- **Dual-window OpenGL pipeline (macOS):** `MacVideoHost` attaches a borderless, click-through `NSWindowBelow` child window beneath the transparent Metal GPUI window. `candy-engine` uses the official `vo=libmpv` Render API with a custom Objective-C `CAOpenGLLayer` (`macos_gl_layer.m`) for frame scheduling, Retina `backingScaleFactor` sync, and zero-copy `VideoToolbox` decoding, paired with CoreText (`font-kit`) text rendering.
- **Dynamic `libmpv` loading:** `candy-engine` loads `libmpv-2.dll` / `libmpv.2.dylib` at runtime via `libloading`, searching `CANDY_MPV_DLL` first, then `Contents/Frameworks/` (macOS), the executable directory, workspace `bin/`, and system library paths. If no library is found, it falls back to `MockPlaybackEngine` so pure Rust unit tests remain runnable.
- **Isolated domain layer (`candy-core`):** No UI framework, FFI, or OS API dependencies. Includes SQLite WAL storage with `PRAGMA quick_check` recovery, FTS5 search, a 200 MB disk LRU thumbnail cache, and three-tier parameter persistence (global / per-file / session-reset).

### Directory Layout

```text
CandyPlayer/
├── Cargo.toml                  # Workspace root (Rust 2024, resolver = "3")
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja locale bundles
│   ├── icons/                  # App & 5 document-type vector icons (Windows/macOS)
│   └── themes/                 # Mineral Cobalt Cinema theme tokens
├── bin/                        # Local libmpv library during development (gitignored)
├── scripts/
│   ├── libmpv/                 # Custom trimmed GPL libmpv build scripts & smoke test
│   └── macos/                  # Info.plist, media-kit/Homebrew libmpv bundling & .app packaging
└── crates/
    ├── candy-core/             # Domain models, SQLite storage, subtitle/lyrics/tag/playlist parsers
    ├── candy-engine/           # libmpv FFI, macOS CAOpenGLLayer bridge, smart A/V policy, MediaInfo
    ├── candy-platform/         # Windows / macOS window hosts, display/audio/power/keychain/file assoc
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS abstractions, read-ahead & updater
    └── candy-ui/               # GPUI 0.3 desktop client & views
```

</details>

## Build from Source

### Prerequisites

- **OS:** Windows 10 / 11 (64-bit) or macOS 13+ (Apple Silicon / Intel, with Xcode Command Line Tools)
- **Rust:** 1.85+ (Rust Edition 2024)
- **Runtime `libmpv`:**
  - **Windows:** Place `libmpv-2.dll` (built via `.github/workflows/build-libmpv.yml`, or compatible builds from `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake`; see [scripts/libmpv/README.md](scripts/libmpv/README.md)) in `bin/libmpv-2.dll` or beside `CandyPlayer.exe`.
  - **macOS:** Fetch the trimmed `libmpv.2.dylib` via `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` and point `CANDY_MPV_DLL` to it, or use Homebrew's `mpv` (`/opt/homebrew/lib/libmpv.2.dylib`).

### Common Commands

```bash
# Lint (zero-warning policy)
cargo clippy --workspace --all-targets -- -D warnings

# Run all workspace tests
cargo test --workspace

# Run the desktop client (optional local file or folder path)
cargo run -p candy-ui -- [media-path]

# Build a release binary
cargo build --release -p candy-ui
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

- **v0.1.0 (Current):**
  - Windows `x86_64` portable package (dual-window 10-bit HDR compositing, `d3d11va`, file associations, full GPUI interface).
  - macOS `arm64` / `x86_64` standalone `.app` (CoreText rendering, `vo=libmpv` `CAOpenGLLayer` + `VideoToolbox`, AppKit dual-window Retina sync, CI OpenGL decode smoke test).
  - Underlying network protocol layer ready (`WebDAV` / `SMB` / `DLNA` / `NFS` abstractions and 256 MB remote read-ahead engine).
- **Planned:**
  - LAN / NAS bookmark management and remote directory browser UI.
  - Apple Developer notarization and `.dmg` distribution for macOS.
  - Signed online update manifest integration.

## Candy Family & Credits

CandyPlayer shares its icon geometry and Mineral Cobalt palette with other Candy projects: [CandyKit](https://github.com/JeffioZ/CandyKit) (Windows desktop utility), [CandyTick](https://github.com/JeffioZ/CandyTick) (Android GitHub & app-update tracker), and [CandyPack](https://github.com/JeffioZ/CandyPack) (compact Rust serialization library).

Built on [GPUI](https://github.com/zed-industries/zed), [libmpv](https://mpv.io/), and [media-kit](https://github.com/media-kit/media-kit) libmpv builds on macOS.

## License

CandyPlayer source code is licensed under [Apache-2.0](Cargo.toml). Prebuilt release packages bundle third-party `libmpv` shared libraries under their respective upstream open-source licenses (GPL / LGPL).
