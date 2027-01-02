/*
 * CandyPlayer Windows 7 SP1 ~ Windows 11 Link-Time Compatibility Shims for libmpv-2.dll.
 *
 * Purpose:
 *   Upstream mpv v0.40+ hardcodes `_WIN32_WINNT=0x0A00` and references a handful of
 *   Win8/Win8.1/Win10 Win32 symbols (`CreateFile2`, `GetDpiForMonitor`,
 *   `AdjustWindowRectExForDpi`, `GetSystemMetricsForDpi`, `PathAllocCanonicalize`,
 *   `PathAllocCombine`, `PathCchRemoveFileSpec`, `GetSystemTimePreciseAsFileTime`).
 *
 * Design:
 *   - Zero modification to mpv / FFmpeg / libplacebo source code.
 *   - Only depends on stock Win7 SP1 `kernel32.dll` (resolves `user32.dll`, `gdi32.dll`,
 *     `shcore.dll`, and `api-ms-win-core-path-l1-1-0.dll` dynamically at runtime).
 *   - On Windows 8 / 8.1 / 10 / 11: forwards 1:1 to the real OS implementation.
 *   - On Windows 7 SP1: falls back cleanly to the equivalent Win7 SP1 Win32 APIs.
 *   - Exports both `Func` and `__imp_Func` so MinGW-w64 `ld.bfd` resolves both direct
 *     and `DECLSPEC_IMPORT` references without emitting forbidden Win8+/10+ PE imports.
 */

#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0601
#endif
#ifndef WINVER
#define WINVER 0x0601
#endif
#define WIN32_LEAN_AND_MEAN

#include <stddef.h>
#include <stdint.h>
#include <windows.h>

#pragma GCC diagnostic ignored "-Wattributes"

typedef struct candy_CREATEFILE2_EXTENDED_PARAMETERS {
    DWORD dwSize;
    DWORD dwFileAttributes;
    DWORD dwFileFlags;
    DWORD dwSecurityQosFlags;
    LPSECURITY_ATTRIBUTES lpSecurityAttributes;
    HANDLE hTemplateFile;
} candy_CREATEFILE2_EXTENDED_PARAMETERS;

/* PathCch flags from Windows SDK pathcch.h */
#define CANDY_PATHCCH_ALLOW_LONG_PATHS 0x00000001UL

/* Cached dynamic proc lookup helper (uses (void*)1 as "checked & unavailable" sentinel). */
static void *candy_resolve_proc(void *volatile *slot, const wchar_t *dll_name, const char *proc_name, int allow_load) {
    void *cached = *slot;
    if (cached != NULL) {
        return (cached == (void *)(intptr_t)1) ? NULL : cached;
    }
    HMODULE mod = GetModuleHandleW(dll_name);
    if (!mod && allow_load) {
        mod = LoadLibraryW(dll_name);
    }
    void *fn = mod ? (void *)(uintptr_t)GetProcAddress(mod, proc_name) : NULL;
    void *store = fn ? fn : (void *)(intptr_t)1;
    InterlockedCompareExchangePointer(slot, store, NULL);
    return fn;
}

static size_t candy_wlen(const wchar_t *s) {
    size_t n = 0;
    if (!s) return 0;
    while (s[n] != L'\0') n++;
    return n;
}

/* --------------------------------------------------------------------------
 * 1. kernel32!CreateFile2 (Win8+)
 * -------------------------------------------------------------------------- */
typedef HANDLE(WINAPI *pfn_CreateFile2)(
    LPCWSTR, DWORD, DWORD, DWORD, candy_CREATEFILE2_EXTENDED_PARAMETERS *);
static void *volatile g_CreateFile2 = NULL;

HANDLE WINAPI candy_shim_CreateFile2(
    LPCWSTR lpFileName,
    DWORD dwDesiredAccess,
    DWORD dwShareMode,
    DWORD dwCreationDisposition,
    candy_CREATEFILE2_EXTENDED_PARAMETERS *pCreateExParams) {
    pfn_CreateFile2 real_fn = (pfn_CreateFile2)candy_resolve_proc(
        &g_CreateFile2, L"kernel32.dll", "CreateFile2", 0);
    if (real_fn) {
        return real_fn(lpFileName, dwDesiredAccess, dwShareMode, dwCreationDisposition, pCreateExParams);
    }
    DWORD flags = FILE_ATTRIBUTE_NORMAL;
    LPSECURITY_ATTRIBUTES sec = NULL;
    HANDLE tmpl = NULL;
    if (pCreateExParams && pCreateExParams->dwSize >= sizeof(*pCreateExParams)) {
        flags = pCreateExParams->dwFileAttributes
              | pCreateExParams->dwFileFlags
              | pCreateExParams->dwSecurityQosFlags;
        sec = pCreateExParams->lpSecurityAttributes;
        tmpl = pCreateExParams->hTemplateFile;
    }
    return CreateFileW(lpFileName, dwDesiredAccess, dwShareMode, sec, dwCreationDisposition, flags, tmpl);
}
HANDLE WINAPI CreateFile2(
    LPCWSTR, DWORD, DWORD, DWORD, candy_CREATEFILE2_EXTENDED_PARAMETERS *)
    __attribute__((alias("candy_shim_CreateFile2")));
void *const __imp_CreateFile2 = (void *)&candy_shim_CreateFile2;

/* --------------------------------------------------------------------------
 * 2. kernel32!GetSystemTimePreciseAsFileTime (Win8+)
 * -------------------------------------------------------------------------- */
typedef void(WINAPI *pfn_GetSystemTimePreciseAsFileTime)(LPFILETIME);
static void *volatile g_GetSystemTimePreciseAsFileTime = NULL;

void WINAPI candy_shim_GetSystemTimePreciseAsFileTime(LPFILETIME lpSystemTimeAsFileTime) {
    pfn_GetSystemTimePreciseAsFileTime real_fn =
        (pfn_GetSystemTimePreciseAsFileTime)candy_resolve_proc(
            &g_GetSystemTimePreciseAsFileTime, L"kernel32.dll", "GetSystemTimePreciseAsFileTime", 0);
    if (real_fn) {
        real_fn(lpSystemTimeAsFileTime);
        return;
    }
    GetSystemTimeAsFileTime(lpSystemTimeAsFileTime);
}
void WINAPI GetSystemTimePreciseAsFileTime(LPFILETIME)
    __attribute__((alias("candy_shim_GetSystemTimePreciseAsFileTime")));
void *const __imp_GetSystemTimePreciseAsFileTime =
    (void *)&candy_shim_GetSystemTimePreciseAsFileTime;

/* --------------------------------------------------------------------------
 * 3. shcore!GetDpiForMonitor (Win8.1+)
 * -------------------------------------------------------------------------- */
typedef HRESULT(WINAPI *pfn_GetDpiForMonitor)(HMONITOR, int, UINT *, UINT *);
typedef HDC(WINAPI *pfn_GetDC)(HWND);
typedef int(WINAPI *pfn_ReleaseDC)(HWND, HDC);
typedef int(WINAPI *pfn_GetDeviceCaps)(HDC, int);
static void *volatile g_GetDpiForMonitor = NULL;
static void *volatile g_GetDC = NULL;
static void *volatile g_ReleaseDC = NULL;
static void *volatile g_GetDeviceCaps = NULL;

static void candy_system_dpi(UINT *out_x, UINT *out_y) {
    UINT x = 96, y = 96;
    pfn_GetDC fn_get_dc = (pfn_GetDC)candy_resolve_proc(&g_GetDC, L"user32.dll", "GetDC", 1);
    pfn_ReleaseDC fn_rel_dc = (pfn_ReleaseDC)candy_resolve_proc(&g_ReleaseDC, L"user32.dll", "ReleaseDC", 1);
    pfn_GetDeviceCaps fn_caps = (pfn_GetDeviceCaps)candy_resolve_proc(&g_GetDeviceCaps, L"gdi32.dll", "GetDeviceCaps", 1);
    if (fn_get_dc && fn_rel_dc && fn_caps) {
        HDC hdc = fn_get_dc(NULL);
        if (hdc) {
            int dx = fn_caps(hdc, 88 /* LOGPIXELSX */);
            int dy = fn_caps(hdc, 90 /* LOGPIXELSY */);
            if (dx > 0) x = (UINT)dx;
            if (dy > 0) y = (UINT)dy;
            fn_rel_dc(NULL, hdc);
        }
    }
    if (out_x) *out_x = x;
    if (out_y) *out_y = y;
}

HRESULT WINAPI candy_shim_GetDpiForMonitor(HMONITOR hmonitor, int dpiType, UINT *dpiX, UINT *dpiY) {
    pfn_GetDpiForMonitor real_fn = (pfn_GetDpiForMonitor)candy_resolve_proc(
        &g_GetDpiForMonitor, L"shcore.dll", "GetDpiForMonitor", 1);
    if (real_fn) {
        return real_fn(hmonitor, dpiType, dpiX, dpiY);
    }
    if (!dpiX || !dpiY) {
        return E_INVALIDARG;
    }
    candy_system_dpi(dpiX, dpiY);
    return S_OK;
}
HRESULT WINAPI GetDpiForMonitor(HMONITOR, int, UINT *, UINT *)
    __attribute__((alias("candy_shim_GetDpiForMonitor")));
void *const __imp_GetDpiForMonitor = (void *)&candy_shim_GetDpiForMonitor;

/* --------------------------------------------------------------------------
 * 4. user32!GetSystemMetricsForDpi (Win10 1607+)
 * -------------------------------------------------------------------------- */
typedef int(WINAPI *pfn_GetSystemMetricsForDpi)(int, UINT);
typedef int(WINAPI *pfn_GetSystemMetrics)(int);
static void *volatile g_GetSystemMetricsForDpi = NULL;
static void *volatile g_GetSystemMetrics = NULL;

int WINAPI candy_shim_GetSystemMetricsForDpi(int nIndex, UINT dpi) {
    pfn_GetSystemMetricsForDpi real_fn = (pfn_GetSystemMetricsForDpi)candy_resolve_proc(
        &g_GetSystemMetricsForDpi, L"user32.dll", "GetSystemMetricsForDpi", 1);
    if (real_fn) {
        return real_fn(nIndex, dpi);
    }
    pfn_GetSystemMetrics fallback = (pfn_GetSystemMetrics)candy_resolve_proc(
        &g_GetSystemMetrics, L"user32.dll", "GetSystemMetrics", 1);
    return fallback ? fallback(nIndex) : 0;
}
int WINAPI GetSystemMetricsForDpi(int, UINT)
    __attribute__((alias("candy_shim_GetSystemMetricsForDpi")));
void *const __imp_GetSystemMetricsForDpi = (void *)&candy_shim_GetSystemMetricsForDpi;

/* --------------------------------------------------------------------------
 * 5. user32!AdjustWindowRectExForDpi (Win10 1607+)
 * -------------------------------------------------------------------------- */
typedef BOOL(WINAPI *pfn_AdjustWindowRectExForDpi)(LPRECT, DWORD, BOOL, DWORD, UINT);
typedef BOOL(WINAPI *pfn_AdjustWindowRectEx)(LPRECT, DWORD, BOOL, DWORD);
static void *volatile g_AdjustWindowRectExForDpi = NULL;
static void *volatile g_AdjustWindowRectEx = NULL;

BOOL WINAPI candy_shim_AdjustWindowRectExForDpi(
    LPRECT lpRect, DWORD dwStyle, BOOL bMenu, DWORD dwExStyle, UINT dpi) {
    pfn_AdjustWindowRectExForDpi real_fn = (pfn_AdjustWindowRectExForDpi)candy_resolve_proc(
        &g_AdjustWindowRectExForDpi, L"user32.dll", "AdjustWindowRectExForDpi", 1);
    if (real_fn) {
        return real_fn(lpRect, dwStyle, bMenu, dwExStyle, dpi);
    }
    pfn_AdjustWindowRectEx fallback = (pfn_AdjustWindowRectEx)candy_resolve_proc(
        &g_AdjustWindowRectEx, L"user32.dll", "AdjustWindowRectEx", 1);
    return fallback ? fallback(lpRect, dwStyle, bMenu, dwExStyle) : FALSE;
}
BOOL WINAPI AdjustWindowRectExForDpi(LPRECT, DWORD, BOOL, DWORD, UINT)
    __attribute__((alias("candy_shim_AdjustWindowRectExForDpi")));
void *const __imp_AdjustWindowRectExForDpi = (void *)&candy_shim_AdjustWindowRectExForDpi;

/* --------------------------------------------------------------------------
 * 6–8. PathCch APIs (Win8+ api-ms-win-core-path-l1-1-0.dll / kernelbase.dll)
 *   - PathAllocCanonicalize
 *   - PathAllocCombine
 *   - PathCchRemoveFileSpec
 * -------------------------------------------------------------------------- */
typedef HRESULT(WINAPI *pfn_PathAllocCanonicalize)(LPCWSTR, ULONG, LPWSTR *);
typedef HRESULT(WINAPI *pfn_PathAllocCombine)(LPCWSTR, LPCWSTR, ULONG, LPWSTR *);
typedef HRESULT(WINAPI *pfn_PathCchRemoveFileSpec)(LPWSTR, size_t);
static void *volatile g_PathAllocCanonicalize = NULL;
static void *volatile g_PathAllocCombine = NULL;
static void *volatile g_PathCchRemoveFileSpec = NULL;

static int candy_is_sep(wchar_t c) {
    return c == L'\\' || c == L'/';
}

static size_t candy_root_prefix_len(const wchar_t *p, size_t len) {
    /* \\?\ or \\.\ extended prefix */
    if (len >= 4 && candy_is_sep(p[0]) && candy_is_sep(p[1])
        && (p[2] == L'?' || p[2] == L'.') && candy_is_sep(p[3])) {
        if (len >= 6 && p[5] == L':') {
            return (len >= 7 && candy_is_sep(p[6])) ? 7 : 6;
        }
        return 4;
    }
    /* UNC \\server\share */
    if (len >= 2 && candy_is_sep(p[0]) && candy_is_sep(p[1])) {
        size_t i = 2;
        while (i < len && !candy_is_sep(p[i])) i++;
        if (i < len) {
            i++;
            while (i < len && !candy_is_sep(p[i])) i++;
            if (i < len) i++;
        }
        return i;
    }
    /* Drive letter C:\ or C: */
    if (len >= 2 && ((p[0] >= L'A' && p[0] <= L'Z') || (p[0] >= L'a' && p[0] <= L'z')) && p[1] == L':') {
        return (len >= 3 && candy_is_sep(p[2])) ? 3 : 2;
    }
    /* Rooted \ */
    if (len >= 1 && candy_is_sep(p[0])) {
        return 1;
    }
    return 0;
}

static HRESULT candy_win7_canonicalize(LPCWSTR path_in, LPWSTR *out_ptr) {
    if (!out_ptr) return E_INVALIDARG;
    *out_ptr = NULL;
    if (!path_in) return E_INVALIDARG;

    size_t len = candy_wlen(path_in);
    LPWSTR buf = (LPWSTR)LocalAlloc(LMEM_FIXED, (len + 4) * sizeof(wchar_t));
    if (!buf) return E_OUTOFMEMORY;

    size_t root_len = candy_root_prefix_len(path_in, len);
    size_t out = 0;
    for (size_t i = 0; i < root_len; i++) {
        buf[out++] = candy_is_sep(path_in[i]) ? L'\\' : path_in[i];
    }
    size_t out_root = out;
    int has_root = (root_len > 0);

    size_t i = root_len;
    while (i < len) {
        while (i < len && candy_is_sep(path_in[i])) i++;
        if (i >= len) break;
        size_t start = i;
        while (i < len && !candy_is_sep(path_in[i])) i++;
        size_t seg_len = i - start;

        if (seg_len == 1 && path_in[start] == L'.') {
            continue;
        }
        if (seg_len == 2 && path_in[start] == L'.' && path_in[start + 1] == L'.') {
            if (out > out_root) {
                /* Check if previous segment is also ".." (for relative paths). */
                size_t scan = out;
                while (scan > out_root && buf[scan - 1] == L'\\') scan--;
                size_t seg_end = scan;
                while (scan > out_root && buf[scan - 1] != L'\\') scan--;
                if (!has_root && (seg_end - scan) == 2 && buf[scan] == L'.' && buf[scan + 1] == L'.') {
                    if (out > 0 && buf[out - 1] != L'\\') buf[out++] = L'\\';
                    buf[out++] = L'.';
                    buf[out++] = L'.';
                } else {
                    out = scan;
                    if (out > out_root && buf[out - 1] == L'\\') out--;
                }
            } else if (!has_root) {
                if (out > 0 && buf[out - 1] != L'\\') buf[out++] = L'\\';
                buf[out++] = L'.';
                buf[out++] = L'.';
            }
            continue;
        }

        if (out > out_root && buf[out - 1] != L'\\') {
            buf[out++] = L'\\';
        }
        for (size_t k = 0; k < seg_len; k++) {
            buf[out++] = path_in[start + k];
        }
    }

    /* Preserve trailing slash only if empty root or drive root like C:\ */
    if (out == 0) {
        buf[out++] = L'\\';
    }
    buf[out] = L'\0';
    *out_ptr = buf;
    return S_OK;
}

HRESULT WINAPI candy_shim_PathAllocCanonicalize(LPCWSTR pszPathIn, ULONG dwFlags, LPWSTR *ppszPathOut) {
    pfn_PathAllocCanonicalize real_fn = (pfn_PathAllocCanonicalize)candy_resolve_proc(
        &g_PathAllocCanonicalize, L"api-ms-win-core-path-l1-1-0.dll", "PathAllocCanonicalize", 1);
    if (real_fn) {
        return real_fn(pszPathIn, dwFlags, ppszPathOut);
    }
    return candy_win7_canonicalize(pszPathIn, ppszPathOut);
}
HRESULT WINAPI PathAllocCanonicalize(LPCWSTR, ULONG, LPWSTR *)
    __attribute__((alias("candy_shim_PathAllocCanonicalize")));
void *const __imp_PathAllocCanonicalize = (void *)&candy_shim_PathAllocCanonicalize;

HRESULT WINAPI candy_shim_PathAllocCombine(
    LPCWSTR pszPathIn, LPCWSTR pszMore, ULONG dwFlags, LPWSTR *ppszPathOut) {
    pfn_PathAllocCombine real_fn = (pfn_PathAllocCombine)candy_resolve_proc(
        &g_PathAllocCombine, L"api-ms-win-core-path-l1-1-0.dll", "PathAllocCombine", 1);
    if (real_fn) {
        return real_fn(pszPathIn, pszMore, dwFlags, ppszPathOut);
    }
    if (!ppszPathOut) return E_INVALIDARG;
    *ppszPathOut = NULL;
    if (!pszPathIn && !pszMore) return E_INVALIDARG;
    if (!pszPathIn || pszPathIn[0] == L'\0') {
        return candy_win7_canonicalize(pszMore ? pszMore : L"", ppszPathOut);
    }
    if (!pszMore || pszMore[0] == L'\0') {
        return candy_win7_canonicalize(pszPathIn, ppszPathOut);
    }

    size_t len_in = candy_wlen(pszPathIn);
    size_t len_more = candy_wlen(pszMore);
    size_t more_root = candy_root_prefix_len(pszMore, len_more);
    /* If pszMore has drive letter or UNC root, it replaces pszPathIn completely. */
    if (more_root >= 2) {
        return candy_win7_canonicalize(pszMore, ppszPathOut);
    }
    /* If pszMore starts with single '\', combine with pszPathIn's drive/UNC root if present. */
    if (more_root == 1) {
        size_t in_root = candy_root_prefix_len(pszPathIn, len_in);
        if (in_root >= 2) {
            size_t base_len = (in_root > 0 && candy_is_sep(pszPathIn[in_root - 1])) ? (in_root - 1) : in_root;
            LPWSTR joined = (LPWSTR)LocalAlloc(LMEM_FIXED, (base_len + len_more + 2) * sizeof(wchar_t));
            if (!joined) return E_OUTOFMEMORY;
            for (size_t i = 0; i < base_len; i++) joined[i] = pszPathIn[i];
            for (size_t i = 0; i < len_more; i++) joined[base_len + i] = pszMore[i];
            joined[base_len + len_more] = L'\0';
            HRESULT hr = candy_win7_canonicalize(joined, ppszPathOut);
            LocalFree(joined);
            return hr;
        }
        return candy_win7_canonicalize(pszMore, ppszPathOut);
    }

    LPWSTR joined = (LPWSTR)LocalAlloc(LMEM_FIXED, (len_in + len_more + 3) * sizeof(wchar_t));
    if (!joined) return E_OUTOFMEMORY;
    size_t pos = 0;
    for (size_t i = 0; i < len_in; i++) joined[pos++] = pszPathIn[i];
    if (pos > 0 && !candy_is_sep(joined[pos - 1])) joined[pos++] = L'\\';
    for (size_t i = 0; i < len_more; i++) joined[pos++] = pszMore[i];
    joined[pos] = L'\0';
    HRESULT hr = candy_win7_canonicalize(joined, ppszPathOut);
    LocalFree(joined);
    return hr;
}
HRESULT WINAPI PathAllocCombine(LPCWSTR, LPCWSTR, ULONG, LPWSTR *)
    __attribute__((alias("candy_shim_PathAllocCombine")));
void *const __imp_PathAllocCombine = (void *)&candy_shim_PathAllocCombine;

HRESULT WINAPI candy_shim_PathCchRemoveFileSpec(LPWSTR pszPath, size_t cchPath) {
    pfn_PathCchRemoveFileSpec real_fn = (pfn_PathCchRemoveFileSpec)candy_resolve_proc(
        &g_PathCchRemoveFileSpec, L"api-ms-win-core-path-l1-1-0.dll", "PathCchRemoveFileSpec", 1);
    if (real_fn) {
        return real_fn(pszPath, cchPath);
    }
    if (!pszPath || cchPath == 0) return E_INVALIDARG;

    size_t len = 0;
    while (len < cchPath && pszPath[len] != L'\0') len++;
    if (len == cchPath) return E_INVALIDARG;
    if (len == 0) return S_FALSE;

    size_t root_len = candy_root_prefix_len(pszPath, len);
    if (len <= root_len) return S_FALSE;

    size_t i = len;
    if (i > root_len && candy_is_sep(pszPath[i - 1])) {
        i--;
    }
    while (i > root_len && !candy_is_sep(pszPath[i - 1])) {
        i--;
    }
    if (i > root_len && candy_is_sep(pszPath[i - 1])) {
        i--;
    }
    if (i == len) return S_FALSE;
    pszPath[i] = L'\0';
    return S_OK;
}
HRESULT WINAPI PathCchRemoveFileSpec(LPWSTR, size_t)
    __attribute__((alias("candy_shim_PathCchRemoveFileSpec")));
void *const __imp_PathCchRemoveFileSpec = (void *)&candy_shim_PathCchRemoveFileSpec;

/* --------------------------------------------------------------------------
 * 9–10. ole32!CoIncrementMTAUsage / CoDecrementMTAUsage (Win8+)
 * -------------------------------------------------------------------------- */
typedef HRESULT(WINAPI *pfn_CoIncrementMTAUsage)(void **);
typedef HRESULT(WINAPI *pfn_CoDecrementMTAUsage)(void *);
typedef HRESULT(WINAPI *pfn_CoInitializeEx)(LPVOID, DWORD);
static void *volatile g_CoIncrementMTAUsage = NULL;
static void *volatile g_CoDecrementMTAUsage = NULL;
static void *volatile g_CoInitializeEx = NULL;

HRESULT WINAPI candy_shim_CoIncrementMTAUsage(void **pCookie) {
    pfn_CoIncrementMTAUsage real_fn = (pfn_CoIncrementMTAUsage)candy_resolve_proc(
        &g_CoIncrementMTAUsage, L"ole32.dll", "CoIncrementMTAUsage", 1);
    if (real_fn) {
        return real_fn(pCookie);
    }
    if (!pCookie) return E_INVALIDARG;
    pfn_CoInitializeEx init_fn = (pfn_CoInitializeEx)candy_resolve_proc(
        &g_CoInitializeEx, L"ole32.dll", "CoInitializeEx", 1);
    if (init_fn) {
        /* COINIT_MULTITHREADED == 0x0; ignore RPC_E_CHANGED_MODE if thread already initialized COM. */
        (void)init_fn(NULL, 0);
    }
    *pCookie = (void *)(uintptr_t)1;
    return S_OK;
}
HRESULT WINAPI CoIncrementMTAUsage(void **)
    __attribute__((alias("candy_shim_CoIncrementMTAUsage")));
void *const __imp_CoIncrementMTAUsage = (void *)&candy_shim_CoIncrementMTAUsage;

HRESULT WINAPI candy_shim_CoDecrementMTAUsage(void *Cookie) {
    pfn_CoDecrementMTAUsage real_fn = (pfn_CoDecrementMTAUsage)candy_resolve_proc(
        &g_CoDecrementMTAUsage, L"ole32.dll", "CoDecrementMTAUsage", 1);
    if (real_fn) {
        return real_fn(Cookie);
    }
    (void)Cookie;
    return S_OK;
}
HRESULT WINAPI CoDecrementMTAUsage(void *)
    __attribute__((alias("candy_shim_CoDecrementMTAUsage")));
void *const __imp_CoDecrementMTAUsage = (void *)&candy_shim_CoDecrementMTAUsage;
