#!/usr/bin/env bash
# Collect self-contained Homebrew `libmpv.2.dylib` + transitive dylibs + MoltenVK ICD
# into an output directory ready to pass as `LIBMPV_DIR` to `scripts/macos/package_app.sh`.

set -euo pipefail

OUT_DIR="${1:-target/libmpv-macos}"
rm -rf "${OUT_DIR}"
mkdir -p "${OUT_DIR}/vulkan/icd.d"
OUT_ABS="$(cd "${OUT_DIR}" && pwd)"
BREW_PREFIX="$(brew --prefix)"

LIBMPV_SRC="${BREW_PREFIX}/lib/libmpv.2.dylib"
if [[ ! -f "${LIBMPV_SRC}" ]]; then
  echo "ERROR: ${LIBMPV_SRC} not found. Run 'brew install mpv molten-vk dylibbundler' first." >&2
  exit 1
fi

cp -L "${LIBMPV_SRC}" "${OUT_ABS}/libmpv.2.dylib"
chmod 755 "${OUT_ABS}/libmpv.2.dylib"

dylibbundler \
  --overwrite-files \
  --bundle-deps \
  --fix-file "${OUT_ABS}/libmpv.2.dylib" \
  --dest-dir "${OUT_ABS}" \
  --install-path "@loader_path/" \
  --search-path "${BREW_PREFIX}/lib"

MOLTENVK_DYLIB="$(find "${BREW_PREFIX}/opt/molten-vk" -name 'libMoltenVK.dylib' | head -n 1 || true)"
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
  chmod 755 "$f"
  dedup_rpaths "$f"
done

LEAKS="$(otool -L "${OUT_ABS}"/*.dylib 2>/dev/null | grep -E '/opt/homebrew|/usr/local/opt|/usr/local/Cellar' || true)"
if [[ -n "${LEAKS}" ]]; then
  echo "ERROR: Found non-portable Homebrew dylib references:" >&2
  echo "${LEAKS}" >&2
  exit 1
fi

for f in "${OUT_ABS}"/*.dylib; do
  [[ -e "$f" ]] || continue
  codesign --force -s - "$f"
done

ls -lh "${OUT_ABS}/libmpv.2.dylib"
echo "Bundled self-contained libmpv + MoltenVK into ${OUT_ABS}"
