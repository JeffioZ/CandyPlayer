#!/usr/bin/env bash
# Build CandyPlayer GPL audiophile-trimmed single-arch `libmpv.2.dylib` on macOS
# with MoltenVK (Vulkan -> Metal), VideoToolbox, CoreText, libbluray, dvdnav,
# librubberband, lcms2, uchardet, subrandr, libswresample, and libavfilter.
#
# Usage:
#   ./scripts/libmpv/build_macos_libmpv.sh --arch arm64 --out-dir dist/macos-arm64

set -euo pipefail

ARCH="$(uname -m)"
OUT_DIR="dist/macos-${ARCH}"
WORK_DIR="${RUNNER_TEMP:-/tmp}/CandyPlayer-libmpv-macos-${ARCH}"
FFMPEG_REF="master"
MPV_REF="master"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch) ARCH="$2"; shift 2 ;;
    --out-dir) OUT_DIR="$2"; shift 2 ;;
    --work-dir) WORK_DIR="$2"; shift 2 ;;
    --ffmpeg-ref) FFMPEG_REF="$2"; shift 2 ;;
    --mpv-ref) MPV_REF="$2"; shift 2 ;;
    *) echo "Unknown arg: $1" >&2; exit 1 ;;
  esac
done

if [[ "$(uname -s)" != "Darwin" ]]; then
  echo "ERROR: This script must be run on macOS." >&2
  exit 1
fi

HOST_ARCH="$(uname -m)"
if [[ "${ARCH}" != "${HOST_ARCH}" ]]; then
  echo "ERROR: Native macOS runner arch (${HOST_ARCH}) must match --arch (${ARCH})." >&2
  echo "Use macos-14 for arm64 and macos-15-intel for x86_64 (do not build Universal fat binaries)." >&2
  exit 1
fi

mkdir -p "${WORK_DIR}/src" "${WORK_DIR}/prefix" "${OUT_DIR}"
PREFIX="$(cd "${WORK_DIR}/prefix" && pwd)"
OUT_ABS="$(cd "${OUT_DIR}" && pwd)"
BREW_PREFIX="$(brew --prefix)"
NCPU="$(sysctl -n hw.ncpu)"

export PKG_CONFIG_PATH="${PREFIX}/lib/pkgconfig:${BREW_PREFIX}/lib/pkgconfig:${PKG_CONFIG_PATH:-}"
export PATH="${PREFIX}/bin:${BREW_PREFIX}/bin:${PATH}"
export CPPFLAGS="-I${BREW_PREFIX}/include ${CPPFLAGS:-}"
export LDFLAGS="-L${BREW_PREFIX}/lib ${LDFLAGS:-}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"

echo "=== [1/5] Installing build tools & library dependencies via Homebrew ==="
brew update
brew install \
  meson ninja pkg-config nasm yasm cmake git dylibbundler \
  dav1d libass libbluray libdvdnav libdvdread libplacebo \
  rubberband little-cms2 uchardet molten-vk vulkan-loader vulkan-headers \
  shaderc spirv-cross zimg libsoxr openssl@3 freetype fribidi harfbuzz

echo "=== [2/5] Building trimmed GPL FFmpeg (decoders + avfilter + swresample + spdif + png/mjpeg) ==="
if [[ ! -d "${WORK_DIR}/src/ffmpeg" ]]; then
  git clone --depth 1 --branch "${FFMPEG_REF}" https://git.ffmpeg.org/ffmpeg.git "${WORK_DIR}/src/ffmpeg"
fi

mkdir -p "${WORK_DIR}/build-ffmpeg"
pushd "${WORK_DIR}/build-ffmpeg" >/dev/null
"${WORK_DIR}/src/ffmpeg/configure" \
  --prefix="${PREFIX}" \
  --enable-static \
  --disable-shared \
  --enable-pic \
  --enable-gpl \
  --enable-version3 \
  --disable-programs \
  --disable-doc \
  --disable-debug \
  --disable-avdevice \
  --disable-xlib \
  --disable-libxcb \
  --disable-encoders \
  --enable-encoder=png,mjpeg \
  --disable-muxers \
  --enable-muxer=spdif,null \
  --enable-swresample \
  --enable-avfilter \
  --enable-videotoolbox \
  --enable-audiotoolbox \
  --enable-libdav1d \
  --enable-libzimg \
  --enable-libsoxr \
  --enable-openssl \
  --extra-cflags="-O3 -mmacosx-version-min=${MACOSX_DEPLOYMENT_TARGET} -I${BREW_PREFIX}/include" \
  --extra-ldflags="-mmacosx-version-min=${MACOSX_DEPLOYMENT_TARGET} -L${BREW_PREFIX}/lib"
make -j"${NCPU}"
make install
popd >/dev/null

echo "=== [3/5] Building CandyPlayer GPL audiophile-trimmed libmpv.2.dylib ==="
if [[ ! -d "${WORK_DIR}/src/mpv" ]]; then
  git clone --depth 1 --branch "${MPV_REF}" https://github.com/mpv-player/mpv.git "${WORK_DIR}/src/mpv"
fi

rm -rf "${WORK_DIR}/build-mpv"
meson setup "${WORK_DIR}/build-mpv" "${WORK_DIR}/src/mpv" \
  --prefix="${PREFIX}" \
  --default-library=shared \
  -Dgpl=true \
  -Dlibmpv=true \
  -Dcplayer=false \
  -Doptimization=3 \
  -Ddebug=false \
  -Db_ndebug=true \
  -Db_lto=true \
  -Dvulkan=enabled \
  -Dvideotoolbox-pl=enabled \
  -Dcoreaudio=enabled \
  -Dlibbluray=enabled \
  -Ddvdnav=enabled \
  -Drubberband=enabled \
  -Dlcms2=enabled \
  -Duchardet=enabled \
  -Dlua=disabled \
  -Djavascript=disabled \
  -Dgl=enabled \
  -Dgl-cocoa=enabled \
  -Dvideotoolbox-gl=enabled \
  -Dopenal=disabled \
  -Dsdl2-gamepad=disabled \
  -Dsixel=disabled \
  -Dlibarchive=disabled \
  -Dpdf-build=disabled \
  -Dmanpage-build=disabled

meson compile -C "${WORK_DIR}/build-mpv" -j "${NCPU}"
meson install -C "${WORK_DIR}/build-mpv"

echo "=== [4/5] Bundling self-contained dylibs + MoltenVK ICD (zero /opt/homebrew paths) ==="
mkdir -p "${OUT_ABS}/vulkan/icd.d"
cp -L "${PREFIX}/lib/libmpv.2.dylib" "${OUT_ABS}/libmpv.2.dylib"

# Bundle non-system dynamic libraries flat alongside libmpv.2.dylib using @loader_path/
# so both libmpv.2.dylib and transitive dylibs resolve siblings cleanly without lib/lib/ nesting.
dylibbundler \
  --overwrite-files \
  --bundle-deps \
  --fix-file "${OUT_ABS}/libmpv.2.dylib" \
  --dest-dir "${OUT_ABS}" \
  --install-path "@loader_path/" \
  --search-path "${PREFIX}/lib" \
  --search-path "${BREW_PREFIX}/lib"

# Include MoltenVK runtime + portable ICD JSON so libplacebo Vulkan->Metal works without Vulkan SDK
MOLTENVK_DYLIB=""
for candidate in \
  "${BREW_PREFIX}/opt/molten-vk/lib/libMoltenVK.dylib" \
  "${BREW_PREFIX}/lib/libMoltenVK.dylib"
do
  if [[ -f "${candidate}" ]]; then
    MOLTENVK_DYLIB="${candidate}"
    break
  fi
done
if [[ -z "${MOLTENVK_DYLIB}" ]]; then
  MOLTENVK_DYLIB="$(find -L "${BREW_PREFIX}/opt/molten-vk" -name 'libMoltenVK.dylib' 2>/dev/null | head -n 1 || true)"
fi
if [[ -n "${MOLTENVK_DYLIB}" ]]; then
  cp -L "${MOLTENVK_DYLIB}" "${OUT_ABS}/libMoltenVK.dylib"
  chmod 755 "${OUT_ABS}/libMoltenVK.dylib"
  install_name_tool -id "@loader_path/libMoltenVK.dylib" "${OUT_ABS}/libMoltenVK.dylib"
  cat > "${OUT_ABS}/vulkan/icd.d/MoltenVK_icd.json" <<'EOF'
{
  "file_format_version": "1.0.0",
  "ICD": {
    "library_path": "../../libMoltenVK.dylib",
    "api_version": "1.2.0",
    "is_portability_driver": true
  }
}
EOF
fi

echo "=== [5/5] Stripping debug symbols, verifying otool -L, and ad-hoc signing ==="
for f in "${OUT_ABS}"/*.dylib; do
  [[ -e "$f" ]] || continue
  strip -x "$f" || true
done

# Verify zero /opt/homebrew or /usr/local dependencies remain
LEAKS="$(otool -L "${OUT_ABS}"/*.dylib 2>/dev/null | grep -E '^[[:space:]]' | grep -E '/opt/homebrew|/usr/local/opt|/usr/local/Cellar' || true)"
if [[ -n "${LEAKS}" ]]; then
  echo "ERROR: Found non-portable Homebrew dylib references:" >&2
  echo "${LEAKS}" >&2
  exit 1
fi

# Deduplicate LC_RPATH entries (macOS 15+ dyld rejects duplicate rpaths from dylibbundler)
dedup_rpaths() {
  local target="$1"
  local seen=""
  local rpath
  while IFS= read -r rpath; do
    [[ -z "${rpath}" ]] && continue
    if [[ ":${seen}:" == *":${rpath}:"* ]]; then
      install_name_tool -delete_rpath "${rpath}" "${target}" 2>/dev/null || true
    else
      seen="${seen}:${rpath}"
    fi
  done < <(otool -l "${target}" | awk '/cmd LC_RPATH/{f=1} f && /path /{print $2; f=0}')
}

for f in "${OUT_ABS}"/*.dylib; do
  [[ -e "$f" ]] || continue
  dedup_rpaths "$f"
done

# Apple Silicon requires valid ad-hoc signature after install_name_tool / strip
for f in "${OUT_ABS}"/*.dylib; do
  [[ -e "$f" ]] || continue
  codesign --force -s - "$f"
done

ls -lh "${OUT_ABS}/libmpv.2.dylib"
du -sh "${OUT_ABS}"
echo "macOS libmpv (${ARCH}) build complete: ${OUT_ABS}"
