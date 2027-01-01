<div align="center">

<h1>
  <img alt="CandyPlayer ロゴ" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Rust と <code>libmpv</code> で構築された軽量なクロスプラットフォームローカルメディアプレーヤー — 統合アーキテクチャで Windows 7 SP1–11 と macOS 13+ に対応。</strong></p>

<p>ゼロコピーのハードウェアデコード、正確な 10-bit HDR / 16-bit Metal EDR 出力、落ち着いたネイティブ GPU インターフェースを<br>Windows 7 SP1–11（x86_64）および macOS 13+（Apple Silicon / Intel）向けに提供。展開するだけですぐに再生できます。</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="最新リリース" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI ステータス" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#ダウンロードとインストール"><img alt="対応プラットフォーム" src="https://img.shields.io/badge/platform-Windows%207%E2%80%9311%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#ライセンス"><img alt="Apache-2.0 ライセンス" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="累計ダウンロード数" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Windows および macOS 向けをダウンロード" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <strong>日本語</strong> · <a href="README.ko.md">한국어</a></p>

</div>

> **動作環境：** 64-bit Windows 7 SP1 – 11（`x86_64`）または macOS 13 以降（Apple Silicon `arm64` / Intel `x86_64`）。  
> **リリース状況：** v0.2.0 はクロスプラットフォーム統合レンダリングアーキテクチャを採用し、`libmpv` 同梱のスタンドアロンアーカイブとして配布しています（Windows は約 `8–9 MB` 単一 `CandyPlayer.exe` で Win7 SP1–11 に対応、macOS はネイティブ Metal EDR `.app`）。各リリースには `SHA256SUMS.txt` が含まれます。  
> **このプロジェクトについて：** CandyPlayer は、作者自身のローカル視聴・音楽再生の習慣に合わせて AI の支援を得ながら開発した個人プロジェクトです。ゼロコピーのハードウェアデコード、正確な 10-bit HDR / Metal EDR 出力、軽量なネイティブ GPU インターフェースを一つのクロスプラットフォームプレーヤーにまとめています。機能範囲や既定動作は個人の好みを反映していますが、Apache-2.0 ライセンスで公開しており、試用・フィードバック・フォークを歓迎します。

## ダウンロードとインストール

[GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)（または最新 GitHub Actions CI アーティファクト）からお使いの環境向けのアーカイブをダウンロードして展開してください。インストーラーや追加ランタイムは不要です。

| プラットフォーム | アーキテクチャ | パッケージ | 映像バックエンド・ハードウェアデコード |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | ネイティブ `D3D11 + DirectComposition` UI + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR10・Dolby Vision パススルー） |
| **Windows 7 SP1 / 8 / 8.1** | `x86_64` | *（同一の単一 `CandyPlayer.exe`）* | シングルウィンドウ `OpenGL`（3.3 → 2.1）+ `vo=libmpv` OpenGL Render API へ自動フォールバック |
| **macOS 13+** | Apple Silicon（`M1`–`M4`） | `CandyPlayer-v*-macos-arm64.zip` | シングルウィンドウ・ネイティブ `Metal`（`CAMetalLayer` `RGBA16Float` 1600-nit EDR）+ ゼロコピー `IOSurface` + `vo=libmpv`（`VideoToolbox`） |
| **macOS 13+** | Intel（`x86_64`） | `CandyPlayer-v*-macos-x86_64.zip` | シングルウィンドウ・ネイティブ `Metal`（`CAMetalLayer` `RGBA16Float` EDR）+ ゼロコピー `IOSurface` + `vo=libmpv`（`VideoToolbox`、OpenGL Core フォールバック） |

> [!NOTE]
> **macOS での初回起動について**：現在のビルドはローカルの Ad-hoc 署名（Apple 公証未取得）です。初回起動時に「開発元を検証できない」または「壊れている」と表示される場合は、展開後にターミナルで以下を 1 回実行してください。
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> または「システム設定 → プライバシーとセキュリティ」から「このまま開く」を選択してください。

## 主な機能

| 機能 | 詳細 |
| :--- | :--- |
| **HDR / EDR・カラー** | Windows 10/11 で 10-bit HDR10 / Dolby Vision パススルーに対応し、macOS 13+ では 16-bit 浮動小数点 **Metal EDR（`ExtendedLinearDisplayP3`、XDR 最大 1600 nits）** とハードウェア ST.2084 PQ EOTF をネイティブ実装。ディスプレイ色域・ピーク輝度に応じて HDR/EDR パススルーと SDR `bt.2446a` 動的トーンマッピングを自動切替し、Windows HDR デスクトップでの SDR Gamma 2.2 PQ 白浮き補正や HDR 時の約 120–140 nits OSD・字幕輝度抑制（`#D4DAE2`）を備えています。 |
| **OS 最適化ネイティブバックエンド** | 統合 `crates/candy-ui` クライアントが OS ごとに最速の GPU パイプラインを自動選択します。Win10/11 は `D3D11 + DirectComposition`、Win7 SP1/8・旧ドライバは `OpenGL` 自動フォールバック（`.d3d11_probe` 保護付き）、macOS 13+ `arm64`/`x86_64` はシングルウィンドウ `Metal` + ゼロコピー `IOSurface`（`.metal_probe` 保護付き）。`CANDY_RENDERER=auto\|d3d11\|metal\|opengl` による手動指定にも対応。 |
| **ハードウェアデコード** | Windows では `d3d11va`、macOS では `VideoToolbox` を既定で有効にし、デコード失敗時は自動的にソフトウェアデコードへフォールバックします。 |
| **オーディオ処理・ステージ** | `libmpv` ネイティブの `libswresample` マトリクスによるマルチチャンネル→ステレオ変換（センター音声 `+2.5 dB` 補正・クリップ防止正規化）、HDMI AVR/eARC 排他ビットストリームパススルー、最大 500% 音量ブースト、**720 ms リニア光 4-Cloud ガウス背景クロスフェード**＆FNV-1a ゼロデコードカバーキャッシュ搭載のオーディオ専用ステージ、ミニ音楽モード（`Ctrl+M` / `⌘M`）。 |
| **シネマ UI** | フレームレス GPU キャンバス（`Mineral Cobalt Cinema` テーマ）。macOS 透過タイトルバー信号機ボタンおよび Windows カスタムキャプションボタンにネイティブ対応し、外部モニター切断時も安全なウィンドウ位置クランプ記憶、0-FPS アイドル休止、光学中央揃えショートカットバッジ、3 種コンテキストメニュー（キャンバス / リスト / タイムライン）、フルスクリーン時計＆バッテリー表示を搭載。 |
| **再生ツール** | シークバーのホバータイムコード表示、右クリック A-B リピート、OP/ED 自動スキップ、スリープタイマー、6 種類のボトムポップオーバー（再生速度 / 映像・色彩 / 音声 / 字幕 / 歌詞 / ツール）、`ffmpeg` 2 パス GIF キャプチャ＆黒フレーム除外（`Y_avg > 18.0`）付きサムネイルシート、`Ctrl+G` / `⌘G` 時間ジャンプ、`Ctrl+K` / `⌘K` クイック検索。 |
| **プレイリスト・検索** | `340px` サイドプレイリストドロワー（リスト / 最近 / 動的チャプター）に折りたたみ検索、複数選択一括バー、自然連番ソート、フォルダサブディレクトリ確認ダイアログ、`Ctrl+Z` / `⌘Z` 削除取り消し、SQLite WAL + FTS5 高速検索を搭載。 |
| **字幕・歌詞** | `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` の文字コード自動修復、デュアル字幕表示、システムフォントを汚さない同階層 `Fonts/` サンドボックス読み込み、`LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 歌詞パースを内蔵。 |
| **多言語・キーマップ** | 4 言語フルローカライズ UI（`English`、`简体中文`、`繁體中文`、`日本語`）、3 種類のキーマッププリセット（`PotPlayer`、`IINA`、`VLC`）＋対話式キー録音、94 形式のファイル関連付け管理に対応。 |

## データディレクトリとポータブルモード

CandyPlayer は起動時に実行ファイルと同じディレクトリに `data/` フォルダが存在するかを自動確認します。

- **ポータブルモード**：実行ファイルと同階層に `data/` がある場合、設定（`config.toml`、旧 `settings.toml` からの自動移行対応、`keymaps.toml`、`engine.conf`）、データベース（`library.db`、`library.sqlite` からの自動移行対応）、サムネイルキャッシュ（`cache/`）、ログはすべて `data/` 内に保存され、システムディレクトリには書き込みません。
- **通常モード**：
  - **Windows**：`%LOCALAPPDATA%\CandyPlayer\`
  - **macOS**：`~/Library/Application Support/CandyPlayer/`

通常運用時のディスクログ書き込みは既定で無効です（日常のディスク I/O ゼロ）。未処理の `panic` 発生時のみ `logs/crash.log` に記録し、トラブルシューティング時は「環境設定 → 詳細」からマスク済みデバッグログを動的に切り替えられます。

## アーキテクチャ

5 つのクレートによる厳密な単方向依存と**サードパーティライブラリ無改変**のレイヤー構成を採用しています。

```text
candy-ui（クロスプラットフォーム統合クライアント：winit 0.30 + egui 0.38、D3D11+DComp / Metal EDR / OpenGL）
  ├──► candy-engine  （libmpv 2.x 動的バインディング、OpenGL/IOSurface Render API、スマート AV・HDR/EDR ポリシー）
  ├──► candy-platform（Win7 互換動的 Win32 API、DualLayerHdrHost、macOS シングルウィンドウ AppKit/EDR ホスト）
  ├──► candy-network （SMB / NFS / WebDAV / DLNA ソース抽象、先読みポリシー、アップデータ状態機械）
  └──► candy-core    （純 Rust ドメインモデル、SQLite WAL + FTS5、設定・キーマップ、字幕・歌詞・タグパーサー）
```

<details>
<summary>技術設計の詳細とディレクトリ構成</summary>

### レンダリングとランタイム設計

- **Windows 適応デュアルバックエンド（`D3D11 + DirectComposition` / `OpenGL`）**：`eframe` を使わず `winit 0.30` + `egui 0.38` で直接構築。Win10/11 ではビルド時プリコンパイル済み DXBC シェーダーによる独自ネイティブ `D3D11 + DirectComposition` レンダラー（デバイスロスト時のテクスチャ自動復元付き）で 10-bit HDR `video_hwnd` 上に透過 HUD を合成し、Win7 SP1・Win8/8.1・旧 GPU では `glutin + egui_glow` OpenGL + `vo=libmpv` へ自動切替します。すべての Win8+/Win10+ API は実行時動的ロードとし、`x86_64-win7-windows-msvc` + `OldWin`（YY-Thunks + VC-LTL5）および CI の `scripts/windows/verify_win7_pe.py --gui` 厳格検査により静的インポート表の Win7 SP1 互換性を保証します。
- **macOS シングルウィンドウ・ネイティブ Metal EDR パイプライン（`macos_metal_bridge.m`）**：メインウィンドウの `NSView` に直接 `CAMetalLayer`（`MTLPixelFormatRGBA16Float` + `kCGColorSpaceExtendedLinearDisplayP3` + `wantsExtendedDynamicRangeContent = YES`）を接続。無改変の標準 `libmpv`（`vo=libmpv` + `VideoToolbox`）がゼロコピー `GL_RGBA16F` `IOSurface` テクスチャ（Apple Silicon UMA は `MTLStorageModeShared`、Intel 独立 GPU は `MTLStorageModeManaged`）へ描画し、単一 Metal パスで ST.2084 PQ EOTF → Extended Linear Display P3 変換とカラーマネージド UI 合成を行います（異常時は OpenGL Core `4.1 → 3.2` へ自動フォールバック）。
- **`libmpv` の動的ロード**：`candy-engine` は `libloading` 経由で `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 実行ファイル同階層 → ワークスペース `bin/` → システムパスを探索し、未配置時は `MockPlaybackEngine` へ安全にフォールバックします。
- **ドメイン層の完全分離（`candy-core`）**：UI フレームワーク・FFI・OS API に一切依存せず、SQLite WAL（破損自己修復付き）、FTS5 全文検索、200 MB LRU サムネイルキャッシュを内蔵しています。

### ディレクトリ構成

```text
CandyPlayer/
├── Cargo.toml                  # 統合 Workspace ルート設定（Rust 2024, resolver = "3"）
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja 言語リソース
│   ├── icons/                  # アプリ・5 種ドキュメント用ベクターアイコン（Windows/macOS 共通）
│   └── themes/                 # Mineral Cobalt Cinema テーマトークン
├── bin/                        # ローカル開発用の libmpv 配置先（git 管理外）
├── scripts/
│   ├── libmpv/                 # Win7–11 共通 GPL 軽量 libmpv ビルドスクリプト・Smoke Test
│   ├── windows/                # Win7 PE 静的インポート・リソース監査（verify_win7_pe.py）
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 同梱・.app パッケージスクリプト
└── crates/
    ├── candy-core/             # ドメインモデル、SQLite ストレージ、字幕・歌詞・タグ・プレイリストパーサー
    ├── candy-engine/           # libmpv FFI、OpenGL/IOSurface Render API、スマート AV・HDR/EDR ポリシー
    ├── candy-platform/         # Win7 互換 Windows / macOS シングルウィンドウホスト、ディスプレイ/EDR/音声/電源/関連付け
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 抽象、先読み・アップデータ
    └── candy-ui/               # クロスプラットフォーム統合クライアント（D3D11+DComp / Metal EDR / OpenGL）
```

</details>

## ソースからのビルド

### 必要環境

- **OS**：Windows 7 SP1 – 11（64-bit）または macOS 13+（Apple Silicon / Intel、Xcode Command Line Tools 必須）
- **Rust**：1.85+（Rust Edition 2024 対応）；Windows で `x86_64-win7-windows-msvc`（`-Zbuild-std`）をビルドする場合は nightly と `rust-src` が必要
- **ランタイム `libmpv`**：
  - **Windows**：`.github/workflows/build-libmpv.yml`（`win7_compat=true` で `d3d11+gl+msvcrt` 共通版をビルド可能）または `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake` 互換の `libmpv-2.dll`（詳細は [scripts/libmpv/README.md](scripts/libmpv/README.md)）を `bin/libmpv-2.dll` または実行ファイルと同階層に配置します。
  - **macOS**：`bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` または Homebrew の `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）を使用できます。

### 主なコマンド

```bash
# 統合ワークスペースの静的解析・テスト（警告ゼロ基準）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# ローカル起動
cargo run -p candy-ui -- [メディアパス]

# Windows 7 SP1–11 統合リリースビルド（Windows + nightly + rust-src）
cargo build --release --target x86_64-win7-windows-msvc \
  -Zbuild-std=std,panic_abort -p candy-ui --bin CandyPlayer

# PE サブシステム・アイコン/マニフェスト/バージョン資源・Win7 SP1 静的インポート監査
python scripts/windows/verify_win7_pe.py \
  target/x86_64-win7-windows-msvc/release/CandyPlayer.exe --gui
```

<details>
<summary>macOS ローカル <code>.app</code> パッケージの作成</summary>

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

</details>

## 現在のステータスとロードマップ

- **v0.2.0（現行）**：
  - **クロスプラットフォーム統合クライアント（`crates/candy-ui`）**：Windows 7 SP1–11 を約 `8–9 MB` 単一 `CandyPlayer.exe` に統合（Win10/11 は `D3D11 + DirectComposition` 10-bit HDR、Win7/8 は `OpenGL` 自動切替、`verify_win7_pe.py` 厳格 CI ゲート）、macOS 13+（`arm64` / `x86_64`）はシングルウィンドウ・ネイティブ Metal 16-bit EDR + ゼロコピー `IOSurface` + `VideoToolbox` へ刷新。
  - **オーディオ・UX 磨き込み**：720 ms リニア光ガウス背景クロスフェード、FNV-1a カバーゼロフリッカーキャッシュ、ミニ音楽モード刷新、外部モニター切断対応ウィンドウ位置復元、4 言語フルローカライズ、Win7 共通 `--win7-compat` `libmpv-2.dll` CI レシピ。
  - **下層ネットワーク基盤**：`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象と 256 MB リモート先読みエンジン。
- **今後の予定**：
  - LAN / NAS ブックマーク管理およびリモートディレクトリブラウザー UI。
  - macOS の Apple Developer 公証と `.dmg` ディスクイメージ配布。

## Candy シリーズと謝辞

CandyPlayer は他の Candy プロジェクトとアイコン造形および Mineral Cobalt カラーパレットを共有しています：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows ネイティブユーティリティ）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android 向け GitHub・アプリ更新トラッカー）、[CandyPack](https://github.com/JeffioZ/CandyPack)（軽量 Rust シリアライゼーションライブラリ）。

UI および再生コアは [libmpv](https://mpv.io/)、[egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit)、[OldWin](https://github.com/nicola-s/oldwin)（YY-Thunks & VC-LTL5）、および macOS 向け [media-kit](https://github.com/media-kit/media-kit) の `libmpv` ビルドを基盤としています。

## ライセンス

CandyPlayer のソースコードは [Apache-2.0](Cargo.toml) ライセンスの下で公開されています。プリビルドアーカイブに同梱されるサードパーティ製 `libmpv` 共有ライブラリには、それぞれの上流オープンソースライセンス（GPL / LGPL）が適用されます。
