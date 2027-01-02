#!/usr/bin/env bash
# Download prebuilt self-contained macOS libmpv dylibs from media-kit/libmpv-darwin-build.
# Defaults to automatically resolving the latest upstream release with safe fallback to a verified tag.

set -euo pipefail

OUT_DIR="${1:-target/libmpv-macos-x86_64}"
ARCH="${2:-x86_64}"
RELEASE_TAG="${3:-latest}"
FALLBACK_TAG="v0.7.3"

case "${ARCH}" in
  x86_64|amd64)
    ASSET_ARCH="amd64"
    EXPECTED_ARCH="x86_64"
    ;;
  arm64|aarch64)
    ASSET_ARCH="arm64"
    EXPECTED_ARCH="arm64"
    ;;
  *)
    echo "ERROR: Unsupported arch '${ARCH}'" >&2
    exit 1
    ;;
esac

resolve_latest_tag() {
  local api_url="https://api.github.com/repos/media-kit/libmpv-darwin-build/releases/latest"
  local token="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
  local json=""
  if [[ -n "${token}" ]]; then
    json="$(curl -fsSL --retry 2 --connect-timeout 10 \
      -H "Accept: application/vnd.github+json" \
      -H "Authorization: Bearer ${token}" \
      "${api_url}" 2>/dev/null || true)"
  else
    json="$(curl -fsSL --retry 2 --connect-timeout 10 \
      -H "Accept: application/vnd.github+json" \
      "${api_url}" 2>/dev/null || true)"
  fi
  if [[ -z "${json}" ]]; then
    return 1
  fi
  python3 -c 'import json, re, sys
data = json.loads(sys.stdin.read())
tag = (data.get("tag_name") or "").strip()
if re.match(r"^v[0-9]+\.[0-9]+\.[0-9]+([-.][A-Za-z0-9.]+)?$", tag):
    print(tag)
' <<< "${json}" 2>/dev/null
}

RESOLVED_TAG="${RELEASE_TAG}"
if [[ "${RELEASE_TAG}" == "latest" ]]; then
  RESOLVED_TAG="$(resolve_latest_tag || true)"
  if [[ -z "${RESOLVED_TAG}" ]]; then
    echo "WARN: Failed to resolve latest media-kit/libmpv-darwin-build release; falling back to ${FALLBACK_TAG}" >&2
    RESOLVED_TAG="${FALLBACK_TAG}"
  else
    echo "Resolved latest media-kit/libmpv-darwin-build release: ${RESOLVED_TAG}"
  fi
fi

ASSET_NAME="libmpv-libs_${RESOLVED_TAG}_macos-${ASSET_ARCH}-video-full.tar.gz"
DOWNLOAD_URL="https://github.com/media-kit/libmpv-darwin-build/releases/download/${RESOLVED_TAG}/${ASSET_NAME}"

rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}"
OUT_ABS="$(cd "${OUT_DIR}" && pwd)"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "Downloading ${DOWNLOAD_URL}..."
if ! curl -fsSL --retry 3 "${DOWNLOAD_URL}" -o "${TMP_DIR}/${ASSET_NAME}"; then
  if [[ "${RELEASE_TAG}" == "latest" && "${RESOLVED_TAG}" != "${FALLBACK_TAG}" ]]; then
    echo "WARN: Download failed for ${RESOLVED_TAG}; falling back to verified release ${FALLBACK_TAG}..." >&2
    RESOLVED_TAG="${FALLBACK_TAG}"
    ASSET_NAME="libmpv-libs_${RESOLVED_TAG}_macos-${ASSET_ARCH}-video-full.tar.gz"
    DOWNLOAD_URL="https://github.com/media-kit/libmpv-darwin-build/releases/download/${RESOLVED_TAG}/${ASSET_NAME}"
    curl -fsSL --retry 3 "${DOWNLOAD_URL}" -o "${TMP_DIR}/${ASSET_NAME}"
  else
    exit 1
  fi
fi
tar -xzf "${TMP_DIR}/${ASSET_NAME}" -C "${TMP_DIR}"

# Copy regular dylibs first, then recreate soname symlinks pointing to sibling basenames (avoids duplicate copies)
while IFS= read -r -d '' dylib; do
  base="$(basename "${dylib}")"
  if [[ ! -e "${OUT_ABS}/${base}" ]]; then
    cp "${dylib}" "${OUT_ABS}/${base}"
    chmod 755 "${OUT_ABS}/${base}"
  fi
done < <(find "${TMP_DIR}" -type f -name '*.dylib' -print0)

while IFS= read -r -d '' link; do
  base="$(basename "${link}")"
  resolved="$(/usr/bin/perl -MCwd=realpath -e 'print realpath($ARGV[0]) // ""' "${link}")"
  target_base="$(basename "${resolved}")"
  if [[ -n "${resolved}" && ! -e "${OUT_ABS}/${base}" && -f "${OUT_ABS}/${target_base}" ]]; then
    ln -sf "${target_base}" "${OUT_ABS}/${base}"
  fi
done < <(find "${TMP_DIR}" -type l -name '*.dylib' -print0)

# Ensure libmpv.2.dylib exists (some builds ship libmpv.dylib or versioned symlink)
if [[ ! -f "${OUT_ABS}/libmpv.2.dylib" ]]; then
  if [[ -f "${OUT_ABS}/libmpv.dylib" ]]; then
    mv "${OUT_ABS}/libmpv.dylib" "${OUT_ABS}/libmpv.2.dylib"
    ln -sf "libmpv.2.dylib" "${OUT_ABS}/libmpv.dylib"
  else
    MPV_FOUND="$(find "${OUT_ABS}" -maxdepth 1 -name 'libmpv*.dylib' | head -n 1 || true)"
    if [[ -z "${MPV_FOUND}" ]]; then
      echo "ERROR: No libmpv*.dylib found inside ${ASSET_NAME}" >&2
      exit 1
    fi
    cp "${MPV_FOUND}" "${OUT_ABS}/libmpv.2.dylib"
  fi
  chmod 755 "${OUT_ABS}/libmpv.2.dylib"
fi

# Rewrite install names and @rpath / @executable_path references to @loader_path/ so all sibling dylibs resolve cleanly
for f in "${OUT_ABS}"/*.dylib; do
  [[ -f "$f" && ! -L "$f" ]] || continue
  base="$(basename "$f")"
  install_name_tool -id "@loader_path/${base}" "$f" 2>/dev/null || true
  while IFS= read -r dep; do
    [[ -z "${dep}" ]] && continue
    dep_base="$(basename "${dep}")"
    if [[ -e "${OUT_ABS}/${dep_base}" ]]; then
      install_name_tool -change "${dep}" "@loader_path/${dep_base}" "$f" 2>/dev/null || true
    fi
  done < <(otool -L "$f" | tail -n +2 | awk '{print $1}')
  while IFS= read -r rpath; do
    [[ -z "${rpath}" ]] && continue
    if [[ "${rpath}" == /nix/store/* ]]; then
      install_name_tool -delete_rpath "${rpath}" "$f" 2>/dev/null || true
    fi
  done < <(otool -l "$f" | awk '/cmd LC_RPATH/{f=1} f && /path /{print $2; f=0}')
done

LEAKS="$(otool -L "${OUT_ABS}"/*.dylib 2>/dev/null | grep -E '^[[:space:]]' | grep -E '/opt/homebrew|/usr/local/opt|/usr/local/Cellar|/Users/|/nix/store' || true)"
if [[ -n "${LEAKS}" ]]; then
  echo "ERROR: Found non-portable dylib references:" >&2
  echo "${LEAKS}" >&2
  exit 1
fi

for f in "${OUT_ABS}"/*.dylib; do
  [[ -f "$f" && ! -L "$f" ]] || continue
  strip -x "$f" 2>/dev/null || true
  codesign --force -s - "$f"
done

ARCHS="$(lipo -archs "${OUT_ABS}/libmpv.2.dylib")"
if [[ " ${ARCHS} " != *" ${EXPECTED_ARCH} "* ]]; then
  echo "ERROR: libmpv.2.dylib has arch '${ARCHS}', expected '${EXPECTED_ARCH}'" >&2
  exit 1
fi

ls -lh "${OUT_ABS}/libmpv.2.dylib"
file "${OUT_ABS}/libmpv.2.dylib"
otool -L "${OUT_ABS}/libmpv.2.dylib"
echo "Bundled prebuilt media-kit libmpv (${EXPECTED_ARCH}) into ${OUT_ABS}"
