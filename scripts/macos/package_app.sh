#!/usr/bin/env bash
# Package CandyPlayer.app on macOS with Retina AppIcon + 5 semantic category document `.icns`
# generated from the shared `assets/icons/*.svg` source of truth (1:1 with Windows build.rs).

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="${1:-${ROOT_DIR}/target/release/CandyPlayer.app}"
LIBMPV_DIR="${2:-}"
BIN_PATH="${3:-${ROOT_DIR}/target/release/CandyPlayer}"
RES_DIR="${APP_DIR}/Contents/Resources"
MACOS_DIR="${APP_DIR}/Contents/MacOS"
FW_DIR="${APP_DIR}/Contents/Frameworks"

mkdir -p "${MACOS_DIR}" "${RES_DIR}" "${FW_DIR}"

cp "${ROOT_DIR}/scripts/macos/Info.plist" "${APP_DIR}/Contents/Info.plist"
if [[ -n "${APP_VERSION:-}" ]] && command -v /usr/libexec/PlistBuddy >/dev/null 2>&1; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString ${APP_VERSION}" "${APP_DIR}/Contents/Info.plist"
fi

if [[ -f "${BIN_PATH}" ]]; then
  cp "${BIN_PATH}" "${MACOS_DIR}/CandyPlayer"
  chmod +x "${MACOS_DIR}/CandyPlayer"
else
  echo "ERROR: CandyPlayer binary not found at ${BIN_PATH}" >&2
  exit 1
fi

if [[ -n "${LIBMPV_DIR}" && -d "${LIBMPV_DIR}" ]]; then
  cp -a "${LIBMPV_DIR}/"*.dylib "${FW_DIR}/" 2>/dev/null || true
  if [[ -d "${LIBMPV_DIR}/vulkan" ]]; then
    rm -rf "${FW_DIR}/vulkan"
    cp -a "${LIBMPV_DIR}/vulkan" "${FW_DIR}/vulkan"
  fi
fi

render_icns() {
  local svg_in="$1"
  local icns_out="$2"
  local tmp_root
  tmp_root="$(mktemp -d)"
  trap 'rm -rf "${tmp_root}"' RETURN
  local tmp_set="${tmp_root}/icon.iconset"
  mkdir -p "${tmp_set}"

  if [[ -n "${RENDER_ICONSET_BIN:-}" && -x "${RENDER_ICONSET_BIN}" ]]; then
    "${RENDER_ICONSET_BIN}" "${svg_in}" "${tmp_set}"
  else
    for sz in 16 32 128 256 512; do
      local sz2=$((sz * 2))
      if command -v rsvg-convert >/dev/null 2>&1; then
        rsvg-convert -w "${sz}" -h "${sz}" "${svg_in}" -o "${tmp_set}/icon_${sz}x${sz}.png"
        rsvg-convert -w "${sz2}" -h "${sz2}" "${svg_in}" -o "${tmp_set}/icon_${sz}x${sz}@2x.png"
      else
        qlmanage -t -s "${sz2}" -o "${tmp_root}" "${svg_in}" >/dev/null 2>&1
        local base_png="${tmp_root}/$(basename "${svg_in}").png"
        if [[ ! -f "${base_png}" ]]; then
          echo "ERROR: qlmanage failed to render ${svg_in}" >&2
          return 1
        fi
        sips -z "${sz}" "${sz}" "${base_png}" --out "${tmp_set}/icon_${sz}x${sz}.png" >/dev/null
        sips -z "${sz2}" "${sz2}" "${base_png}" --out "${tmp_set}/icon_${sz}x${sz}@2x.png" >/dev/null
      fi
    done
  fi

  iconutil -c icns "${tmp_set}" -o "${icns_out}"
}

render_icns "${ROOT_DIR}/assets/icons/logo-dark.svg" "${RES_DIR}/AppIcon.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-video.svg" "${RES_DIR}/doc-video.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-audio.svg" "${RES_DIR}/doc-audio.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-disc.svg" "${RES_DIR}/doc-disc.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-playlist.svg" "${RES_DIR}/doc-playlist.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-subtitle.svg" "${RES_DIR}/doc-subtitle.icns"

if command -v codesign >/dev/null 2>&1; then
  codesign --force --deep -s - "${APP_DIR}"
fi

echo "Packaged ${APP_DIR} with AppIcon + 5 category document .icns"
