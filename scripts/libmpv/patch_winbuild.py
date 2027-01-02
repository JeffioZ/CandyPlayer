#!/usr/bin/env python3
"""
Patch upstream `shinchiro/mpv-winbuild-cmake` (or `zhongfly/mpv-winbuild` submodule)
into the CandyPlayer GPL audiophile-trimmed `libmpv-2.dll` build profile.

Profile goals:
- Keep FULL audiophile playback capabilities (GPL):
  libplacebo, d3d11, d3d-hwaccel, vulkan, shaderc, spirv-cross, lcms2, uchardet,
  subrandr, libbluray, dvdnav, librubberband, vapoursynth, libswresample, libavfilter,
  full FFmpeg decoders, spdif muxer (TrueHD/DTS/AC3 passthrough), png/mjpeg screenshot encoders.
- Trim zero-loss bloat for CandyPlayer:
  FFmpeg heavy video/audio encoders & CLI tools, mpv cplayer/lua/javascript/win32-smtc,
  ANGLE backend (native OpenGL + D3D11 are kept enabled), fontconfig (CandyPlayer uses Windows DirectWrite),
  sdl2-gamepad, openal, sixel, pdf/manpage docs.
- Enable ThinLTO + O3 + release strip.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

# Heavy external encoder-only / unused deps we strip from ffmpeg.cmake
FFMPEG_REMOVE_DEPENDS = {
    "x264",
    "x265",
    "${ffmpeg_x265}",
    "svtav1",
    "aom",
    "libvpx",
    "xvidcore",
    "lame",
    "opus",
    "vorbis",
    "ogg",
    "theora",
    "speex",
    "libwebp",
    "libjxl",
    "libopenmpt",
    "libmodplug",
    "libvpl",
    "libzvbi",
    "libva",
    "openssl",
    "libssh",
    "libsrt",
    "fontconfig",
    "openal-soft",
    "amf-headers",
    "nvcodec-headers",  # d3d11va handles NVIDIA/AMD/Intel zero-copy HW decode cleanly
}

FFMPEG_REMOVE_FLAGS = {
    "${ffmpeg_lto}",
    "--enable-libx264",
    "--enable-libx265",
    "--enable-libsvtav1",
    "--enable-libaom",
    "--enable-libvpx",
    "--enable-libxvid",
    "--enable-libmp3lame",
    "--enable-libfdk-aac",
    "--enable-libopus",
    "--enable-libvorbis",
    "--enable-libtheora",
    "--enable-libspeex",
    "--enable-libwebp",
    "--enable-libjxl",
    "--enable-libopenmpt",
    "--enable-libmodplug",
    "--enable-libvpl",
    "--enable-libmfx",
    "--enable-libzvbi",
    "--enable-vaapi",
    "--enable-openssl",
    "--enable-libssh",
    "--enable-libsrt",
    "--enable-libfontconfig",
    "--enable-openal",
    "--enable-amf",
    "--enable-nvdec",
    "--enable-nvenc",
    "--enable-cuvid",
    "--enable-cuda-llvm",
}

FFMPEG_INJECT_FLAGS = [
    "--enable-gpl",
    "--enable-version3",
    "--disable-programs",
    "--disable-doc",
    "--disable-debug",
    "--disable-avdevice",
    "--disable-indevs",
    "--disable-outdevs",
    "--disable-vaapi",
    "--enable-schannel",
    "--disable-encoders",
    "--enable-encoder=png,mjpeg",
    "--disable-muxers",
    "--enable-muxer=spdif,null",
    "--enable-swresample",
    "--enable-avfilter",
]

# Unused mpv external deps stripped from mpv.cmake
MPV_REMOVE_DEPENDS = {
    "luajit",
    "mujs",
    "angle-headers",
    "sdl2",
    "libsdl2",
    "openal-soft",
    "libarchive",
    "fontconfig",
    "libjpeg",
    "libsixel",
    "subrandr",
    "curl",
}

# Desired mpv meson options (key -> value)
MPV_MESON_OVERRIDES = {
    "gpl": "true",
    "libmpv": "true",
    "cplayer": "false",
    "optimization": "3",
    "debug": "false",
    "b_ndebug": "true",
    "b_lto": "false",
    "d3d11": "enabled",
    "d3d-hwaccel": "enabled",
    "vulkan": "enabled",
    "shaderc": "enabled",
    "spirv-cross": "enabled",
    "libbluray": "enabled",
    "dvdnav": "enabled",
    "rubberband": "enabled",
    "vapoursynth": "enabled",
    "lcms2": "enabled",
    "uchardet": "enabled",
    "subrandr": "disabled",
    "lua": "disabled",
    "javascript": "disabled",
    "gl": "enabled",
    "gl-win32": "enabled",
    "egl-angle": "disabled",
    "egl-angle-lib": "disabled",
    "egl-angle-win32": "disabled",
    "win32-smtc": "disabled",
    "sdl2-gamepad": "disabled",
    "openal": "disabled",
    "sixel": "disabled",
    "libarchive": "disabled",
    "libcurl": "disabled",
    "libavdevice": "disabled",
    "vaapi": "disabled",
    "vaapi-win32": "disabled",
    "c_link_args": "'-Wl,--gc-sections'",
    "pdf-build": "disabled",
    "manpage-build": "disabled",
}


def strip_depends_block(content: str, remove_set: set[str]) -> tuple[str, list[str]]:
    """Remove specified package tokens inside ExternalProject_Add(... DEPENDS ...)."""
    removed: list[str] = []

    def _repl(match: re.Match[str]) -> str:
        header = match.group(1)
        body = match.group(2)
        lines = body.splitlines()
        new_lines: list[str] = []
        for line in lines:
            tokens = line.split()
            kept_tokens: list[str] = []
            for tok in tokens:
                if tok in remove_set:
                    removed.append(tok)
                else:
                    kept_tokens.append(tok)
            if kept_tokens:
                indent = line[: len(line) - len(line.lstrip())]
                new_lines.append(indent + " ".join(kept_tokens))
        return header + "\n".join(new_lines) + "\n"

    pattern = re.compile(
        r"(DEPENDS\s*\n)((?:[ \t]+[A-Za-z0-9_.\-${}]+\s*\n)+)",
        re.MULTILINE,
    )
    updated = pattern.sub(_repl, content)
    return updated, sorted(set(removed))


def patch_ffmpeg_cmake(path: Path, dry_run: bool) -> None:
    original = path.read_text(encoding="utf-8")
    text, removed_deps = strip_depends_block(original, FFMPEG_REMOVE_DEPENDS)

    lines = text.splitlines()
    new_lines: list[str] = []
    removed_flags: list[str] = []
    for line in lines:
        stripped = line.strip().strip('"').strip("'")
        if stripped in FFMPEG_REMOVE_FLAGS:
            removed_flags.append(stripped)
            continue
        new_lines.append(line)

    text = "\n".join(new_lines) + "\n"

    # Inject our CandyPlayer flags right before `--enable-gpl` or `--target-os=mingw32`
    anchor_candidates = [
        "--target-os=mingw32",
        "--arch=",
        "--cross-prefix=",
    ]
    anchor_line = None
    for cand in anchor_candidates:
        m = re.search(rf"^[ \t]*[\"']?{re.escape(cand)}[^\n]*$", text, re.MULTILINE)
        if m:
            anchor_line = m.group(0)
            break

    if anchor_line is None:
        raise RuntimeError(f"Could not locate FFmpeg configure anchor in {path}")

    existing_flags = set(re.findall(r"--[a-z0-9\-_=,]+", text))
    inject_lines = []
    indent = anchor_line[: len(anchor_line) - len(anchor_line.lstrip())]
    for flag in FFMPEG_INJECT_FLAGS:
        if flag not in existing_flags:
            inject_lines.append(f"{indent}{flag}")

    if inject_lines:
        replacement = anchor_line + "\n" + "\n".join(inject_lines)
        text = text.replace(anchor_line, replacement, 1)

    # Enable per-function/data sections in FFmpeg static libs for linker --gc-sections
    text = text.replace(
        "--extra-cflags='-Wno-error=int-conversion'",
        "--extra-cflags='-Wno-error=int-conversion -ffunction-sections -fdata-sections'",
    )

    print(f"[ffmpeg.cmake] removed deps : {removed_deps}")
    print(f"[ffmpeg.cmake] removed flags: {sorted(set(removed_flags))}")
    print(f"[ffmpeg.cmake] injected     : {[l.strip() for l in inject_lines]}")

    if not dry_run:
        path.write_text(text, encoding="utf-8")


def patch_mpv_cmake(path: Path, dry_run: bool, win7_compat: bool = False) -> None:
    original = path.read_text(encoding="utf-8")
    remove_deps = set(MPV_REMOVE_DEPENDS)
    overrides = dict(MPV_MESON_OVERRIDES)
    if win7_compat:
        # Windows CandyPlayer uses D3D11 (Win10/11) and OpenGL (Win7/8/8.1), never vulkan-1.dll.
        remove_deps.add("vulkan")
        overrides["vulkan"] = "disabled"
        overrides["c_link_args"] = "'-Wl,--gc-sections ${CMAKE_BINARY_DIR}/win7_compat_shims.o'"

    text, removed_deps = strip_depends_block(original, remove_deps)

    # Remove upstream variable expansions that re-enable GL/ANGLE or expect cplayer/pdf/fontconfig artifacts
    drop_line_substrings = (
        "${mpv_gl}",
        "${mpv_add_debuglink}",
        "${mpv_copy_debug}",
        "mpv.exe",
        "mpv.com",
        "mpv.pdf",
        "mpv-package",
        "fonts.conf",
        "mpv-register.bat",
        "mpv-unregister.bat",
    )
    filtered_lines = [
        line
        for line in text.splitlines()
        if not any(sub in line for sub in drop_line_substrings)
    ]
    text = "\n".join(filtered_lines) + "\n"

    # Replace `copy-package-dir` post-step with a no-op so downstream `cleanup(mpv copy-package-dir)` stays satisfied
    noop_step = (
        "ExternalProject_Add_Step(mpv copy-package-dir\n"
        "    DEPENDEES copy-binary\n"
        "    COMMAND ${CMAKE_COMMAND} -E true\n"
        '    COMMENT "Skipping cplayer mpv-package move (libmpv-only build)"\n'
        ")\n"
    )
    text = re.sub(
        r"ExternalProject_Add_Step\s*\(\s*mpv\s+copy-package-dir[\s\S]*?\)\s*",
        noop_step,
        text,
    )

    # Replace any existing -Dkey=value occurrences
    seen_keys: set[str] = set()
    for key, val in overrides.items():
        pat = re.compile(rf"-D{re.escape(key)}=[^\s\"']+")
        if pat.search(text):
            text = pat.sub(f"-D{key}={val}", text)
            seen_keys.add(key)

    # Inject missing -Dkey=value right after `-Dlibmpv=true` (or `--cross-file=`)
    missing = [
        f"-D{k}={v}" for k, v in overrides.items() if k not in seen_keys
    ]
    if missing:
        anchor = re.search(r"^[ \t]*-Dlibmpv=true[^\n]*$", text, re.MULTILINE)
        if anchor is None:
            anchor = re.search(r"^[ \t]*--cross-file=[^\n]*$", text, re.MULTILINE)
        if anchor is None:
            raise RuntimeError(f"Could not locate meson option anchor in {path}")
        anchor_str = anchor.group(0)
        indent = anchor_str[: len(anchor_str) - len(anchor_str.lstrip())]
        injected = "\n".join(
            f'{indent}"{opt}"' if " " in opt else f"{indent}{opt}" for opt in missing
        )
        text = text.replace(anchor_str, anchor_str + "\n" + injected, 1)

    print(f"[mpv.cmake] removed deps    : {removed_deps}")
    print(f"[mpv.cmake] overridden keys : {sorted(seen_keys)}")
    print(f"[mpv.cmake] injected opts   : {missing}")

    if not dry_run:
        path.write_text(text, encoding="utf-8")


def patch_libplacebo_cmake(path: Path, dry_run: bool, win7_compat: bool) -> None:
    if not win7_compat or not path.exists():
        return
    original = path.read_text(encoding="utf-8")
    # Keep header-only `vulkan-header` (needed by libplacebo's `vulkan_stubs.c` even with `-Dvulkan=disabled`),
    # while dropping the `vulkan` loader package so `vulkan-1.dll` is never linked.
    text = re.sub(r"^([ \t]+)vulkan\s*$", r"\1vulkan-header", original, flags=re.MULTILINE)
    text = re.sub(
        r"^[ \t]*-Dvulkan-registry=[^\n]*$",
        "        -Dvulkan=disabled",
        text,
        flags=re.MULTILINE,
    )
    if "-Dvulkan=disabled" not in text:
        text = text.replace("-Dd3d11=enabled", "-Dd3d11=enabled\n        -Dvulkan=disabled", 1)
    if text != original:
        print("[libplacebo.cmake] swapped vulkan -> vulkan-header + -Dvulkan=disabled for Win7 SP1")
        if not dry_run:
            path.write_text(text, encoding="utf-8")


def patch_libass_cmake(path: Path, dry_run: bool) -> None:
    if not path.exists():
        return
    original = path.read_text(encoding="utf-8")
    text, removed_deps = strip_depends_block(original, {"fontconfig"})
    text = text.replace("-Dfontconfig=enabled", "-Dfontconfig=disabled")
    text = text.replace("--enable-fontconfig", "--disable-fontconfig")
    if text != original:
        print(f"[libass.cmake] disabled fontconfig (removed deps: {removed_deps})")
        if not dry_run:
            path.write_text(text, encoding="utf-8")


def patch_shaderc_cmake(path: Path, dry_run: bool) -> None:
    if not path.exists():
        return
    original = path.read_text(encoding="utf-8")
    text = original.replace(
        "-DCMAKE_CXX_FLAGS='${CMAKE_CXX_FLAGS} -std=c++17'",
        "-DENABLE_HLSL=OFF\n        -DCMAKE_CXX_FLAGS='${CMAKE_CXX_FLAGS} -std=c++17 -ffunction-sections -fdata-sections'",
    )
    if text != original:
        print("[shaderc.cmake] disabled HLSL frontend and enabled function/data sections")
        if not dry_run:
            path.write_text(text, encoding="utf-8")


def patch_libdvdnav_cmake(path: Path, dry_run: bool) -> None:
    """Replace brittle `git am --3way` patch on libdvdnav with an idempotent `-mno-ms-bitfields` strip."""
    if not path.exists():
        return
    original = path.read_text(encoding="utf-8")
    text = re.sub(
        r"^[ \t]*PATCH_COMMAND\s+[^\n]*libdvdnav-\*\.patch[^\n]*$",
        "    PATCH_COMMAND sed -i /mno-ms-bitfields/d meson.build",
        original,
        flags=re.MULTILINE,
    )
    if text != original:
        print("[libdvdnav.cmake] replaced brittle git-am patch with idempotent -mno-ms-bitfields strip")
        if not dry_run:
            path.write_text(text, encoding="utf-8")


def patch_win7_toolchain(repo_dir: Path, dry_run: bool) -> None:
    """Switch MinGW-w64 cross toolchain from UCRT/Win10 to Win7 SP1 msvcrt + _WIN32_WINNT=0x0601."""
    patched_files: list[str] = []
    candidate_paths: set[Path] = set(repo_dir.rglob("*.cmake"))
    root_cmake = repo_dir / "CMakeLists.txt"
    if root_cmake.exists():
        candidate_paths.add(root_cmake)
    for sub in ("toolchain", "cmake"):
        sub_dir = repo_dir / sub
        if sub_dir.is_dir():
            for ext in ("*.txt", "*.in", "*.meson"):
                candidate_paths.update(sub_dir.rglob(ext))

    msvcrt_hits = 0
    winnt_injected = False
    for target_file in sorted(candidate_paths):
        original = target_file.read_text(encoding="utf-8")
        text = original
        # Force stock Windows 7 msvcrt.dll instead of ucrt / ucrtbase / api-ms-win-crt-*
        text, n_crt = re.subn(
            r"--with-default-msvcrt=ucrt(?:base)?\b",
            "--with-default-msvcrt=msvcrt",
            text,
        )
        msvcrt_hits += n_crt
        # Force Win7 SP1 default API surface (0x0601) in mingw-w64 headers
        text, n_winnt = re.subn(
            r"--with-default-win32-winnt=0x[0-9A-Fa-f]+",
            "--with-default-win32-winnt=0x0601",
            text,
        )
        if n_winnt > 0:
            winnt_injected = True
        elif target_file.name == "mingw-w64-headers.cmake" and "--with-default-msvcrt=msvcrt" in text:
            text = text.replace(
                "--with-default-msvcrt=msvcrt",
                "--with-default-msvcrt=msvcrt\n        --with-default-win32-winnt=0x0601",
                1,
            )
            winnt_injected = True
        text = re.sub(
            r"-D_WIN32_WINNT=0x[0-9A-Fa-f]+",
            "-D_WIN32_WINNT=0x0601",
            text,
        )
        text = re.sub(
            r"-DWINVER=0x[0-9A-Fa-f]+",
            "-DWINVER=0x0601",
            text,
        )
        if text != original:
            patched_files.append(str(target_file.relative_to(repo_dir)))
            if not dry_run:
                target_file.write_text(text, encoding="utf-8")

    if not patched_files or msvcrt_hits == 0 or not winnt_injected:
        raise RuntimeError(
            f"patch_win7_toolchain incomplete (msvcrt_hits={msvcrt_hits}, winnt_injected={winnt_injected}); "
            "upstream mpv-winbuild layout changed!"
        )

    print(
        f"[win7-compat] patched msvcrt ({msvcrt_hits} hit(s)) + --with-default-win32-winnt=0x0601 in "
        f"{len(patched_files)} file(s): {patched_files}"
    )


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Apply CandyPlayer GPL audiophile-trimmed patches to mpv-winbuild-cmake."
    )
    parser.add_argument(
        "repo_dir",
        type=Path,
        help="Path to cloned shinchiro/mpv-winbuild-cmake or zhongfly/mpv-winbuild repo",
    )
    parser.add_argument(
        "--win7-compat",
        action="store_true",
        help="Target Windows 7 SP1 ~ Windows 11 universal binary (msvcrt CRT + _WIN32_WINNT=0x0601 + Win7 shims)",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Print planned edits without modifying files",
    )
    args = parser.parse_args()

    packages_dir = args.repo_dir / "packages"
    ffmpeg_cmake = packages_dir / "ffmpeg.cmake"
    mpv_cmake = packages_dir / "mpv.cmake"
    libplacebo_cmake = packages_dir / "libplacebo.cmake"
    libass_cmake = packages_dir / "libass.cmake"
    shaderc_cmake = packages_dir / "shaderc.cmake"
    libdvdnav_cmake = packages_dir / "libdvdnav.cmake"

    for required in (ffmpeg_cmake, mpv_cmake):
        if not required.exists():
            print(f"ERROR: Missing expected file: {required}", file=sys.stderr)
            return 1

    patch_ffmpeg_cmake(ffmpeg_cmake, args.dry_run)
    patch_mpv_cmake(mpv_cmake, args.dry_run, args.win7_compat)
    patch_libplacebo_cmake(libplacebo_cmake, args.dry_run, args.win7_compat)
    patch_libass_cmake(libass_cmake, args.dry_run)
    patch_shaderc_cmake(shaderc_cmake, args.dry_run)
    patch_libdvdnav_cmake(libdvdnav_cmake, args.dry_run)
    if args.win7_compat:
        patch_win7_toolchain(args.repo_dir, args.dry_run)
    print("Done patching mpv-winbuild-cmake for CandyPlayer.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
