//! Windows Shell `IShellItemImageFactory` media thumbnail extractor (top-down 32-bit BGRA, zero GDI leaks).

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_RESIZETOFIT,
    SIIGBF_THUMBNAILONLY,
};
use windows::core::PCWSTR;

/// Extract a media file's Windows Explorer cached/decoded thumbnail as top-down 32-bit BGRA `(width, height, bgra)`.
pub fn extract_shell_thumbnail_bgra(
    path: &Path,
    target_w: u32,
    target_h: u32,
) -> Option<(u32, u32, Vec<u8>)> {
    if !path.is_file() {
        return None;
    }
    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();

        let result = (|| {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
            let sz = SIZE {
                cx: target_w.clamp(32, 640) as i32,
                cy: target_h.clamp(32, 360) as i32,
            };
            let hbmp: HBITMAP = factory
                .GetImage(sz, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK | SIIGBF_RESIZETOFIT)
                .ok()?;

            let extracted = read_hbitmap_bgra(hbmp);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            extracted
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

unsafe fn read_hbitmap_bgra(hbmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut bm = BITMAP::default();
        let got = GetObjectW(
            HGDIOBJ(hbmp.0),
            size_of::<BITMAP>() as i32,
            Some((&mut bm as *mut BITMAP).cast()),
        );
        if got == 0 || bm.bmWidth <= 0 || bm.bmHeight <= 0 {
            return None;
        }
        let w = bm.bmWidth as u32;
        let h = bm.bmHeight as u32;
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() {
            return None;
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // Top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = GetDIBits(
            hdc,
            hbmp,
            0,
            h,
            Some(buf.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(hdc);

        if lines == 0 {
            return None;
        }
        // Ensure alpha channel is opaque if the shell codec returned 0x00 alpha for RGB24 video frames
        let all_alpha_zero = buf.as_chunks::<4>().0.iter().all(|px| px[3] == 0);
        if all_alpha_zero {
            for px in buf.as_chunks_mut::<4>().0 {
                px[3] = 255;
            }
        }
        Some((w, h, buf))
    }
}
