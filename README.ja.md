<div align="center">

<h1>
  <img alt="CandyPlayer ロゴ" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Rust・GPUI 0.3・<code>libmpv</code> で構築された軽量なクロスプラットフォームローカルメディアプレーヤー。</strong></p>

<p>ゼロコピーのハードウェアデコード、正確な 10-bit HDR 出力、落ち着いたネイティブ GPU インターフェースを<br>Windows（x86_64）および macOS（Apple Silicon / Intel）向けに提供。展開するだけですぐに再生できます。</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="最新リリース" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI ステータス" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#ダウンロードとインストール"><img alt="対応プラットフォーム" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#ライセンス"><img alt="Apache-2.0 ライセンス" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="累計ダウンロード数" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Windows および macOS 向けをダウンロード" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <strong>日本語</strong> · <a href="README.ko.md">한국어</a></p>

</div>

> **動作環境：** 64-bit Windows 10 / 11（`x86_64`）または macOS 13 以降（Apple Silicon `arm64` / Intel `x86_64`）。  
> **リリース状況：** v0.1.0 は `libmpv` を同梱したスタンドアロンアーカイブとして配布しています。各リリースには `SHA256SUMS.txt` が含まれます。  
> **このプロジェクトについて：** CandyPlayer は、作者自身のローカル視聴・音楽再生の習慣に合わせて AI の支援を得ながら開発した個人プロジェクトです。ゼロコピーのハードウェアデコード、正確な 10-bit HDR 出力、軽量なネイティブ GPU インターフェースを一つのクロスプラットフォームプレーヤーにまとめています。機能範囲や既定動作は個人の好みを反映していますが、Apache-2.0 ライセンスで公開しており、試用・フィードバック・フォークを歓迎します。

## ダウンロードとインストール

[GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest) からお使いの環境向けのアーカイブをダウンロードして展開してください。必要な `libmpv` 共有ライブラリが同梱されているため、インストーラーや追加ランタイムは不要です。

| プラットフォーム | アーキテクチャ | パッケージ | 映像バックエンド・ハードウェアデコード |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `vo=gpu-next`（D3D11 Flip + `d3d11va` / 10-bit HDR パススルー） |
| **macOS 13+** | Apple Silicon（`M1`–`M4`） | `CandyPlayer-v*-macos-arm64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox`） |
| **macOS 13+** | Intel（`x86_64`） | `CandyPlayer-v*-macos-x86_64.zip` | `vo=libmpv`（`CAOpenGLLayer` + `VideoToolbox`） |

> [!NOTE]
> **macOS での初回起動について**：現在のビルドはローカルの Ad-hoc 署名（Apple 公証未取得）です。初回起動時に「開発元を検証できない」または「壊れている」と表示される場合は、展開後にターミナルで以下を 1 回実行してください。
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> または「システム設定 → プライバシーとセキュリティ」から「このまま開く」を選択してください。

## 主な機能

| 機能 | 詳細 |
| :--- | :--- |
| **HDR・カラー** | Windows で 10-bit HDR10 / Dolby Vision パススルーに対応。ディスプレイの色域・ピーク輝度に応じて HDR パススルーと SDR `bt.2446a` 動的トーンマッピングを自動切替し、Windows HDR デスクトップでの SDR Gamma 2.2 PQ 白浮き補正や HDR 時の約 140 nits OSD・字幕輝度抑制（`#D4DAE2`）を備えています。 |
| **ハードウェアデコード** | Windows では `d3d11va`、macOS では `VideoToolbox` を既定で有効にし、デコード失敗時は自動的にソフトウェアデコードへフォールバックします。 |
| **オーディオ処理** | `libmpv` ネイティブの `libswresample` マトリクスによるマルチチャンネル→ステレオ変換（センター音声 `+2.5 dB` 補正・クリップ防止正規化）、HDMI AVR/eARC 排他ビットストリームパススルー（非 AVR 機器ではロスレス PCM へ自動切替）、オーディオ専用ビュー、最大 500% の音量ブーストに対応。 |
| **シネマ UI** | `gpui 0.3` によるフレームレス GPU キャンバス（`Mineral Cobalt Cinema` テーマ）。Windows での `14px` 画面端スナップ（`Alt` キーで一時無効化）、3 段階のウィンドウスケーリング（ウィンドウに合わせる / 映像に合わせる `85%` 黒帯除去 / 幅固定黒帯除去）、ウィンドウ位置記憶、フルスクリーン時計を搭載。 |
| **再生ツール** | シークバーのホバーフレームプレビュー、右クリック A-B リピート、OP/ED スキップ、5 種類のボトムポップオーバー（再生速度 / 映像 / 音声 / 字幕 / ツール）、GIF キャプチャ、黒フレーム除外（`Y_avg > 18.0`）付きサムネイルシート書き出し、`Ctrl+G` / `Cmd+G` 時間指定ジャンプ、再生終了後アクション（終了 / スリープ / ロック / シャットダウン、15 秒カウントダウン付き）。 |
| **プレイリスト・検索** | サイドプレイリストドロワー（複数選択、ドラッグ並べ替え、ソート、視聴済み/未視聴フィルタ、同一フォルダ内の連番エピソード自動検出、SQLite WAL + FTS5 高速検索）とコンパクトなミニオーディオモードに対応。 |
| **字幕・歌詞** | `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` の文字コード自動修復、デュアル字幕表示、システムフォントを汚さない同階層 `Fonts/` サンドボックス読み込み、`LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 歌詞パースを内蔵。 |
| **多言語・キーマップ** | 4 言語 UI（`English`、`简体中文`、`繁體中文`、`日本語`）と 3 種類のキーマッププリセット（`PotPlayer`、`IINA`、`VLC`）を内蔵し、自由なキー変更と Backspace での解除に対応。 |

## データディレクトリとポータブルモード

CandyPlayer は起動時に実行ファイルと同じディレクトリに `data/` フォルダが存在するかを自動確認します。

- **ポータブルモード**：実行ファイルと同階層に `data/` がある場合、設定（`config.toml`、`keymaps.toml`、`engine.conf`）、データベース（`library.db`）、サムネイルキャッシュ（`cache/`）、ログはすべて `data/` 内に保存され、システムディレクトリには書き込みません。
- **通常モード**：
  - **Windows**：`%LOCALAPPDATA%\CandyPlayer\`
  - **macOS**：`~/Library/Application Support/CandyPlayer/`

通常運用時のディスクログ書き込みは既定で無効です（日常のディスク I/O ゼロ）。未処理の `panic` 発生時のみ `logs/crash.log` に記録し、トラブルシューティング時は「環境設定 → 詳細」からマスク済みデバッグログを動的に切り替えられます。

## アーキテクチャ

5 つのクレートからなる Cargo Workspace として構成し、厳密な単方向依存を維持しています。

```text
candy-ui（GPUI 0.3 ネイティブ GPU UI・インタラクション制御）
  ├──► candy-engine（libmpv 2.x 動的バインディング、macOS CAOpenGLLayer ブリッジ、スマート AV ポリシー、サムネイル・MediaInfo）
  ├──► candy-platform（Win32 HDR ホスト / macOS NSWindowBelow ホスト、ディスプレイ・GPU 検出、オーディオ出力・OS 統合）
  ├──► candy-network（SMB / NFS / WebDAV / DLNA ソース抽象、先読みポリシー、アップデータ状態機械）
  └──► candy-core（純 Rust ドメインモデル、SQLite WAL + FTS5、設定・キーマップ、字幕・歌詞・タグパーサー）
```

<details>
<summary>技術設計の詳細とディレクトリ構成</summary>

### レンダリングとランタイム設計

- **Windows 2 層ゼロコピー合成**：`candy-platform` が `WS_POPUP | WS_DISABLED` の下層 `video_hwnd` を作成し、`libmpv --wid`（`vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`）へ直接委ねることでハードウェアデコードと 10-bit PQ/HLG DirectFlip/MPO パススルーを維持します。上層の `ui_hwnd` は未改変の `gpui 0.3`（`WindowBackgroundAppearance::Transparent` 乗算済みアルファ）で描画し、`WM_WINDOWPOSCHANGED` で 1:1 追従します。
- **macOS デュアルウィンドウ OpenGL パイプライン**：`MacVideoHost` が透過 Metal GPUI ウィンドウの背面にフレームレスかつクリック透過の `NSWindowBelow` 子ウィンドウを配置し、`candy-engine` が公式 `vo=libmpv` Render API と独自 Objective-C `CAOpenGLLayer`（`macos_gl_layer.m`）でフレームスケジューリング、Retina `backingScaleFactor` 同期、`VideoToolbox` デコードを行います。テキスト描画には CoreText（`font-kit`）を使用します。
- **`libmpv` の動的ロード**：`candy-engine` は `libloading` 経由で「環境変数 `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 実行ファイル同階層 → ワークスペース `bin/` → システムライブラリパス」の順に `libmpv-2.dll` / `libmpv.2.dylib` を探索します。見つからない場合は `MockPlaybackEngine` へフォールバックし、純 Rust ユニットテストを単独実行できます。
- **ドメイン層の完全分離（`candy-core`）**：UI フレームワーク・FFI・OS API に一切依存せず、SQLite WAL（`PRAGMA quick_check` 破損自己修復付き）、FTS5 全文検索、200 MB ディスク LRU サムネイルキャッシュ、3 段階パラメータ永続化（グローバル / ファイル単位 / セッションリセット）を内蔵しています。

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
│   ├── libmpv/                 # カスタム軽量 GPL libmpv ビルドスクリプト・Smoke Test
│   └── macos/                  # Info.plist、media-kit/Homebrew libmpv 同梱・.app パッケージスクリプト
└── crates/
    ├── candy-core/             # ドメインモデル、SQLite ストレージ、字幕・歌詞・タグ・プレイリストパーサー
    ├── candy-engine/           # libmpv FFI、macOS CAOpenGLLayer ブリッジ、スマート AV ポリシー、MediaInfo
    ├── candy-platform/         # Windows / macOS ウィンドウホスト、ディスプレイ・音声・電源・認証・関連付け
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 抽象、先読み・アップデータ
    └── candy-ui/               # GPUI 0.3 デスクトップクライアント・ビュー
```

</details>

## ソースからのビルド

### 必要環境

- **OS**：Windows 10 / 11（64-bit）または macOS 13+（Apple Silicon / Intel、Xcode Command Line Tools 必須）
- **Rust**：1.85+（Rust Edition 2024 対応）
- **ランタイム `libmpv`**：
  - **Windows**：`libmpv-2.dll`（`.github/workflows/build-libmpv.yml` でビルドした軽量版、または `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake` 互換ビルド。詳細は [scripts/libmpv/README.md](scripts/libmpv/README.md) を参照）を `bin/libmpv-2.dll` または `CandyPlayer.exe` と同じディレクトリに配置します。
  - **macOS**：開発時は `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` で軽量 `libmpv.2.dylib` を取得して `CANDY_MPV_DLL` に指定するか、Homebrew の `mpv`（`/opt/homebrew/lib/libmpv.2.dylib`）を使用できます。

### 主なコマンド

```bash
# 静的解析（警告ゼロ基準）
cargo clippy --workspace --all-targets -- -D warnings

# ワークスペース全体のテスト実行
cargo test --workspace

# デスクトップクライアント起動（ローカルファイルまたはフォルダを指定可能）
cargo run -p candy-ui -- [メディアパス]

# リリースバイナリのビルド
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

- **v0.1.0（現行リリース）**：
  - Windows `x86_64` ポータブル版（デュアルウィンドウ 10-bit HDR 合成、`d3d11va`、ファイル関連付け、フル GPUI インターフェース）。
  - macOS `arm64` / `x86_64` スタンドアロン `.app`（CoreText 描画、`vo=libmpv` `CAOpenGLLayer` + `VideoToolbox`、AppKit デュアルウィンドウ Retina 同期、CI OpenGL デコードスモークテスト）。
  - 下層ネットワークプロトコル基盤（`WebDAV` / `SMB` / `DLNA` / `NFS` 抽象と 256 MB リモート先読みエンジン）。
- **今後の予定**：
  - LAN / NAS ブックマーク管理およびリモートディレクトリブラウザー UI。
  - macOS の Apple Developer 公証と `.dmg` ディスクイメージ配布。
  - 署名付きオンライン更新マニフェストの統合。

## Candy シリーズと謝辞

CandyPlayer は他の Candy プロジェクトとアイコン造形および Mineral Cobalt カラーパレットを共有しています：[CandyKit](https://github.com/JeffioZ/CandyKit)（Windows ネイティブユーティリティ）、[CandyTick](https://github.com/JeffioZ/CandyTick)（Android 向け GitHub・アプリ更新トラッカー）、[CandyPack](https://github.com/JeffioZ/CandyPack)（軽量 Rust シリアライゼーションライブラリ）。

UI および再生コアは [GPUI](https://github.com/zed-industries/zed)、[libmpv](https://mpv.io/)、および macOS 向け [media-kit](https://github.com/media-kit/media-kit) の `libmpv` ビルドを基盤としています。

## ライセンス

CandyPlayer のソースコードは [Apache-2.0](Cargo.toml) ライセンスの下で公開されています。プリビルドアーカイブに同梱されるサードパーティ製 `libmpv` 共有ライブラリには、それぞれの上流オープンソースライセンス（GPL / LGPL）が適用されます。
