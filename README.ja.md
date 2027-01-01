<div align="center">

<h1>
  <img alt="CandyPlayer ロゴ" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Rust と <code>libmpv</code> で構築された軽量なクロスプラットフォームローカルメディアプレーヤー — 単一バイナリで Windows 7 SP1–11 と macOS に対応。</strong></p>

<p>ゼロコピーのハードウェアデコード、正確な 10-bit HDR 出力、落ち着いたネイティブ GPU インターフェースを<br>Windows 7 SP1–11（x86_64）および macOS 13+（Apple Silicon / Intel）向けに提供。展開するだけですぐに再生できます。</p>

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
> **リリース状況：** v0.2.0 は `libmpv` を同梱したスタンドアロンアーカイブとして配布し、Windows 7 SP1–11 統合の **Plan C デュアルバックエンドクライアント**（約 `8–9 MB` 単一 `.exe`）を備えています。各リリースには `SHA256SUMS.txt` が含まれます。  
> **このプロジェクトについて：** CandyPlayer は、作者自身のローカル視聴・音楽再生の習慣に合わせて AI の支援を得ながら開発した個人プロジェクトです。ゼロコピーのハードウェアデコード、正確な 10-bit HDR 出力、軽量なネイティブ GPU インターフェースを一つのクロスプラットフォームプレーヤーにまとめています。機能範囲や既定動作は個人の好みを反映していますが、Apache-2.0 ライセンスで公開しており、試用・フィードバック・フォークを歓迎します。

## ダウンロードとインストール

[GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)（または最新 GitHub Actions CI アーティファクト）からお使いの環境向けのアーカイブをダウンロードして展開してください。インストーラーや追加ランタイムは不要です。

| プラットフォーム | アーキテクチャ | パッケージ | 映像バックエンド・ハードウェアデコード |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11（Plan C 統合版）** | `x86_64` | `CandyPlayer-Win7-Demo-x86_64.zip` | ネイティブ `D3D11 + DirectComposition` UI + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR パススルー） |
| **Windows 7 SP1 / 8.1（Plan C 統合版）** | `x86_64` | *（同一の単一 `.exe`）* | シングルウィンドウ `OpenGL`（3.3 → 2.1）+ `vo=libmpv` OpenGL Render API へ自動フォールバック |
| **Windows 10 / 11（GPUI クラシック版）** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `gpui 0.3` + `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR パススルー） |
| **macOS 13+** | Apple Silicon（`M1`–`M4`）/ Intel（`x86_64`） | `CandyPlayer-v*-macos-{arm64,x86_64}.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox`） |

> [!NOTE]
> **macOS での初回起動について**：現在のビルドはローカルの Ad-hoc 署名（Apple 公証未取得）です。初回起動時に「開発元を検証できない」または「壊れている」と表示される場合は、展開後にターミナルで以下を 1 回実行してください。
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> または「システム設定 → プライバシーとセキュリティ」から「このまま開く」を選択してください。

## 主な機能

| 機能 | 詳細 |
| :--- | :--- |
| **HDR・カラー** | Windows 10/11 で 10-bit HDR10 / Dolby Vision パススルーに対応。ディスプレイの色域・ピーク輝度に応じて HDR パススルーと SDR `bt.2446a` 動的トーンマッピングを自動切替し、Windows HDR デスクトップでの SDR Gamma 2.2 PQ 白浮き補正や HDR 時の約 140 nits OSD・字幕輝度抑制（`#D4DAE2`）を備えています。 |
| **動的デュアルバックエンド（Plan C）** | 約 `8–9 MB` の単一バイナリが Win10/11 では `dcomp.dll` を動的ロードしてネイティブ `D3D11 + DirectComposition` 透過 HUD + 10-bit HDR 合成を実行し、Win7 SP1 や旧ドライバではシングルウィンドウ `OpenGL` へ自動フォールバック（`.d3d11_probe` クラッシュ保護と `CANDY_RENDERER=auto\|d3d11\|opengl` 指定に対応）。 |
| **ハードウェアデコード** | Windows では `d3d11va`、macOS では `VideoToolbox` を既定で有効にし、デコード失敗時は自動的にソフトウェアデコードへフォールバックします。 |
| **オーディオ処理・ステージ** | `libmpv` ネイティブの `libswresample` マトリクスによるマルチチャンネル→ステレオ変換（センター音声 `+2.5 dB` 補正・クリップ防止正規化）、HDMI AVR/eARC 排他ビットストリームパススルー、最大 500% 音量ブースト、**720 ms リニア光 4-Cloud ガウス背景クロスフェード**＆FNV-1a ゼロデコードカバーキャッシュ搭載のオーディオ専用ステージ、刷新されたミニ音楽モード（`Ctrl+M`）。 |
| **シネマ UI** | フレームレス GPU キャンバス（`Mineral Cobalt Cinema` テーマ）。外部モニター切断時も安全なウィンドウ位置クランプ記憶、0-FPS アイドル休止、光学中央揃えショートカットバッジ、3 種コンテキストメニュー（キャンバス / リスト / タイムライン）、フルスクリーン時計＆バッテリー表示を搭載。 |
| **再生ツール** | シークバーのホバータイムコード表示、右クリック A-B リピート、OP/ED 自動スキップ、スリープタイマー、6 種類のボトムポップオーバー（再生速度 / 映像・色彩 / 音声 / 字幕 / 歌詞 / ツール）、`ffmpeg` 2 パス GIF キャプチャ＆黒フレーム除外（`Y_avg > 18.0`）付きサムネイルシート、`Ctrl+G` 時間ジャンプ、`Ctrl+K` クイック検索。 |
| **プレイリスト・検索** | `340px` サイドプレイリストドロワー（リスト / 最近 / 動的チャプター）に折りたたみ検索、複数選択一括バー、自然連番ソート、フォルダサブディレクトリ確認ダイアログ、`Ctrl+Z` 削除取り消し、SQLite WAL + FTS5 高速検索を搭載。 |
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

厳密な単方向依存と**サードパーティライブラリ無改変**のレイヤー構成を採用しています。

```text
candy-win7（Plan C Win7–11 / クロスプラットフォーム統合クライアント：winit 0.30 + egui 0.38、D3D11+DComp / OpenGL）
candy-ui  （GPUI 0.3 デスクトップクライアント：Win10/11・macOS）
  ├──► candy-engine  （libmpv 2.x 動的バインディング、OpenGL Render API、macOS CAOpenGLLayer、スマート AV ポリシー）
  ├──► candy-platform（Win7 互換動的 Win32 API、DualLayerHdrHost、macOS NSWindowBelow、OS 統合）
  ├──► candy-network （SMB / NFS / WebDAV / DLNA ソース抽象、先読みポリシー、アップデータ状態機械）
  └──► candy-core    （純 Rust ドメインモデル、SQLite WAL + FTS5、設定・キーマップ、字幕・歌詞・タグパーサー）
```

<details>
<summary>技術設計の詳細とディレクトリ構成</summary>

### レンダリングとランタイム設計

- **Plan C 動的デュアルバックエンド（`crates/candy-win7`）**：`eframe` を使わず `winit 0.30` + `egui 0.38` で直接構築。Win10/11 ではビルド時プリコンパイル済み DXBC シェーダーによる独自ネイティブ `D3D11 + DirectComposition` レンダラー（デバイスロスト時のテクスチャ自動復元付き）で 10-bit HDR `video_hwnd` 上に透過 HUD を合成し、Win7 SP1・旧 GPU・macOS・Linux では `glutin + egui_glow` OpenGL + `vo=libmpv` へ自動切替します。すべての Win8+/Win10+ API は実行時動的ロードとし、`x86_64-win7-windows-msvc` + `OldWin`（YY-Thunks + VC-LTL5）および CI の `scripts/windows/verify_win7_pe.py --gui` 厳格検査により静的インポート表の Win7 SP1 互換性を保証します。
- **macOS デュアルウィンドウ OpenGL パイプライン**：`MacVideoHost` が透過 Metal ウィンドウの背面にクリック透過の `NSWindowBelow` 子ウィンドウを配置し、`candy-engine` が公式 `vo=libmpv` Render API と独自 Objective-C `CAOpenGLLayer`（`macos_gl_layer.m`）でフレームスケジューリングと `VideoToolbox` デコードを行います。
- **`libmpv` の動的ロード**：`candy-engine` は `libloading` 経由で `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 実行ファイル同階層 → ワークスペース `bin/` → システムパスを探索し、未配置時は `MockPlaybackEngine` へ安全にフォールバックします。
- **ドメイン層の完全分離（`candy-core`）**：UI フレームワーク・FFI・OS API に一切依存せず、SQLite WAL（破損自己修復付き）、FTS5 全文検索、200 MB LRU サムネイルキャッシュを内蔵しています。

### ディレクトリ構成

```text
CandyPlayer/
├── Cargo.toml                  # Workspace ルート設定（Rust 2024, resolver = "3"）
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
    ├── candy-engine/           # libmpv FFI、OpenGL Render API、macOS CAOpenGLLayer、スマート AV ポリシー
    ├── candy-platform/         # Win7 互換 Windows / macOS ホスト、ディスプレイ・音声・電源・認証・関連付け
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 抽象、先読み・アップデータ
    ├── candy-ui/               # GPUI 0.3 デスクトップクライアント・ビュー
    └── candy-win7/             # Plan C 統合 Win7 SP1–11 クライアント（D3D11+DComp / OpenGL、約 8–9 MB）
```

</details>

## ソースからのビルド

### 必要環境

- **OS**：Windows 7 SP1 – 11（64-bit）または macOS 13+（Apple Silicon / Intel、Xcode Command Line Tools 必須）
- **Rust**：1.85+（Rust Edition 2024 対応）；`x86_64-win7-windows-msvc`（`-Zbuild-std`）ビルドには nightly と `rust-src` が必要
- **ランタイム `libmpv`**：
  - **Windows**：`.github/workflows/build-libmpv.yml`（`win7_compat=true` で `d3d11+gl+msvcrt` 共通版をビルド可能）または `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake` 互換の `libmpv-2.dll`（詳細は [scripts/libmpv/README.md](scripts/libmpv/README.md)）を `bin/libmpv-2.dll` または実行ファイルと同階層に配置します。
  - **macOS**：`bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` または Homebrew の `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）を使用できます。

### 主なコマンド

```bash
# ワークスペースの静的解析・テスト（警告ゼロ基準）
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Plan C 統合クライアントの静的解析・テスト
cargo clippy --manifest-path crates/candy-win7/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path crates/candy-win7/Cargo.toml

# Windows 7 SP1–11 統合リリースビルド（Windows + nightly + rust-src）
cargo build --release --manifest-path crates/candy-win7/Cargo.toml \
  --target x86_64-win7-windows-msvc -Zbuild-std=std,panic_abort --bin CandyPlayer-Win7

# PE サブシステム・アイコン/マニフェスト/バージョン資源・Win7 静的インポート監査
python scripts/windows/verify_win7_pe.py \
  crates/candy-win7/target/x86_64-win7-windows-msvc/release/CandyPlayer-Win7.exe --gui

# GPUI クライアントの起動・ビルド
cargo run -p candy-ui -- [メディアパス]
cargo build --release -p candy-ui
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
  - **Plan C Windows 7 SP1–11 統合クライアント（`crates/candy-win7`）**：`~8–9 MB` 単一バイナリで Win10/11 `D3D11 + DirectComposition`（10-bit HDR）と Win7 `OpenGL` を動的切替。全ポップオーバー/ドロワー/モーダル/設定/光学中央揃えショートカットバッジを GPUI 1:1 再現し、4 言語フルローカライズ＆PE リソース完備＆`verify_win7_pe.py` 厳格検査に合格。
  - **オーディオ・UX 磨き込み**：720 ms リニア光ガウス背景クロスフェード、FNV-1a カバーゼロフリッカーキャッシュ、ミニ音楽モード刷新、外部モニター切断対応ウィンドウ位置復元、Win7 共通 `--win7-compat` `libmpv-2.dll` CI レシピ。
  - **macOS `arm64` / `x86_64` スタンドアロン `.app`**：CoreText 描画、`vo=libmpv` `CAOpenGLLayer` + `VideoToolbox`、AppKit デュアルウィンドウ Retina 同期。
  - **下層ネットワーク基盤**：`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象と 256 MB リモート先読みエンジン。
- **今後の予定**：
  - Win7 / Win10 / Win11 実機検証完了後に Plan C 統合クライアントをメインリリースへ昇格。
  - LAN / NAS ブックマーク管理およびリモートディレクトリブラウザー UI。
  - macOS の Apple Developer 公証と `.dmg` ディスクイメージ配布。

## Candy シリーズと謝辞

CandyPlayer は他の Candy プロジェクトとアイコン造形および Mineral Cobalt カラーパレットを共有しています：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows ネイティブユーティリティ）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android 向け GitHub・アプリ更新トラッカー）、[CandyPack](https://github.com/JeffioZ/CandyPack)（軽量 Rust シリアライゼーションライブラリ）。

UI および再生コアは [libmpv](https://mpv.io/)、[egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit)、[GPUI](https://github.com/zed-industries/zed)、[OldWin](https://github.com/nicola-s/oldwin)（YY-Thunks & VC-LTL5）、および macOS 向け [media-kit](https://github.com/media-kit/media-kit) の `libmpv` ビルドを基盤としています。

## ライセンス

CandyPlayer のソースコードは [Apache-2.0](Cargo.toml) ライセンスの下で公開されています。プリビルドアーカイブに同梱されるサードパーティ製 `libmpv` 共有ライブラリには、それぞれの上流オープンソースライセンス（GPL / LGPL）が適用されます。
