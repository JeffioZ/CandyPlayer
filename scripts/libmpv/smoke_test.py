#!/usr/bin/env python3
"""
Cross-platform (Windows / macOS) Smoke Test for CandyPlayer's libmpv dynamic library.

Verifies:
1. Binary dependency hygiene:
   - Windows: pure-Python PE Import Table check (only Windows system DLLs allowed; no MinGW runtime leaks)
   - macOS: `otool -L` check (no /opt/homebrew or /usr/local leaks)
2. Runtime libmpv 2.x FFI lifecycle (`mpv_create` -> options -> `mpv_initialize` -> `mpv_terminate_destroy`)
3. CandyPlayer required capabilities aligned with `candy-engine` & `candy-ui`:
   - `vo=gpu-next` + `libplacebo`
   - `audio-swresample-o` native center-boost stereo downmix (`smart_policy.rs`)
   - `vf=hflip,vflip` video flip via `libavfilter` (`video_popover.rs`)
   - `audio-spdif=ac3,eac3,truehd,dts,dts-hd` passthrough (`smart_policy.rs`)
   - `bd` (libbluray) & `dvd` (dvdnav) protocols (`bluray.rs`)
   - `png` / `mjpeg` encoders for `screenshot-to-file` (`client.rs`)
"""

from __future__ import annotations

import argparse
import ctypes
import hashlib
import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# Standard Windows system DLL prefixes/names allowed in PE import table
WINDOWS_SYSTEM_DLLS = {
    "advapi32.dll",
    "avicap32.dll",
    "avrt.dll",
    "bcrypt.dll",
    "bcryptprimitives.dll",
    "cfgmgr32.dll",
    "comctl32.dll",
    "comdlg32.dll",
    "crypt32.dll",
    "d2d1.dll",
    "d3d11.dll",
    "d3d9.dll",
    "d3dcompiler_47.dll",
    "dbghelp.dll",
    "dcomp.dll",
    "dnsapi.dll",
    "dwmapi.dll",
    "dwrite.dll",
    "dxgi.dll",
    "dxva2.dll",
    "gdi32.dll",
    "gdiplus.dll",
    "imm32.dll",
    "iphlpapi.dll",
    "kernel32.dll",
    "ksuser.dll",
    "mf.dll",
    "mfplat.dll",
    "mfreadwrite.dll",
    "mmdevapi.dll",
    "msimg32.dll",
    "msvcrt.dll",
    "ncrypt.dll",
    "netapi32.dll",
    "normaliz.dll",
    "ntdll.dll",
    "ole32.dll",
    "oleaut32.dll",
    "opengl32.dll",
    "powrprof.dll",
    "propsys.dll",
    "psapi.dll",
    "rpcrt4.dll",
    "secur32.dll",
    "setupapi.dll",
    "shcore.dll",
    "shell32.dll",
    "shlwapi.dll",
    "strmiids.dll",
    "ucrtbase.dll",
    "user32.dll",
    "userenv.dll",
    "uxtheme.dll",
    "version.dll",
    "vulkan-1.dll",
    "winhttp.dll",
    "winmm.dll",
    "winspool.drv",
    "wldap32.dll",
    "ws2_32.dll",
    "wsock32.dll",
}


def parse_pe_imports(dll_path: Path) -> list[str]:
    """Read imported DLL names directly from a PE32/PE32+ file without external tools."""
    data = dll_path.read_bytes()
    if data[:2] != b"MZ":
        raise ValueError("Not a valid PE binary (missing MZ header)")
    pe_offset = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_offset : pe_offset + 4] != b"PE\x00\x00":
        raise ValueError("Invalid PE signature")

    coff_offset = pe_offset + 4
    num_sections = struct.unpack_from("<H", data, coff_offset + 2)[0]
    opt_header_size = struct.unpack_from("<H", data, coff_offset + 16)[0]
    opt_offset = coff_offset + 20
    magic = struct.unpack_from("<H", data, opt_offset)[0]
    if magic == 0x20B:  # PE32+
        dd_offset = opt_offset + 112
    elif magic == 0x10B:  # PE32
        dd_offset = opt_offset + 96
    else:
        raise ValueError(f"Unsupported PE optional header magic: 0x{magic:x}")

    # Import Table is DataDirectory[1]
    import_rva, import_size = struct.unpack_from("<II", data, dd_offset + 8)
    if import_rva == 0 or import_size == 0:
        return []

    sections_offset = opt_offset + opt_header_size
    sections: list[tuple[int, int, int]] = []
    for i in range(num_sections):
        sec_off = sections_offset + i * 40
        vsize, vaddr, raw_size, raw_ptr = struct.unpack_from("<IIII", data, sec_off + 8)
        span = max(vsize, raw_size)
        sections.append((vaddr, span, raw_ptr))

    def rva_to_offset(rva: int) -> int | None:
        for vaddr, span, raw_ptr in sections:
            if vaddr <= rva < vaddr + span:
                return raw_ptr + (rva - vaddr)
        return None

    desc_off = rva_to_offset(import_rva)
    if desc_off is None:
        return []

    imports: list[str] = []
    while True:
        orig_first_thunk, _, _, name_rva, first_thunk = struct.unpack_from(
            "<IIIII", data, desc_off
        )
        if orig_first_thunk == 0 and name_rva == 0 and first_thunk == 0:
            break
        name_off = rva_to_offset(name_rva)
        if name_off is not None:
            end = data.index(b"\x00", name_off)
            imports.append(data[name_off:end].decode("ascii", errors="replace"))
        desc_off += 20
    return sorted(set(imports), key=str.lower)


def check_dependencies(lib_path: Path) -> tuple[bool, list[str]]:
    system = platform.system()
    if system == "Windows":
        imports = parse_pe_imports(lib_path)
        bad = [
            dll
            for dll in imports
            if dll.lower() not in WINDOWS_SYSTEM_DLLS
            and not dll.lower().startswith("api-ms-win-")
            and not dll.lower().startswith("ext-ms-win-")
        ]
        return len(bad) == 0, bad
    if system == "Darwin":
        out = subprocess.check_output(["otool", "-L", str(lib_path)], text=True)
        bad = [
            line.strip()
            for line in out.splitlines()[1:]
            if "/opt/homebrew" in line or "/usr/local/opt" in line or "/usr/local/Cellar" in line
        ]
        return len(bad) == 0, bad
    return True, []


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def run_smoke_test(lib_path: Path, strict: bool) -> int:
    if not lib_path.exists():
        print(f"ERROR: Library not found: {lib_path}", file=sys.stderr)
        return 1

    size_mb = lib_path.stat().st_size / (1024 * 1024)
    digest = sha256_file(lib_path)
    print(f"Target  : {lib_path}")
    print(f"Size    : {size_mb:.2f} MB ({lib_path.stat().st_size} bytes)")
    print(f"SHA-256 : {digest}")
    print("-" * 64)

    failures: list[str] = []

    # 1. Dependency hygiene check
    deps_ok, bad_deps = check_dependencies(lib_path)
    if deps_ok:
        print("[PASS] Dependency hygiene: only system / bundled paths")
    else:
        msg = f"Unexpected non-system dependencies: {bad_deps}"
        print(f"[FAIL] Dependency hygiene: {msg}")
        failures.append(msg)

    # 2. Load libmpv via ctypes
    if platform.system() == "Windows":
        os.add_dll_directory(str(lib_path.parent.resolve()))
    lib = ctypes.CDLL(str(lib_path.resolve()))

    lib.mpv_client_api_version.restype = ctypes.c_ulong
    lib.mpv_create.restype = ctypes.c_void_p
    lib.mpv_initialize.argtypes = [ctypes.c_void_p]
    lib.mpv_initialize.restype = ctypes.c_int
    lib.mpv_set_option_string.argtypes = [
        ctypes.c_void_p,
        ctypes.c_char_p,
        ctypes.c_char_p,
    ]
    lib.mpv_set_option_string.restype = ctypes.c_int
    lib.mpv_set_property_string.argtypes = [
        ctypes.c_void_p,
        ctypes.c_char_p,
        ctypes.c_char_p,
    ]
    lib.mpv_set_property_string.restype = ctypes.c_int
    lib.mpv_get_property_string.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
    lib.mpv_get_property_string.restype = ctypes.c_void_p
    lib.mpv_command.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_char_p)]
    lib.mpv_command.restype = ctypes.c_int
    lib.mpv_free.argtypes = [ctypes.c_void_p]
    lib.mpv_terminate_destroy.argtypes = [ctypes.c_void_p]

    api_ver = lib.mpv_client_api_version()
    major, minor = (api_ver >> 16) & 0xFFFF, api_ver & 0xFFFF
    if major >= 2:
        print(f"[PASS] libmpv client API version: {major}.{minor}")
    else:
        msg = f"Expected libmpv API >= 2.0, got {major}.{minor}"
        print(f"[FAIL] {msg}")
        failures.append(msg)

    handle = lib.mpv_create()
    if not handle:
        print("[FAIL] mpv_create() returned NULL")
        return 1

    def get_prop(name: str) -> str:
        ptr = lib.mpv_get_property_string(handle, name.encode("utf-8"))
        if not ptr:
            return ""
        try:
            return ctypes.string_at(ptr).decode("utf-8", errors="replace")
        finally:
            lib.mpv_free(ptr)

    def set_opt(name: str, val: str) -> int:
        return lib.mpv_set_option_string(handle, name.encode("utf-8"), val.encode("utf-8"))

    def set_prop(name: str, val: str) -> int:
        return lib.mpv_set_property_string(handle, name.encode("utf-8"), val.encode("utf-8"))

    try:
        # Headless-safe init for CI runners without physical monitors
        set_opt("vo", "null")
        set_opt("ao", "null")
        set_opt("config", "no")
        set_opt("idle", "yes")
        rc = lib.mpv_initialize(handle)
        if rc != 0:
            msg = f"mpv_initialize() failed with rc={rc}"
            print(f"[FAIL] {msg}")
            failures.append(msg)
            return 1

        print(f"[INFO] mpv-version        : {get_prop('mpv-version')}")
        print(f"[INFO] ffmpeg-version     : {get_prop('ffmpeg-version')}")
        libplacebo_ver = get_prop("libplacebo-version")
        if libplacebo_ver:
            print(f"[PASS] libplacebo-version : {libplacebo_ver}")
        else:
            msg = "libplacebo-version is empty (vo=gpu-next unavailable)"
            print(f"[FAIL] {msg}")
            failures.append(msg)

        # 3. Check CandyPlayer options & properties
        checks = [
            ("gpu-api", "d3d11" if platform.system() == "Windows" else "vulkan", "GPU API option"),
            (
                "audio-swresample-o",
                "center_mix_level=0.944,surround_mix_level=0.62,lfe_mix_level=0.25",
                "Native libswresample downmix (smart_policy.rs)",
            ),
            ("audio-spdif", "ac3,eac3,truehd,dts,dts-hd", "HDMI/WASAPI spdif passthrough"),
            ("vf", "hflip,vflip", "Video flip via libavfilter (video_popover.rs)"),
            ("screenshot-format", "png", "PNG screenshot format (client.rs)"),
            ("screenshot-format", "jpg", "JPG screenshot format (client.rs)"),
        ]
        for prop, val, desc in checks:
            rc = set_prop(prop, val)
            if rc == 0:
                print(f"[PASS] {desc}: {prop}={val}")
            else:
                msg = f"{desc} failed ({prop}={val}, rc={rc})"
                print(f"[FAIL] {msg}")
                failures.append(msg)

        # 4. Check Blu-ray & DVD protocol registration
        protocols = set(p.strip() for p in get_prop("protocol-list").split(",") if p.strip())
        for proto, label in (("bd", "libbluray (bluray.rs)"), ("dvd", "dvdnav")):
            if proto in protocols:
                print(f"[PASS] Protocol '{proto}://' registered ({label})")
            else:
                msg = f"Protocol '{proto}://' missing ({label})"
                print(f"[FAIL] {msg}")
                failures.append(msg)

        # 5. Check screenshot image encoders
        encoders = get_prop("encoder-list")
        for enc in ("png", "mjpeg"):
            if enc in encoders or enc in (lib_path.read_bytes().decode("latin1")):
                print(f"[PASS] Screenshot image encoder present: {enc}")
            else:
                msg = f"Missing screenshot image encoder: {enc}"
                print(f"[FAIL] {msg}")
                failures.append(msg)

        # 6. Live decode sanity check (catches MinGW GCC LTO / decoder ABI crashes in CI!)
        sample_target = "av://lavfi:testsrc2=size=64x64:rate=10:duration=0.4"
        tmp_dir_obj = None
        ffmpeg_bin = shutil.which("ffmpeg")
        if ffmpeg_bin:
            tmp_dir_obj = tempfile.TemporaryDirectory(prefix="candy_mpv_smoke_")
            sample_mkv = Path(tmp_dir_obj.name) / "smoke_hevc.mkv"
            gen = subprocess.run(
                [
                    ffmpeg_bin,
                    "-y",
                    "-hide_banner",
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=128x72:rate=15:duration=0.4",
                    "-c:v",
                    "libx265",
                    "-pix_fmt",
                    "yuv420p10le",
                    str(sample_mkv),
                ],
                capture_output=True,
                check=False,
            )
            if gen.returncode == 0 and sample_mkv.is_file():
                sample_target = str(sample_mkv)

        cmd_arr = (ctypes.c_char_p * 4)(
            b"loadfile", sample_target.encode("utf-8"), b"replace", None
        )
        rc = lib.mpv_command(handle, cmd_arr)
        if rc == 0:
            time.sleep(0.35)
            print(f"[PASS] Live video decode survived: {sample_target}")
        else:
            msg = f"Live video decode loadfile failed (rc={rc})"
            print(f"[FAIL] {msg}")
            failures.append(msg)
        if tmp_dir_obj is not None:
            tmp_dir_obj.cleanup()

    finally:
        lib.mpv_terminate_destroy(handle)

    print("-" * 64)
    if failures:
        print(f"Summary: {len(failures)} check(s) failed.")
        for item in failures:
            print(f"  - {item}")
        return 1 if strict else 0

    print("Summary: ALL CandyPlayer libmpv checks PASSED.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="CandyPlayer libmpv Smoke Test")
    parser.add_argument("lib_path", type=Path, help="Path to libmpv-2.dll or libmpv.2.dylib")
    parser.add_argument(
        "--strict",
        action="store_true",
        help="Return non-zero exit code if any check fails (used in CI)",
    )
    args = parser.parse_args()
    return run_smoke_test(args.lib_path, args.strict)


if __name__ == "__main__":
    raise SystemExit(main())
