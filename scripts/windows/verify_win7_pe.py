#!/usr/bin/env python3
"""Pure-Python PE32+ Windows 7 SP1 x64 compatibility auditor.

Parses PE headers and the static Import Directory Table directly (zero external packages)
to verify that an executable/DLL can launch natively on a stock Windows 7 SP1 x64 installation:
  - Machine == AMD64 (0x8664)
  - Subsystem version <= 6.1 (Windows 7 / Vista)
  - Zero forbidden Win8+/Win10+ DLLs (dcomp, d3d12, shcore, bcryptprimitives, api-ms-win-crt-*, vcruntime140*, ucrtbase)
  - Zero un-thunked Win8+/Win10+ kernel32/user32/ntdll static API imports
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

IMAGE_FILE_MACHINE_AMD64 = 0x8664
IMAGE_SUBSYSTEM_WINDOWS_GUI = 2
IMAGE_SUBSYSTEM_WINDOWS_CUI = 3

# Stock Windows 7 SP1 x64 System32 DLL allowlist (lowercase).
# Any static import outside this set (e.g. ucrtbase.dll, libwinpthread-1.dll, d3dcompiler_47.dll,
# vulkan-1.dll, api-ms-win-*) will fail to load on a clean Windows 7 SP1 machine.
WIN7_SP1_SYSTEM_DLLS = {
    "advapi32.dll",
    "avrt.dll",
    "bcrypt.dll",
    "cfgmgr32.dll",
    "clbcatq.dll",
    "comctl32.dll",
    "comdlg32.dll",
    "crypt32.dll",
    "cryptbase.dll",
    "cryptsp.dll",
    "d2d1.dll",
    "d3d11.dll",
    "d3d9.dll",
    "dbghelp.dll",
    "dnsapi.dll",
    "dsound.dll",
    "dwmapi.dll",
    "dwrite.dll",
    "dxgi.dll",
    "dxva2.dll",
    "gdi32.dll",
    "gdiplus.dll",
    "glu32.dll",
    "hid.dll",
    "imagehlp.dll",
    "imm32.dll",
    "iphlpapi.dll",
    "kernel32.dll",
    "kernelbase.dll",
    "ksuser.dll",
    "mfplat.dll",
    "mmdevapi.dll",
    "mpr.dll",
    "msacm32.dll",
    "msimg32.dll",
    "msvcrt.dll",
    "mswsock.dll",
    "ncrypt.dll",
    "netapi32.dll",
    "normaliz.dll",
    "ntdll.dll",
    "ole32.dll",
    "oleacc.dll",
    "oleaut32.dll",
    "opengl32.dll",
    "powrprof.dll",
    "propsys.dll",
    "psapi.dll",
    "quartz.dll",
    "rpcrt4.dll",
    "secur32.dll",
    "setupapi.dll",
    "shell32.dll",
    "shlwapi.dll",
    "sspicli.dll",
    "uiautomationcore.dll",
    "urlmon.dll",
    "user32.dll",
    "userenv.dll",
    "usp10.dll",
    "uxtheme.dll",
    "version.dll",
    "windowscodecs.dll",
    "winhttp.dll",
    "wininet.dll",
    "winmm.dll",
    "winspool.drv",
    "wldap32.dll",
    "ws2_32.dll",
    "wtsapi32.dll",
}

ALLOWED_DELAYLOAD_DLLS = {
    # Redirected transparently to System32\ole32.dll on Win7 SP1 via combase_compat.rs
    "combase.dll",
}

FORBIDDEN_DLL_PREFIXES = (
    "api-ms-win-crt-",
    "api-ms-win-core-synch-l1-2-",
    "api-ms-win-core-com-",
    "api-ms-win-core-path-",
    "api-ms-win-core-winrt-",
    "ext-ms-win-",
    "vcruntime140",
    "msvcp140",
)

FORBIDDEN_DLLS = {
    "ucrtbase.dll",
    "bcryptprimitives.dll",
    "combase.dll",
    "dcomp.dll",
    "d3d12.dll",
    "shcore.dll",
    "webview2loader.dll",
    "icu.dll",
    "icuuc.dll",
    "icuin.dll",
    "windows.ui.dll",
    "d3dcompiler_47.dll",
    "vulkan-1.dll",
    "libwinpthread-1.dll",
}

FORBIDDEN_FUNCTIONS = {
    # Win8+ / Win8.1+ / Win10+ APIs that must be thunked by YY-Thunks or loaded dynamically
    "GetSystemTimePreciseAsFileTime",
    "WaitOnAddress",
    "WakeByAddressSingle",
    "WakeByAddressAll",
    "ProcessPrng",
    "GetDpiForWindow",
    "GetDpiForSystem",
    "GetDpiForMonitor",
    "GetSystemMetricsForDpi",
    "AdjustWindowRectExForDpi",
    "EnableNonClientDpiScaling",
    "SetProcessDpiAwareness",
    "SetProcessDpiAwarenessContext",
    "GetThreadDpiAwarenessContext",
    "AreDpiAwarenessContextsEqual",
    "SetThreadDescription",
    "GetThreadDescription",
    "DiscardVirtualMemory",
    "PrefetchVirtualMemory",
    "CopyFile2",
    "CreateFile2",
    "GetCurrentThreadStackLimits",
    "PathCchCanonicalizeEx",
    "CreateDXGIFactory2",
    "SetDefaultDllDirectories",
    "AddDllDirectory",
    "RemoveDllDirectory",
    "BCryptHash",
    "D3D11On12CreateDevice",
    "RoInitialize",
    "CoIncrementMTAUsage",
    "GetCurrentProcessToken",
}


def read_cstr(data: bytes, offset: int) -> str:
    end = data.find(b"\x00", offset)
    if end == -1:
        end = len(data)
    return data[offset:end].decode("ascii", errors="replace")


def rva_to_offset(rva: int, sections: list[tuple[int, int, int, int]]) -> int | None:
    for vaddr, vsize, raw_ptr, raw_size in sections:
        if vaddr <= rva < vaddr + max(vsize, raw_size):
            rel = rva - vaddr
            if rel >= raw_size:
                return None
            return raw_ptr + rel
    return None


def audit_pe(path: Path, expect_gui: bool, strict: bool) -> int:
    data = path.read_bytes()
    if len(data) < 0x40 or data[:2] != b"MZ":
        print(f"ERROR: {path} is not a valid MZ/PE binary", file=sys.stderr)
        return 2

    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    if pe_off + 24 > len(data) or data[pe_off : pe_off + 4] != b"PE\x00\x00":
        print(f"ERROR: {path} missing or out-of-bounds PE signature", file=sys.stderr)
        return 2

    coff_off = pe_off + 4
    machine, num_sections, _, _, _, opt_size, _ = struct.unpack_from("<HHIIIHH", data, coff_off)
    opt_off = coff_off + 20
    if opt_off + 112 > len(data) or opt_off + opt_size + num_sections * 40 > len(data):
        print(f"ERROR: {path} truncated optional header or section table", file=sys.stderr)
        return 2

    magic = struct.unpack_from("<H", data, opt_off)[0]
    if magic != 0x20B:
        print(f"ERROR: {path} is not PE32+ (magic=0x{magic:x})", file=sys.stderr)
        return 2

    maj_os, min_os = struct.unpack_from("<HH", data, opt_off + 40)
    maj_sub, min_sub = struct.unpack_from("<HH", data, opt_off + 48)
    subsystem = struct.unpack_from("<H", data, opt_off + 68)[0]
    num_rvas = struct.unpack_from("<I", data, opt_off + 108)[0]
    dd_off = opt_off + 112

    def data_dir(idx: int) -> tuple[int, int]:
        if num_rvas > idx and dd_off + (idx + 1) * 8 <= len(data):
            return struct.unpack_from("<II", data, dd_off + idx * 8)
        return (0, 0)

    import_rva, import_size = data_dir(1)
    rsrc_rva, rsrc_size = data_dir(2)
    delay_rva, delay_size = data_dir(13)

    sec_off = opt_off + opt_size
    sections: list[tuple[int, int, int, int]] = []
    for i in range(num_sections):
        entry = sec_off + i * 40
        vsize, vaddr, raw_size, raw_ptr = struct.unpack_from("<IIII", data, entry + 8)
        sections.append((vaddr, vsize, raw_ptr, raw_size))

    rsrc_types: set[int] = set()
    if rsrc_rva and rsrc_size:
        rsrc_off = rva_to_offset(rsrc_rva, sections)
        if rsrc_off is not None and rsrc_off + 16 <= len(data):
            num_named, num_id = struct.unpack_from("<HH", data, rsrc_off + 12)
            entry_base = rsrc_off + 16
            for idx in range(num_named + num_id):
                e_off = entry_base + idx * 8
                if e_off + 8 > len(data):
                    break
                name_or_id, _ = struct.unpack_from("<II", data, e_off)
                if not (name_or_id & 0x80000000):
                    rsrc_types.add(name_or_id)

    violations: list[str] = []
    imports: dict[str, list[str]] = {}
    if import_rva and import_size:
        desc_off = rva_to_offset(import_rva, sections)
        if desc_off is None:
            violations.append(f"Unmappable non-zero Import Directory RVA 0x{import_rva:X}")
        else:
            while desc_off + 20 <= len(data):
                orig_first_thunk, _, _, name_rva, first_thunk = struct.unpack_from(
                    "<IIIII", data, desc_off
                )
                if orig_first_thunk == 0 and name_rva == 0 and first_thunk == 0:
                    break
                name_off = rva_to_offset(name_rva, sections)
                dll_name = read_cstr(data, name_off) if name_off is not None else "<unknown>"
                thunk_rva = orig_first_thunk or first_thunk
                thunk_off = rva_to_offset(thunk_rva, sections)
                funcs: list[str] = []
                if thunk_off is not None:
                    while thunk_off + 8 <= len(data):
                        val = struct.unpack_from("<Q", data, thunk_off)[0]
                        if val == 0:
                            break
                        if val & (1 << 63):
                            funcs.append(f"#ord_{val & 0xFFFF}")
                        else:
                            hint_off = rva_to_offset(val & 0x7FFFFFFF, sections)
                            if hint_off is not None and hint_off + 2 < len(data):
                                funcs.append(read_cstr(data, hint_off + 2))
                        thunk_off += 8
                imports.setdefault(dll_name.lower(), []).extend(funcs)
                desc_off += 20

    delay_dlls: list[str] = []
    if delay_rva and delay_size:
        d_off = rva_to_offset(delay_rva, sections)
        if d_off is None:
            violations.append(f"Unmappable non-zero Delay-Load Directory RVA 0x{delay_rva:X}")
        else:
            while d_off + 32 <= len(data):
                gr_attrs, rva_dll_name, _, _, _, _, _, _ = struct.unpack_from("<IIIIIIII", data, d_off)
                if gr_attrs == 0 and rva_dll_name == 0:
                    break
                if rva_dll_name:
                    name_off = rva_to_offset(rva_dll_name, sections)
                    if name_off is not None:
                        delay_dlls.append(read_cstr(data, name_off).lower())
                d_off += 32

    print(f"=== PE Win7 Compatibility Audit: {path.name} ===")
    print(f"  Machine       : 0x{machine:04X} ({'AMD64' if machine == IMAGE_FILE_MACHINE_AMD64 else 'OTHER'})")
    print(f"  OS Version    : {maj_os}.{min_os:02d}")
    print(f"  Subsystem     : {subsystem} (version {maj_sub}.{min_sub:02d})")
    print(f"  PE Resources  : {sorted(rsrc_types)} (14=GROUP_ICON, 16=VERSION, 24=MANIFEST)")
    print(f"  Imported DLLs : {len(imports)}")
    for dll in sorted(imports, key=str.lower):
        print(f"    - {dll} ({len(imports[dll])} symbols)")
    if delay_dlls:
        print(f"  Delay-Load    : {sorted(set(delay_dlls))}")

    if machine != IMAGE_FILE_MACHINE_AMD64:
        violations.append(f"Expected AMD64 (0x8664), got 0x{machine:04X}")
    if expect_gui and subsystem != IMAGE_SUBSYSTEM_WINDOWS_GUI:
        violations.append(f"Expected WINDOWS_GUI subsystem (2), got {subsystem}")
    if expect_gui:
        for req_id, req_name in ((14, "RT_GROUP_ICON"), (16, "RT_VERSION"), (24, "RT_MANIFEST")):
            if req_id not in rsrc_types:
                violations.append(f"Missing required GUI PE resource: {req_name} (ID {req_id})")
    if (maj_sub, min_sub) > (6, 1):
        violations.append(f"Subsystem version {maj_sub}.{min_sub:02d} exceeds Windows 7 (6.01)")

    for dll, funcs in imports.items():
        low = dll.lower()
        if low in FORBIDDEN_DLLS or any(low.startswith(p) for p in FORBIDDEN_DLL_PREFIXES):
            violations.append(f"Forbidden non-Win7 DLL import: {dll}")
        elif low not in WIN7_SP1_SYSTEM_DLLS:
            violations.append(f"Unlisted non-stock Win7 SP1 DLL import: {dll}")
        for fn in funcs:
            if fn in FORBIDDEN_FUNCTIONS:
                violations.append(f"Forbidden Win8+/Win10+ symbol import: {dll}!{fn}")

    for ddll in sorted(set(delay_dlls)):
        if ddll not in WIN7_SP1_SYSTEM_DLLS and ddll not in ALLOWED_DELAYLOAD_DLLS:
            violations.append(f"Unexpected non-Win7 delay-load DLL: {ddll}")

    if violations:
        print("\nWin7 Compatibility Violations:")
        for v in violations:
            print(f"  [!] {v}")
        return 1 if strict else 0

    print("\nPASS: Binary meets Windows 7 SP1 x64 PE subsystem, resources, and static/delay import rules.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Audit PE32+ binary for Windows 7 SP1 x64 compatibility")
    parser.add_argument("binary", type=Path, help="Path to .exe or .dll")
    parser.add_argument("--gui", action="store_true", help="Require WINDOWS_GUI subsystem (2)")
    parser.add_argument(
        "--advisory",
        action="store_true",
        help="Report violations without failing exit code (useful for third-party DLL inspection)",
    )
    args = parser.parse_args()
    return audit_pe(args.binary, expect_gui=args.gui, strict=not args.advisory)


if __name__ == "__main__":
    raise SystemExit(main())
