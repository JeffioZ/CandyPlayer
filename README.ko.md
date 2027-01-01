<div align="center">

<h1>
  <img alt="CandyPlayer 로고" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Rust와 <code>libmpv</code>로 제작한 가벼운 크로스 플랫폼 로컬 미디어 플레이어 — 통합 아키텍처로 Windows 7 SP1–11 및 macOS 13+ 지원.</strong></p>

<p>제로 카피 하드웨어 디코딩, 정확한 10-bit HDR / 16-bit Metal EDR 출력, 절제된 네이티브 GPU 인터페이스를<br>Windows 7 SP1–11(x86_64)과 macOS 13+(Apple Silicon / Intel)에서 압축 해제만으로 바로 사용할 수 있습니다.</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="최신 릴리스" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI 상태" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#다운로드-및-설치"><img alt="지원 플랫폼" src="https://img.shields.io/badge/platform-Windows%207%E2%80%9311%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#라이선스"><img alt="Apache-2.0 라이선스" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="누적 다운로드" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Windows 및 macOS용 다운로드" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <strong>한국어</strong></p>

</div>

> **시스템 요구 사항:** 64비트 Windows 7 SP1 – 11(`x86_64`) 또는 macOS 13 이상(Apple Silicon `arm64` / Intel `x86_64`).  
> **릴리스 상태:** v0.2.0은 단일 크로스 플랫폼 렌더링 아키텍처로 통합되어 `libmpv` 내장 독립 아카이브를 제공합니다(Windows는 약 `8–9 MB` 단일 `CandyPlayer.exe`로 Win7 SP1–11 지원, macOS는 네이티브 Metal EDR `.app`). 모든 릴리스에 `SHA256SUMS.txt`가 포함됩니다.  
> **프로젝트 소개:** CandyPlayer는 작성자 개인의 로컬 영상·음악 감상 습관에 맞춰 AI의 도움을 받아 개발한 개인 프로젝트입니다. 제로 카피 하드웨어 디코딩, 정확한 10-bit HDR / Metal EDR 출력, 가벼운 네이티브 GPU 인터페이스를 하나의 크로스 플랫폼 플레이어에 담았습니다. 기능 구성과 기본 동작은 개인 취향을 반영하고 있으며 Apache-2.0 라이선스로 공개합니다. 사용, 피드백, 포크 모두 환영합니다.

## 다운로드 및 설치

[GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)(또는 최신 GitHub Actions CI 아티팩트)에서 사용 중인 플랫폼용 압축 파일을 받아 압축을 풀어 실행하세요. 별도 설치 프로그램이나 VC++ 런타임이 필요하지 않습니다.

| 플랫폼 | 아키텍처 | 패키지 | 비디오 백엔드 및 하드웨어 디코딩 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | 네이티브 `D3D11 + DirectComposition` UI + `vo=gpu-next`(D3D11 Flip + `d3d11va` / 10-bit HDR10 & Dolby Vision 패스스루) |
| **Windows 7 SP1 / 8 / 8.1** | `x86_64` | *(동일한 단일 `CandyPlayer.exe`)* | 단일 창 `OpenGL`(3.3 → 2.1) + `vo=libmpv` OpenGL Render API로 자동 폴백 |
| **macOS 13+** | Apple Silicon(`M1`–`M4`) | `CandyPlayer-v*-macos-arm64.zip` | 단일 창 네이티브 `Metal`(`CAMetalLayer` `RGBA16Float` 1600-nit EDR) + 제로 카피 `IOSurface` + `vo=libmpv`(`VideoToolbox`) |
| **macOS 13+** | Intel(`x86_64`) | `CandyPlayer-v*-macos-x86_64.zip` | 단일 창 네이티브 `Metal`(`CAMetalLayer` `RGBA16Float` EDR) + 제로 카피 `IOSurface` + `vo=libmpv`(`VideoToolbox`, OpenGL Core 폴백) |

> [!NOTE]
> **macOS 최초 실행 안내:** 현재 빌드는 로컬 Ad-hoc 서명(Apple 공증 미적용)을 사용합니다. 처음 열 때 "개발자를 확인할 수 없음" 또는 "손상됨" 경고가 표시되면 압축 해제 후 터미널에서 한 번 실행하세요.
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 또는 **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 선택하면 됩니다.

## 주요 기능

| 기능 | 설명 |
| :--- | :--- |
| **HDR / EDR 및 색상** | Windows 10/11에서 10-bit HDR10 / Dolby Vision 패스스루를 지원하며, macOS 13+에서는 16-bit 부동소수점 **Metal EDR(`ExtendedLinearDisplayP3`, XDR 최대 1600 nits)**과 하드웨어 ST.2084 PQ EOTF를 네이티브로 구현했습니다. 디스플레이 색역과 최대 밝기에 따라 HDR/EDR 패스스루와 SDR `bt.2446a` 동적 톤 매핑을 자동 전환하며, Windows HDR 데스크톱의 SDR Gamma 2.2 PQ 물 빠짐 보정 및 HDR 모드 약 120–140 nits OSD·자막 휘도 억제(`#D4DAE2`)를 제공합니다. |
| **OS 맞춤형 네이티브 GPU 백엔드** | 통합 `crates/candy-ui` 클라이언트가 운영체제별로 최적의 GPU 파이프라인을 자동 선택합니다: Win10/11은 `D3D11 + DirectComposition`, Win7 SP1/8 또는 구형 드라이버는 `OpenGL` 자동 폴백(`.d3d11_probe` 가드 포함), macOS 13+ `arm64`/`x86_64`는 단일 창 네이티브 `Metal` + 제로 카피 `IOSurface`(`.metal_probe` 가드 포함). `CANDY_RENDERER=auto\|d3d11\|metal\|opengl`로 수동 지정 가능합니다. |
| **하드웨어 디코딩** | Windows에서는 `d3d11va`, macOS에서는 `VideoToolbox`를 기본 활성화하며 디코딩 오류 시 자동으로 소프트웨어 디코딩으로 폴백합니다. |
| **오디오 파이프라인 & 스테이지** | `libmpv` 네이티브 `libswresample` 매트릭스 다운믹스(`+2.5 dB` 센터 보컬 보정 및 클리핑 방지 정규화), HDMI AVR/eARC 독점 비트스트림 패스스루, 최대 500% 볼륨 부스트, **720 ms 리니어 광 4-Cloud 가우시안 배경 크로스페이드** 및 FNV-1a 제로 디코드 앨범 커버 캐시, 미니 음악 모드(`Ctrl+M` / `⌘M`). |
| **시네마 인터페이스** | 테두리 없는 네이티브 GPU 캔버스(`Mineral Cobalt Cinema` 테마). macOS 투명 타이틀바 신호등과 Windows 커스텀 캡션 버튼을 네이티브로 지원하며, 외부 모니터 분리 시에도 안전한 창 위치 클램프 복원, 0-FPS 유휴 절전, 광학 중앙 정렬 단축키 배지, 3종 컨텍스트 메뉴(캔버스 / 목록 / 타임라인), 전체 화면 실시간 시계 및 배터리 배지를 제공합니다. |
| **재생 도구** | 타임라인 호버 타임코드 미리보기, 우클릭 A-B 구간 반복, 오프닝/엔딩 자동 건너뛰기, 취침 타이머, 하단 6종 팝오버(배속 / 화면·색상 / 오디오 / 자막 / 가사 / 도구), `ffmpeg` 2패스 GIF 캡처 및 검은 프레임 제외(`Y_avg > 18.0`) 스토리보드, `Ctrl+G` / `⌘G` 시간 이동, `Ctrl+K` / `⌘K` 빠른 검색. |
| **재생목록 및 검색** | `340px` 측면 재생목록 서랍(목록 / 최근 / 동적 챕터)에 접이식 검색, 다중 선택 일괄 작업 바, 자연 회차 정렬, 폴더 하위 디렉터리 가져오기 대화상자, `Ctrl+Z` / `⌘Z` 삭제 실행 취소, SQLite WAL + FTS5 즉시 검색을 제공합니다. |
| **자막 및 가사** | `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` 인코딩 자동 복구, 이중 자막 렌더링, 시스템 글꼴을 건드리지 않는 동급 `Fonts/` 샌드박스 로딩, `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 가사 파서를 내장했습니다. |
| **다국어 및 단축키** | 4개 UI 언어(`English`, `简体中文`, `繁體中文`, `日本語`) 완전 현지화, 3종 단축키 프리셋(`PotPlayer`, `IINA`, `VLC`) + 대화형 키 녹화, 94개 미디어 확장자 파일 연결 관리를 지원합니다. |

## 데이터 디렉터리 및 포터블 모드

CandyPlayer는 시작 시 실행 파일과 같은 디렉터리에 `data/` 폴더가 있는지 자동으로 확인합니다.

- **포터블 모드:** 실행 파일 옆에 `data/` 폴더가 있으면 설정(`config.toml`, 구버전 `settings.toml` 자동 마이그레이션, `keymaps.toml`, `engine.conf`), 데이터베이스(`library.db`, `library.sqlite` 자동 마이그레이션), 썸네일 캐시(`cache/`), 로그가 모두 `data/` 안에 저장되며 시스템 디렉터리에 기록하지 않습니다.
- **일반 모드:**
  - **Windows:** `%LOCALAPPDATA%\CandyPlayer\`
  - **macOS:** `~/Library/Application Support/CandyPlayer/`

평상시 디스크 로그는 기본 비활성화되어 있습니다(일상 디스크 I/O 없음). 처리되지 않은 `panic` 발생 시에만 `logs/crash.log`에 기록하며, 문제 진단 시 **Preferences → Advanced**에서 민감 정보가 제거된 디버그 로그를 즉시 켜고 끌 수 있습니다.

## 아키텍처

5개의 크레이트가 엄격한 단방향 의존성과 **서드파티 라이브러리 무수정** 원칙으로 계층화되어 있습니다.

```text
candy-ui (크로스 플랫폼 통합 클라이언트: winit 0.30 + egui 0.38, D3D11+DComp / Metal EDR / OpenGL)
  ├──► candy-engine   (libmpv 2.x 동적 바인딩, OpenGL/IOSurface Render API, 스마트 AV 및 HDR/EDR 정책)
  ├──► candy-platform (Win7 호환 동적 Win32 API, DualLayerHdrHost, macOS 단일 창 AppKit/EDR 호스트)
  ├──► candy-network  (SMB / NFS / WebDAV / DLNA 소스 추상화, 프리로드 정책, 업데이터 상태 머신)
  └──► candy-core     (순수 Rust 도메인 모델, SQLite WAL + FTS5, 설정·단축키, 자막·가사·태그 파서)
```

<details>
<summary>엔지니어링 설계 및 디렉터리 구조</summary>

### 렌더링 및 런타임 구현

- **Windows 적응형 듀얼 백엔드(`D3D11 + DirectComposition` / `OpenGL`):** `eframe` 없이 `winit 0.30` + `egui 0.38`로 직접 구축했습니다. Win10/11에서는 빌드 시 사전 컴파일된 DXBC 셰이더로 네이티브 `D3D11 + DirectComposition` 렌더러(디바이스 유실 시 텍스처 자동 복원 지원)를 구동해 10-bit HDR `video_hwnd` 위에 투명 HUD를 합성하고, Win7 SP1·Win8/8.1·구형 GPU에서는 `glutin + egui_glow` OpenGL + `vo=libmpv`로 자동 전환합니다. 모든 Win8+/Win10+ API는 런타임 동적 로딩을 사용하며 `x86_64-win7-windows-msvc` + `OldWin`(YY-Thunks + VC-LTL5) 및 CI의 `scripts/windows/verify_win7_pe.py --gui` 검증으로 Win7 SP1 정적 임포트 호환성을 100% 보장합니다.
- **macOS 단일 창 네이티브 Metal EDR 파이프라인(`macos_metal_bridge.m`):** 메인 창의 `NSView`에 네이티브 `CAMetalLayer`(`MTLPixelFormatRGBA16Float` + `kCGColorSpaceExtendedLinearDisplayP3` + `wantsExtendedDynamicRangeContent = YES`)를 직접 부착합니다. 무수정 표준 `libmpv`(`vo=libmpv` + `VideoToolbox`)가 제로 카피 `GL_RGBA16F` `IOSurface` 텍스처(Apple Silicon UMA는 `MTLStorageModeShared`, Intel 외장 GPU는 `MTLStorageModeManaged`)로 렌더링하고, 단일 Metal 패스에서 ST.2084 PQ EOTF → Extended Linear Display P3 변환과 컬러 매니지드 UI 합성을 수행하며 필요 시 OpenGL Core(`4.1 → 3.2`)로 자동 폴백합니다.
- **런타임 `libmpv` 동적 로딩:** `candy-engine`은 `libloading`으로 `CANDY_MPV_DLL` → macOS `Contents/Frameworks/` → 실행 파일 디렉터리 → 워크스페이스 `bin/` → 시스템 경로 순으로 탐색하며, 미설치 시 `MockPlaybackEngine`으로 안전하게 폴백합니다.
- **순수 도메인 계층 격리(`candy-core`):** UI 프레임워크, FFI, OS API에 의존하지 않으며 `PRAGMA quick_check` 복구를 포함한 SQLite WAL, FTS5 검색, 200 MB 디스크 LRU 썸네일 캐시를 내장했습니다.

### 디렉터리 구조

```text
CandyPlayer/
├── Cargo.toml                  # 통합 Workspace 루트 설정 (Rust 2024, resolver = "3")
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja 언어 번들
│   ├── icons/                  # 앱 및 5종 문서 벡터 아이콘 (Windows/macOS 공용)
│   └── themes/                 # Mineral Cobalt Cinema 테마 토큰
├── bin/                        # 로컬 개발용 libmpv 배치 디렉터리 (.gitignore 포함)
├── scripts/
│   ├── libmpv/                 # Win7–11 공용 경량 GPL libmpv 빌드 스크립트 및 Smoke Test
│   ├── windows/                # Win7 PE 정적 임포트·리소스 감사 도구 (verify_win7_pe.py)
│   └── macos/                  # Info.plist, media-kit/Homebrew libmpv 번들링 및 .app 패키징
└── crates/
    ├── candy-core/             # 도메인 모델, SQLite 저장소, 자막·가사·태그·재생목록 파서
    ├── candy-engine/           # libmpv FFI, OpenGL/IOSurface Render API, 스마트 AV·HDR/EDR 정책
    ├── candy-platform/         # Win7 호환 Windows / macOS 단일 창 호스트, 디스플레이/EDR/오디오/전원/파일 연결
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 추상화, 프리로드 및 업데이터
    └── candy-ui/               # 크로스 플랫폼 통합 클라이언트 (D3D11+DComp / Metal EDR / OpenGL)
```

</details>

## 소스에서 빌드

### 사전 요구 사항

- **OS:** Windows 7 SP1 – 11(64비트) 또는 macOS 13+(Apple Silicon / Intel, Xcode Command Line Tools 필요)
- **Rust:** 1.85+(Rust Edition 2024 지원); Windows에서 `x86_64-win7-windows-msvc`(`-Zbuild-std`) 빌드 시 nightly 및 `rust-src` 필요
- **런타임 `libmpv`:**
  - **Windows:** `.github/workflows/build-libmpv.yml`(`win7_compat=true`로 `d3d11+gl+msvcrt` 공용 빌드 가능) 또는 `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake` 호환 `libmpv-2.dll`(자세한 내용은 [scripts/libmpv/README.md](scripts/libmpv/README.md) 참조)을 `bin/libmpv-2.dll` 또는 실행 파일 옆에 배치합니다.
  - **macOS:** `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"` 또는 Homebrew의 `mpv`(`/opt/homebrew/lib/libmpv.2.dylib`)를 사용할 수 있습니다.

### 자주 쓰는 명령

```bash
# 통합 워크스페이스 정적 검사 및 테스트 (경고 0개 기준)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 로컬 실행
cargo run -p candy-ui -- [미디어 경로]

# Windows 7 SP1–11 통합 릴리스 빌드 (Windows + nightly + rust-src)
cargo build --release --target x86_64-win7-windows-msvc \
  -Zbuild-std=std,panic_abort -p candy-ui --bin CandyPlayer

# PE 서브시스템, 내장 아이콘/매니페스트/버전 리소스 및 Win7 SP1 정적 임포트 감사
python scripts/windows/verify_win7_pe.py \
  target/x86_64-win7-windows-msvc/release/CandyPlayer.exe --gui
```

<details>
<summary>macOS 로컬 <code>.app</code> 번들 패키징</summary>

```bash
cargo build --release -p candy-ui
cargo build -p candy-ui --example render_iconset
bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-bundle "$(uname -m)"
RENDER_ICONSET_BIN=target/debug/examples/render_iconset \
  bash scripts/macos/package_app.sh target/release/CandyPlayer.app target/libmpv-bundle target/release/CandyPlayer
```

</details>

## 현재 상태 및 로드맵

- **v0.2.0 (현재):**
  - **크로스 플랫폼 통합 클라이언트(`crates/candy-ui`):** Windows 7 SP1–11을 약 `8–9 MB` 단일 `CandyPlayer.exe`로 통합(Win10/11 `D3D11 + DirectComposition` 10-bit HDR, Win7/8 `OpenGL` 자동 폴백, `verify_win7_pe.py` 엄격 CI 게이트), macOS 13+(`arm64` / `x86_64`)는 단일 창 네이티브 Metal 16-bit EDR + 제로 카피 `IOSurface` + `VideoToolbox`로 업그레이드.
  - **오디오·UX 개선:** 720 ms 리니어 광 가우시안 배경 크로스페이드, FNV-1a 앨범 커버 무깜빡임 캐시, 미니 음악 모드 개편, 외부 모니터 분리 안전 창 복원, 4개 언어 완전 현지화, Win7 공용 `--win7-compat` `libmpv-2.dll` CI 레시피.
  - **하위 네트워크 프로토콜 계층:** `WebDAV` / `SMB` / `DLNA` / `NFS` 추상화 및 256 MB 원격 프리로드 엔진.
- **향후 계획:**
  - LAN / NAS 북마크 관리 및 원격 디렉터리 브라우저 UI.
  - macOS Apple Developer 공증 및 `.dmg` 이미지 배포.

## Candy 시리즈 및 감사의 말

CandyPlayer는 다른 Candy 프로젝트와 아이콘 조형 및 Mineral Cobalt 색상 팔레트를 공유합니다: [CandyKit](https://github.com/JeffioZ/CandyKit)(Windows 네이티브 유틸리티), [CandyTick](https://github.com/JeffioZ/CandyTick)(Android GitHub·앱 업데이트 트래커), [CandyPack](https://github.com/JeffioZ/CandyPack)(경량 Rust 직렬화 라이브러리).

UI 및 재생 코어는 [libmpv](https://mpv.io/), [egui](https://github.com/emilk/egui) + [winit](https://github.com/rust-windowing/winit), [OldWin](https://github.com/nicola-s/oldwin)(YY-Thunks & VC-LTL5), 그리고 macOS용 [media-kit](https://github.com/media-kit/media-kit)의 `libmpv` 빌드를 기반으로 합니다.

## 라이선스

CandyPlayer 소스 코드는 [Apache-2.0](Cargo.toml) 라이선스로 배포됩니다. 프리빌드 아카이브에 포함된 서드파티 `libmpv` 공유 라이브러리는 각 업스트림 오픈소스 라이선스(GPL / LGPL)를 따릅니다.
