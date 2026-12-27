#!/usr/bin/env bash
# Package CandyPlayer.app on macOS with Retina AppIcon + 5 semantic category document `.icns`
# generated from the shared `assets/icons/*.svg` source of truth (1:1 with Windows build.rs).

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
APP_DIR="${1:-${ROOT_DIR}/target/release/CandyPlayer.app}"
RES_DIR="${APP_DIR}/Contents/Resources"
MACOS_DIR="${APP_DIR}/Contents/MacOS"
FW_DIR="${APP_DIR}/Contents/Frameworks"

mkdir -p "${MACOS_DIR}" "${RES_DIR}" "${FW_DIR}"

cp "${ROOT_DIR}/scripts/macos/Info.plist" "${APP_DIR}/Contents/Info.plist"

if [[ -f "${ROOT_DIR}/target/release/candyplayer" ]]; then
  cp "${ROOT_DIR}/target/release/candyplayer" "${MACOS_DIR}/candyplayer"
  chmod +x "${MACOS_DIR}/candyplayer"
fi

render_icns() {
  local svg_in="$1"
  local icns_out="$2"
  local tmp_set
  tmp_set="$(mktemp -d)/icon.iconset"
  mkdir -p "${tmp_set}"

  for sz in 16 32 128 256 512; do
    local sz2=$((sz * 2))
    if command -v rsvg-convert >/dev/null 2>&1; then
      rsvg-convert -w "${sz}" -h "${sz}" "${svg_in}" -o "${tmp_set}/icon_${sz}x${sz}.png"
      rsvg-convert -w "${sz2}" -h "${sz2}" "${svg_in}" -o "${tmp_set}/icon_${sz}x${sz}@2x.png"
    else
      qlmanage -t -s "${sz2}" -o "$(dirname "${tmp_set}")" "${svg_in}" >/dev/null 2>&1 || true
      local base_png="$(dirname "${tmp_set}")/$(basename "${svg_in}").png"
      sips -z "${sz}" "${sz}" "${base_png}" --out "${tmp_set}/icon_${sz}x${sz}.png" >/dev/null
      sips -z "${sz2}" "${sz2}" "${base_png}" --out "${tmp_set}/icon_${sz}x${sz}@2x.png" >/dev/null
    fi
  done

  iconutil -c icns "${tmp_set}" -o "${icns_out}"
  rm -rf "$(dirname "${tmp_set}")"
}

render_icns "${ROOT_DIR}/assets/icons/logo-dark.svg" "${RES_DIR}/AppIcon.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-video.svg" "${RES_DIR}/doc-video.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-audio.svg" "${RES_DIR}/doc-audio.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-disc.svg" "${RES_DIR}/doc-disc.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-playlist.svg" "${RES_DIR}/doc-playlist.icns"
render_icns "${ROOT_DIR}/assets/icons/doc-subtitle.svg" "${RES_DIR}/doc-subtitle.icns"

echo "Packaged ${APP_DIR} with AppIcon + 5 category document .icns"
