<div align="center">

<h1>
  <img alt="CandyPlayer 로고" src="assets/icons/logo-dark.svg" width="80" height="80">
  <br>
  CandyPlayer
</h1>

<p><strong>Rust, GPUI 0.3, <code>libmpv</code>로 제작한 가벼운 크로스 플랫폼 로컬 미디어 플레이어.</strong></p>

<p>제로 카피 하드웨어 디코딩, 정확한 10-bit HDR 출력, 절제된 네이티브 GPU 인터페이스를<br>Windows(x86_64)와 macOS(Apple Silicon / Intel)에서 압축 해제만으로 바로 사용할 수 있습니다.</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="최신 릴리스" src="https://img.shields.io/github/v/release/JeffioZ/CandyPlayer?display_name=tag&amp;sort=semver&amp;style=flat&amp;color=2658D6"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/actions/workflows/ci.yml"><img alt="CI 상태" src="https://img.shields.io/github/actions/workflow/status/JeffioZ/CandyPlayer/ci.yml?branch=main&amp;style=flat&amp;logo=github&amp;label=CI"></a>
  <a href="#다운로드-및-설치"><img alt="지원 플랫폼" src="https://img.shields.io/badge/platform-Windows%2010%2F11%20%7C%20macOS%2013%2B-2658D6?style=flat"></a>
  <a href="#라이선스"><img alt="Apache-2.0 라이선스" src="https://img.shields.io/badge/license-Apache--2.0-3C6284?style=flat"></a>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases"><img alt="누적 다운로드" src="https://img.shields.io/github/downloads/JeffioZ/CandyPlayer/total?style=flat&amp;label=downloads&amp;color=0F9D7A"></a>
</p>

<p>
  <a href="https://github.com/JeffioZ/CandyPlayer/releases/latest"><img alt="Windows 및 macOS용 다운로드" src="https://img.shields.io/badge/Download-Windows%20%7C%20macOS-2658D6?style=flat&amp;logo=github&amp;logoColor=white"></a>
</p>

<p><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.zh-TW.md">繁體中文</a> · <a href="README.ja.md">日本語</a> · <strong>한국어</strong></p>

</div>

> **시스템 요구 사항:** 64비트 Windows 10 / 11(`x86_64`) 또는 macOS 13 이상(Apple Silicon `arm64` / Intel `x86_64`).  
> **릴리스 상태:** v0.1.0은 `libmpv`가 내장된 독립 아카이브로 배포되며, 모든 릴리스에 `SHA256SUMS.txt`가 포함됩니다.  
> **프로젝트 소개:** CandyPlayer는 작성자 개인의 로컬 영상·음악 감상 습관에 맞춰 AI의 도움을 받아 개발한 개인 프로젝트입니다. 제로 카피 하드웨어 디코딩, 정확한 10-bit HDR 출력, 가벼운 네이티브 GPU 인터페이스를 하나의 크로스 플랫폼 플레이어에 담았습니다. 기능 구성과 기본 동작은 개인 취향을 반영하고 있으며 Apache-2.0 라이선스로 공개합니다. 사용, 피드백, 포크 모두 환영합니다.

## 다운로드 및 설치

[GitHub Releases](https://github.com/JeffioZ/CandyPlayer/releases/latest)에서 사용 중인 플랫폼용 압축 파일을 받아 압축을 풀어 실행하세요. 실행에 필요한 `libmpv` 공유 라이브러리가 포함되어 있어 별도 설치 프로그램이나 런타임이 필요하지 않습니다.

| 플랫폼 | 아키텍처 | 패키지 | 비디오 백엔드 및 하드웨어 디코딩 |
| :--- | :--- | :--- | :--- |
| **Windows 10 / 11** | `x86_64` | `CandyPlayer-v*-windows-x86_64.zip` | `vo=gpu-next`(D3D11 Flip + `d3d11va` / 10-bit HDR 패스스루) |
| **macOS 13+** | Apple Silicon(`M1`–`M4`) | `CandyPlayer-v*-macos-arm64.zip` | `vo=libmpv`(`CAOpenGLLayer` + `VideoToolbox`) |
| **macOS 13+** | Intel(`x86_64`) | `CandyPlayer-v*-macos-x86_64.zip` | `vo=libmpv`(`CAOpenGLLayer` + `VideoToolbox`) |

> [!NOTE]
> **macOS 최초 실행 안내:** 현재 빌드는 로컬 Ad-hoc 서명(Apple 공증 미적용)을 사용합니다. 처음 열 때 "개발자를 확인할 수 없음" 또는 "손상됨" 경고가 표시되면 압축 해제 후 터미널에서 한 번 실행하세요.
> ```bash
> xattr -cr /path/to/CandyPlayer.app
> ```
> 또는 **시스템 설정 → 개인정보 보호 및 보안**에서 **그래도 열기**를 선택하면 됩니다.

## 주요 기능

| 기능 | 설명 |
| :--- | :--- |
| **HDR 및 색상** | Windows에서 10-bit HDR10 / Dolby Vision 패스스루를 지원합니다. 디스플레이 색역과 최대 밝기에 따라 HDR 패스스루와 SDR `bt.2446a` 동적 톤 매핑을 자동 전환하며, Windows HDR 데스크톱의 SDR Gamma 2.2 PQ 물 빠짐 보정 및 HDR 모드 약 140 nits OSD·자막 휘도 억제(`#D4DAE2`)를 제공합니다. |
| **하드웨어 디코딩** | Windows에서는 `d3d11va`, macOS에서는 `VideoToolbox`를 기본 활성화하며 디코딩 오류 시 자동으로 소프트웨어 디코딩으로 폴백합니다. |
| **오디오 파이프라인** | `libmpv` 네이티브 `libswresample` 매트릭스로 다채널→스테레오 다운믹스 시 센터 보컬 `+2.5 dB` 보정 및 클리핑 방지 정규화를 수행합니다. HDMI AVR/eARC 독점 비트스트림 패스스루(비 AVR 장치에서는 무손실 PCM 자동 전환), 독립 오디오 뷰, 최대 500% 볼륨 부스트를 지원합니다. |
| **시네마 인터페이스** | `gpui 0.3` 기반 테두리 없는 네이티브 GPU 캔버스(`Mineral Cobalt Cinema` 테마). Windows `14px` 화면 가장자리 자석 스냅(`Alt` 키로 임시 해제), 3단계 창 크기 조절(창에 맞춤 / 영상에 맞춤 `85%` 레터박스 제거 / 고정 폭 레터박스 제거), 창 위치 기억, 전체 화면 시계를 제공합니다. |
| **재생 도구** | 타임라인 호버 프레임 미리보기, 우클릭 A-B 구간 반복 및 오프닝/엔딩 건너뛰기, 하단 5종 팝오버(배속 / 화면 / 오디오 / 자막 / 도구), GIF 캡처, 검은 프레임 제외(`Y_avg > 18.0`) 스토리보드 내보내기, `Ctrl+G` / `Cmd+G` 시간 이동, 재생 완료 후 동작(종료 / 절전 / 잠금 / 시스템 종료, 15초 카운트다운 포함). |
| **재생목록 및 검색** | 측면 재생목록 서랍(다중 선택, 드래그 정렬, 정렬, 시청/미시청 필터, 같은 폴더 내 연속 에피소드 자동 매칭, SQLite WAL + FTS5 즉시 검색)과 컴팩트 미니 오디오 모드를 지원합니다. |
| **자막 및 가사** | `UTF-8` / `GB18030` / `Big5` / `Shift-JIS` 인코딩 자동 복구, 이중 자막 렌더링, 시스템 글꼴을 건드리지 않는 동급 `Fonts/` 샌드박스 로딩, `LRC` / `ELRC` / `TTML` / `YRC` / `QRC` / `SRT` / `VTT` / `ASS` 가사 파서를 내장했습니다. |
| **다국어 및 단축키** | 4개 UI 언어(`English`, `简体中文`, `繁體中文`, `日本語`)와 3종 단축키 프리셋(`PotPlayer`, `IINA`, `VLC`)을 내장하며 자유로운 키 변경 및 Backspace 해제를 지원합니다. |

## 데이터 디렉터리 및 포터블 모드

CandyPlayer는 시작 시 실행 파일과 같은 디렉터리에 `data/` 폴더가 있는지 자동으로 확인합니다.

- **포터블 모드:** 실행 파일 옆에 `data/` 폴더가 있으면 설정(`config.toml`, `keymaps.toml`, `engine.conf`), 데이터베이스(`library.db`), 썸네일 캐시(`cache/`), 로그가 모두 `data/` 안에 저장되며 시스템 디렉터리에 기록하지 않습니다.
- **일반 모드:**
  - **Windows:** `%LOCALAPPDATA%\CandyPlayer\`
  - **macOS:** `~/Library/Application Support/CandyPlayer/`

평상시 디스크 로그는 기본 비활성화되어 있습니다(일상 디스크 I/O 없음). 처리되지 않은 `panic` 발생 시에만 `logs/crash.log`에 기록하며, 문제 진단 시 **Preferences → Advanced**에서 민감 정보가 제거된 디버그 로그를 즉시 켜고 끌 수 있습니다.

## 아키텍처

5개 크레이트로 구성된 Cargo Workspace 구조이며 엄격한 단방향 의존성을 유지합니다.

```text
candy-ui (GPUI 0.3 네이티브 GPU UI 및 인터랙션 오케스트레이션)
  ├──► candy-engine (libmpv 2.x 동적 바인딩, macOS CAOpenGLLayer 브리지, 스마트 AV 정책, 스토리보드, MediaInfo)
  ├──► candy-platform (Win32 HDR 호스트 / macOS NSWindowBelow 호스트, 디스플레이·GPU 프로브, 오디오 엔드포인트 및 OS 통합)
  ├──► candy-network (SMB / NFS / WebDAV / DLNA 소스 추상화, 프리로드 정책, 업데이터 상태 머신)
  └──► candy-core (순수 Rust 도메인 모델, SQLite WAL + FTS5, 설정·단축키, 자막·가사·태그 파서)
```

<details>
<summary>엔지니어링 설계 및 디렉터리 구조</summary>

### 렌더링 및 런타임 구현

- **Windows 2계층 제로 카피 합성:** `candy-platform`이 `WS_POPUP | WS_DISABLED` 하단 `video_hwnd`를 생성해 `libmpv --wid`(`vo=gpu-next` + `gpu-api=d3d11` + `d3d11-flip=yes`)에 직접 위임함으로써 하드웨어 디코딩과 10-bit PQ/HLG DirectFlip/MPO 패스스루를 유지합니다. 상단 `ui_hwnd`는 원본 그대로의 `gpui 0.3`(`WindowBackgroundAppearance::Transparent` 프리멀티플라이드 알파)으로 렌더링하며 `WM_WINDOWPOSCHANGED`에서 1:1로 동기화합니다.
- **macOS 듀얼 윈도우 OpenGL 파이프라인:** `MacVideoHost`가 투명 Metal GPUI 창 아래에 테두리 없는 클릭 통과 `NSWindowBelow` 자식 창을 부착하고, `candy-engine`이 공식 `vo=libmpv` Render API와 자체 Objective-C `CAOpenGLLayer`(`macos_gl_layer.m`)로 프레임 스케줄링, Retina `backingScaleFactor` 동기화, `VideoToolbox` 디코딩을 수행합니다. 텍스트 렌더링은 CoreText(`font-kit`)를 사용합니다.
- **런타임 `libmpv` 동적 로딩:** `candy-engine`은 `libloading`으로 `CANDY_MPV_DLL` 환경 변수 → macOS `Contents/Frameworks/` → 실행 파일 디렉터리 → 워크스페이스 `bin/` → 시스템 라이브러리 경로 순으로 `libmpv-2.dll` / `libmpv.2.dylib`를 탐색합니다. 라이브러리가 없으면 `MockPlaybackEngine`으로 폴백하여 순수 Rust 단위 테스트를 단독 실행할 수 있습니다.
- **순수 도메인 계층 격리(`candy-core`):** UI 프레임워크, FFI, OS API에 의존하지 않으며 `PRAGMA quick_check` 손상 복구를 포함한 SQLite WAL 저장소, FTS5 검색, 200 MB 디스크 LRU 썸네일 캐시, 3단계 파라미터 영속화(전역 / 파일별 / 세션 초기화)를 내장했습니다.

### 디렉터리 구조

```text
CandyPlayer/
├── Cargo.toml                  # Workspace 루트 설정 (Rust 2024, resolver = "3")
├── assets/
│   ├── i18n/                   # en / zh-CN / zh-TW / ja 언어 번들
│   ├── icons/                  # 앱 및 5종 문서 벡터 아이콘 (Windows/macOS 공용)
│   └── themes/                 # Mineral Cobalt Cinema 테마 토큰
├── bin/                        # 로컬 개발용 libmpv 배치 디렉터리 (.gitignore 포함)
├── scripts/
│   ├── libmpv/                 # 커스텀 경량 GPL libmpv 빌드 스크립트 및 Smoke Test
│   └── macos/                  # Info.plist, media-kit/Homebrew libmpv 번들링 및 .app 패키징
└── crates/
    ├── candy-core/             # 도메인 모델, SQLite 저장소, 자막·가사·태그·재생목록 파서
    ├── candy-engine/           # libmpv FFI, macOS CAOpenGLLayer 브리지, 스마트 AV 정책, MediaInfo
    ├── candy-platform/         # Windows / macOS 창 호스트, 디스플레이·오디오·전원·키체인·파일 연결
    ├── candy-network/          # WebDAV / SMB / DLNA / NFS 추상화, 프리로드 및 업데이터
    └── candy-ui/               # GPUI 0.3 데스크톱 클라이언트 및 뷰 컴포넌트
```

</details>

## 소스에서 빌드

### 사전 요구 사항

- **OS:** Windows 10 / 11(64비트) 또는 macOS 13+(Apple Silicon / Intel, Xcode Command Line Tools 필요)
- **Rust:** 1.85+(Rust Edition 2024 지원)
- **런타임 `libmpv`:**
  - **Windows:** `libmpv-2.dll`(`.github/workflows/build-libmpv.yml` 경량 빌드 또는 `zhongfly/mpv-winbuild` / `shinchiro/mpv-winbuild-cmake` 호환 빌드, 자세한 내용은 [scripts/libmpv/README.md](scripts/libmpv/README.md) 참조)을 `bin/libmpv-2.dll` 또는 `CandyPlayer.exe` 옆에 배치합니다.
  - **macOS:** 개발 시 `bash scripts/macos/bundle_mediakit_libmpv.sh target/libmpv-macos "$(uname -m)"`로 경량 `libmpv.2.dylib`를 내려받아 `CANDY_MPV_DLL`로 지정하거나 Homebrew의 `mpv`(`/opt/homebrew/lib/libmpv.2.dylib`)를 사용할 수 있습니다.

### 자주 쓰는 명령

```bash
# 정적 검사 (경고 0개 기준)
cargo clippy --workspace --all-targets -- -D warnings

# 전체 워크스페이스 테스트 실행
cargo test --workspace

# 데스크톱 클라이언트 실행 (로컬 파일 또는 폴더 경로 전달 가능)
cargo run -p candy-ui -- [미디어 경로]

# 릴리스 바이너리 빌드
cargo build --release -p candy-ui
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

- **v0.1.0(현재 릴리스):**
  - Windows `x86_64` 포터블 패키지(듀얼 윈도우 10-bit HDR 합성, `d3d11va`, 파일 연결, 전체 GPUI 인터페이스).
  - macOS `arm64` / `x86_64` 독립 `.app`(CoreText 렌더링, `vo=libmpv` `CAOpenGLLayer` + `VideoToolbox`, AppKit 듀얼 윈도우 Retina 동기화, CI OpenGL 디코드 스모크 테스트).
  - 하위 네트워크 프로토콜 계층 준비 완료(`WebDAV` / `SMB` / `DLNA` / `NFS` 추상화 및 256 MB 원격 프리로드 엔진).
- **향후 계획:**
  - LAN / NAS 북마크 관리 및 원격 디렉터리 브라우저 UI.
  - macOS Apple Developer 공증 및 `.dmg` 이미지 배포.
  - 서명된 온라인 업데이트 매니페스트 연동.

## Candy 시리즈 및 감사의 말

CandyPlayer는 다른 Candy 프로젝트와 아이콘 조형 및 Mineral Cobalt 색상 팔레트를 공유합니다: [CandyKit](https://github.com/JeffioZ/CandyKit)(Windows 네이티브 유틸리티), [CandyTick](https://github.com/JeffioZ/CandyTick)(Android GitHub·앱 업데이트 트래커), [CandyPack](https://github.com/JeffioZ/CandyPack)(경량 Rust 직렬화 라이브러리).

UI 및 재생 코어는 [GPUI](https://github.com/zed-industries/zed), [libmpv](https://mpv.io/), 그리고 macOS용 [media-kit](https://github.com/media-kit/media-kit)의 `libmpv` 빌드를 기반으로 합니다.

## 라이선스

CandyPlayer 소스 코드는 [Apache-2.0](Cargo.toml) 라이선스로 배포됩니다. 프리빌드 아카이브에 포함된 서드파티 `libmpv` 공유 라이브러리는 각 업스트림 오픈소스 라이선스(GPL / LGPL)를 따릅니다.
