<div align="center">

<h1>
  <img alt="CandyPlayer 標誌" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>基於 Rust 與 <code>libmpv</code> 的輕量級跨平台本機影音播放器——統一架構涵蓋 Windows 7 SP1–11 與 macOS 13+。</strong></p>

<p>支援零拷貝硬體解碼、10-bit HDR / 16-bit Metal EDR 色彩輸出與克制的原生 GPU 介面，<br>涵蓋 Windows 7 SP1–11（x86_64）與 macOS 13+（Apple Silicon / Intel），解壓即可播放。</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="最新版本" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI 狀態" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#下載與安裝"><img alt="支援平台" src="https://img.shields.io/badge/platform-Windows%207%E2%80%9311%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#開源授權"><img alt="Apache-2.0 授權" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="累計下載" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="下載 Windows 與 macOS 版本" src="https://img.shields.io/badge/%E4%B8%8B%E8%BC%89-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <strong>繁體中文</strong> · <a href="README.ja.md">日本語</a> · <a href="README.ko.md">한국어</a></p>

</div>

> **系統需求：** 64 位元 Windows 7 SP1 – 11（`x86_64`）或 macOS 13 以上（Apple Silicon `arm64` / Intel `x86_64`）。  
> **版本狀態：** v0.2.0 全面採用跨平台統一渲染架構，提供內嵌 `libmpv` 的獨立免安裝壓縮檔（Windows 為約 `8–9 MB` 單檔 `CandyPlayer.exe` 涵蓋 Win7 SP1–11；macOS 提供原生 Metal EDR 獨立 `.app`）。每個正式版本均隨附 `SHA256SUMS.txt` 校驗檔。  
> **關於專案：** CandyPlayer 是作者借助 AI 輔助開發的個人專案，用來滿足自己日常本機觀影與音訊播放習慣——將零拷貝硬解、10-bit HDR / Metal EDR 色彩輸出與輕量原生 GPU 介面整合在同一個跨平台播放器裡。功能取捨與預設行為偏向個人使用方式，採 Apache-2.0 授權開源，歡迎試用、回饋或自行修改。

## 下載與安裝

前往 [GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)（或最新 GitHub Actions CI 產物）下載對應系統的單層壓縮檔並解壓，無需安裝程式或額外 VC++ 執行環境。

| 平台 | 架構 | 安裝套件 | 視訊後端與硬體解碼 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | 自研原生 `D3D11 + DirectComposition` UI + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR10 與杜比視界直通） |
| **Windows 7 SP1 / 8 / 8.1** | `x86_64` | *（同一個單 `CandyPlayer.exe`）* | 自動回退單視窗 `OpenGL`（3.3 → 2.1）+ `vo=libmpv` OpenGL Render API |
| **macOS 13+** | Apple Silicon（`M1`–`M4`） | `CandyPlayer-v*-macos-arm64.zip` | 原生單視窗 `Metal`（`CAMetalLayer` `RGBA16Float` 1600-nit EDR）+ 零拷貝 `IOSurface` + `vo=libmpv`（`VideoToolbox` 硬解） |
| **macOS 13+** | Intel（`x86_64`） | `CandyPlayer-v*-macos-x86_64.zip` | 原生單視窗 `Metal`（`CAMetalLayer` `RGBA16Float` EDR）+ 零拷貝 `IOSurface` + `vo=libmpv`（`VideoToolbox` 硬解，OpenGL Core 保底） |

> [!NOTE]
> **macOS 首次啟動提示**：目前版本採用本機 Ad-hoc 自簽署，尚未經過 Apple 公證。若首次開啟提示「無法驗證開發者」或「已損毀」，解壓後於終端機執行一次：
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 或前往「系統設定 → 隱私權與安全性」點擊「仍要打開」。

## 功能一覽

| 功能 | 說明 |
| :--- | :--- |
| **HDR / EDR 與色彩** | Windows 10/11 支援 10-bit HDR10 / Dolby Vision 直通；macOS 13+ 原生支援 16-bit 浮點 **Metal EDR（`ExtendedLinearDisplayP3`，XDR 螢幕最高 1600 nits）** 與硬體 ST.2084 PQ EOTF；依顯示器色域與峰值亮度在 HDR/EDR 直通和 SDR `bt.2446a` 動態色調映射間切換，內建 Windows HDR 桌面 SDR Gamma 2.2 PQ 防發灰修正與 HDR 模式下約 120–140 nits 的 OSD / 字幕降亮（`#D4DAE2`）。 |
| **多平台自適應原生後端** | 統一的 `crates/candy-ui` 用戶端會依作業系統自動啟用最強原生 GPU 管線：Win10/11 動態載入 `dcomp.dll` 執行原生 `D3D11 + DirectComposition` 透明 UI 與 10-bit HDR 視訊疊加，Win7 SP1 / Win8 或舊版驅動自動無縫回退 `OpenGL`（內建 `.d3d11_probe` 防當機哨兵），macOS 13+ `arm64`/`x86_64` 自動啟用單視窗原生 `Metal` + 零拷貝 `IOSurface`（內建 `.metal_probe` 哨兵），支援 `CANDY_RENDERER=auto\|d3d11\|metal\|opengl` 覆寫。 |
| **硬&#8288;體&#8288;解&#8288;碼** | Windows 預設啟用 `d3d11va`，macOS 預設啟用 `VideoToolbox`，解碼異常時自動回退至軟體解碼。 |
| **音&#8288;訊&#8288;與&#8288;舞&#8288;台** | 基於 `libmpv` 原生 `libswresample` 矩陣實現多聲道轉立體聲中置人聲 `+2.5 dB` 補償與防破音歸一化；支援 HDMI AVR/eARC 獨佔源碼直通、最高 500% 音量增益、獨立純音訊舞台（**720ms 線性光 4-Cloud 高斯環境光平滑過渡** + FNV-1a 同專輯零解碼封面快取）以及迷你音樂模式（`Ctrl+M` / `⌘M`）。 |
| **觀&#8288;影&#8288;介&#8288;面** | 無邊框原生 GPU 畫布（`Mineral Cobalt Cinema` 主題），原生適配 macOS 透明標題列交通燈與 Windows 自繪控制按鈕；支援多螢幕拔屏安全的視窗幾何記憶、靜止 0-FPS 休眠、光學置中快速鍵膠囊、畫布/清單/時間軸三類右鍵選單與全螢幕即時時鐘/電量膠囊。 |
| **播&#8288;放&#8288;工&#8288;具** | 進度列懸停時間預覽、右鍵 A-B 循環、片頭/片尾自動跳過、睡眠定時、6 大底部浮層（倍速 / 畫面與色彩 / 聲音 / 字幕 / 歌詞 / 工具）、基於 `ffmpeg` 的兩遍調色盤 GIF 擷取與故事板拼接（內建 `Y_avg > 18.0` 黑影格過濾）、`Ctrl+G` / `⌘G` 精確跳轉與 `Ctrl+K` / `⌘K` 極速搜尋。 |
| **清&#8288;單&#8288;與&#8288;搜&#8288;尋** | `340px` 右側播放清單抽屜（清單 / 最近 / 動態章節三欄），支援折疊搜尋、多選批次列、自然劇集排序、匯入資料夾子目錄詢問視窗、`Ctrl+Z` / `⌘Z` 刪除復原與 SQLite WAL + FTS5 瞬時檢索。 |
| **字&#8288;幕&#8288;與&#8288;歌&#8288;詞** | 自動修復 `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` 字幕編碼，支援雙字幕渲染與同目錄 `Fonts/` 沙盒掛載（不更動系統字型）；內建 `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 歌詞解析。 |
| **語&#8288;言&#8288;與&#8288;熱&#8288;鍵** | 內建簡體中文、繁體中文、English、日本語四種全量介面語言，提供 `PotPlayer` / `IINA` / `VLC` 三套快速鍵預設、互動式按鍵錄製，以及 94 種媒體格式檔案關聯管理。 |

## 資料目錄與可攜模式

啟動時，CandyPlayer 會檢查執行檔同層目錄是否存在 `data/` 資料夾：

- **可攜模式**：若同層存在 `data/`，設定檔（`config.toml` 並自動相容遷移舊版 `settings.toml`、`keymaps.toml`、`engine.conf`）、媒體庫（`library.db` 並自動遷移 `library.sqlite`）、縮圖快取（`cache/`）與紀錄皆會儲存在該目錄中，不寫入系統目錄。
- **一般模式**：
  - **Windows**：`%LOCALAPPDATA%\CandyPlayer\`
  - **macOS**：`~/Library/Application Support/CandyPlayer/`

日常磁碟紀錄預設關閉（無日常磁碟寫入）。僅在發生未捕獲 `panic` 時寫入 `logs/crash.log`；需要除錯時可在「偏好設定 → 進階」中即時開啟去敏除錯紀錄。

## 架構概覽

專案由 5 個嚴格單向依賴的 Rust crate 分層組織，**零魔改第三方程式庫**：

```text
candy-ui（全平台統一用戶端：winit 0.30 + egui 0.38，D3D11+DComp / Metal EDR / OpenGL 自適應後端）
  ├──► candy-engine  （libmpv 2.x 動態繫結、OpenGL/IOSurface Render API、智慧影音與 HDR/EDR 策略）
  ├──► candy-platform（Win7 相容動態 Win32 API、DualLayerHdrHost、macOS 單視窗 AppKit/EDR 宿主與系統整合）
  ├──► candy-network （SMB / NFS / WebDAV / DLNA 資料來源抽象、預讀策略與更新狀態機）
  └──► candy-core    （純 Rust 領域模型、SQLite WAL + FTS5、設定與快速鍵、字幕/歌詞/標籤解析）
```

<details>
<summary>工程設計說明與目錄結構</summary>

### 渲染與執行期實作

- **Windows 自適應雙後端（`D3D11 + DirectComposition` / `OpenGL`）**：直接基於 `winit 0.30` + `egui 0.38` 建構（不依賴 `eframe`）。Win10/11 下以建置期預編譯的 DXBC 著色器驅動自研原生 `D3D11 + DirectComposition` 渲染器（支援裝置遺失紋理影子恢復），將透明 HUD 精準合成在 `DualLayerHdrHost` 的 10-bit HDR `video_hwnd` 之上；Win7 SP1、Win8/8.1 或舊版顯示卡下自動切換至 `glutin + egui_glow` OpenGL + `vo=libmpv`。所有 Win8+/Win10+ API 皆採執行期動態載入，配合 `x86_64-win7-windows-msvc` + `OldWin`（YY-Thunks + VC-LTL5）及 CI 強制 `scripts/windows/verify_win7_pe.py --gui` 稽核，確保靜態匯入表 100% 符合 Windows 7 SP1 規範。
- **macOS 單視窗原生 Metal EDR 管線（`macos_metal_bridge.m`）**：在主視窗 `NSView` 上直接掛載原生 `CAMetalLayer`（`MTLPixelFormatRGBA16Float` + `kCGColorSpaceExtendedLinearDisplayP3` + `wantsExtendedDynamicRangeContent = YES`）。原生未魔改的 `libmpv` 透過 `vo=libmpv` + `VideoToolbox` 將影格零拷貝渲染至 `GL_RGBA16F` `IOSurface` 共享紋理（Apple Silicon UMA 使用 `MTLStorageModeShared`，Intel 獨顯使用 `MTLStorageModeManaged`），單 Pass Metal 著色器完成 ST.2084 PQ EOTF → Extended Linear Display P3 色彩還原與 UI 疊加，老舊或異常環境自動回退 OpenGL Core（`4.1 → 3.2`）。
- **執行期動態載入 `libmpv`**：`candy-engine` 透過 `libloading` 依「環境變數 `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 執行檔同層目錄 → 工作區 `bin/` → 系統動態庫路徑」順序尋找 `libmpv-2.dll` / `libmpv.2.dylib`。未找到時平滑降級為 `MockPlaybackEngine`，不會當機。
- **純領域層隔離（`candy-core`）**：不依賴 UI 框架、FFI 或系統 API，內建 SQLite WAL 與 `PRAGMA quick_check` 損壞自癒、FTS5 檢索、200 MB 磁碟 LRU 縮圖快取，以及三態參數持久化。

### 目錄結構

```text
CandyPlayer/
├── Cargo.toml                  # 統一 Workspace 根設定（Rust 2024, resolver = "3"）
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja 語系檔
│   ├── icons/                  # 應用程式與 5 類文件向量圖示（Windows/macOS 共用）
│   └── themes/                 # Mineral Cobalt Cinema 主題權杖
├── bin/                        # 本機開發期放置 libmpv 動態程式庫（已忽略）
├── scripts/
│   ├── libmpv/                 # Win7–11 通用 GPL 精簡版 libmpv 建置腳本與 Smoke Test
│   ├── windows/                # Win7 PE 靜態匯入表與資源稽核器（verify_win7_pe.py）
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 封裝與 .app 腳本
└── crates/
    ├── candy-core/             # 領域模型、SQLite 儲存、字幕/歌詞/標籤/清單解析
    ├── candy-engine/           # libmpv FFI、OpenGL/IOSurface Render API、智慧影音與 HDR/EDR 策略
    ├── candy-platform/         # Win7 相容 Windows / macOS 單視窗宿主、顯示器/EDR/音訊/電源/憑證/檔案關聯
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 協定抽象、預讀策略與更新狀態機
    └── candy-ui/               # 全平台統一用戶端（D3D11+DComp / Metal EDR / OpenGL）
```

</details>

## 從原始碼建置

### 環境需求

- **作業系統**：Windows 7 SP1 – 11（64 位元）或 macOS 13+（Apple Silicon / Intel，需安裝 Xcode Command Line Tools）
- **Rust 工具鏈**：Rust 1.85+（支援 Rust Edition 2024）；於 Windows 編譯 Win7–11 通用目標 `x86_64-win7-windows-msvc`（`-Zbuild-std`）時需 nightly 與 `rust-src` 元件
- **執行期 `libmpv`**：
  - **Windows**：將 `libmpv-2.dll`（可透過 `.github/workflows/build-libmpv.yml` 啟用 `win7_compat=true` 建置 `d3d11+gl+msvcrt` 全系統通用版，亦相容 `zhongfly/mpv-winbuild` 與 `shinchiro/mpv-winbuild-cmake`，詳見 [scripts/libmpv/README.md](scripts/libmpv/README.md)）放入 `bin/libmpv-2.dll` 或執行檔同層目錄。
  - **macOS**：開發期可執行 `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` 取得精簡版 `libmpv.2.dylib` 並透過 `CANDY_MPV_DLL` 指定，或直接使用 Homebrew 的 `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）。

### 常用指令

```bash
# 統一工作區靜態檢查與測試（零警告門禁）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 本機啟動 CandyPlayer
cargo run -p candy-ui -- [可選媒體路徑]

# 建置 Windows 7 SP1–11 統一 Release 版本（Windows + nightly + rust-src）
cargo build --release --target x86_64-win7-windows-msvc \
  -Zbuild-std=std,panic_abort -p candy-ui --bin CandyPlayer

# 稽核 PE 子系統、內嵌圖示/清單/版本資源與 Win7 SP1 靜態匯入表
python scripts/windows/verify_win7_pe.py \
  target/x86_64-win7-windows-msvc/release/CandyPlayer.exe --gui
```

<details>
<summary>macOS 本機封裝 <code>.app</code></summary>

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

</details>

## 目前版本與規劃

- **v0.2.0（目前版本）**：
  - **全平台統一渲染架構（`crates/candy-ui`）**：Windows 7 SP1–11 統一為約 `8–9 MB` 單一 `CandyPlayer.exe`（Win10/11 自動啟用 `D3D11 + DirectComposition` 真 10-bit HDR，Win7/8 自動回退 `OpenGL`，CI 強制 `verify_win7_pe.py` 稽核）；macOS 13+（`arm64` / `x86_64`）升級為單視窗原生 Metal 16-bit 浮點 EDR + 零拷貝 `IOSurface` + `VideoToolbox` 硬解。
  - **發燒級音訊與體驗打磨**：720ms 線性光 4-Cloud 高斯音訊環境光平滑過渡、FNV-1a 同專輯封面零閃爍快取、迷你音樂模式、拔屏安全視窗記憶、4 語言全量在地化，以及 `--win7-compat`（`d3d11` + `gl` + `msvcrt`）通用 `libmpv-2.dll` 雲端建置管線。
  - **底層網路協定堆疊就緒**：`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象與 256 MB 遠端預讀引擎。
- **後續規劃**：
  - 區域網路 / NAS 書籤管理與遠端目錄瀏覽介面。
  - macOS Apple Developer 公證與 `.dmg` 映像檔分發。

## Candy 系列與致謝

CandyPlayer 與 Candy 系列其他專案共用圖形語言與礦鈷色階：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows 原生效率工具）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android GitHub 訂閱與多商店更新工具）與 [CandyPack](https://github.com/JeffioZ/CandyPack)（輕量級 Rust 序列化函式庫）。

介面與解碼核心基於 [libmpv](https://mpv.io/)、[egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit)、[OldWin](https://github.com/nicola-s/oldwin)（YY-Thunks & VC-LTL5），macOS 預編譯核心使用 [media-kit](https://github.com/media-kit/media-kit) 的 `libmpv` 建置。

## 開源授權

CandyPlayer 原始碼採用 [Apache-2.0](Cargo.toml) 授權發布；預編譯壓縮檔內嵌的第三方 `libmpv` 動態程式庫遵循其各自上游開源授權（GPL / LGPL）。
