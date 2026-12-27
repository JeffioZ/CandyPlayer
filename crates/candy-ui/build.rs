//! Generates multi-resolution (`16..256px`) 32-bit RGBA `.ico` resources and embeds them into `CandyPlayer.exe`:
//! - Resource ID `1`: Main application icon (`assets/icons/logo-dark.svg`)
//! - Resource ID `101`: Video file association icon (`CandyPlayer.Video`)
//! - Resource ID `102`: Audio file association icon (`CandyPlayer.Audio`)
//! - Resource ID `103`: Disc / Blu-ray / ISO association icon (`CandyPlayer.Disc`)
//! - Resource ID `104`: Playlist association icon (`CandyPlayer.Playlist`)
//! - Resource ID `105`: Subtitle / Lyrics association icon (`CandyPlayer.Subtitle`)

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/logo-dark.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-video.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-audio.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-disc.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-playlist.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-subtitle.svg");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    windows_icon::embed();

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && std::env::var("PROFILE").as_deref() == Ok("release")
    {
        // Fold identical monomorphized functions/drop-glue in release without affecting dev incremental links.
        println!("cargo:rustc-link-arg-bin=CandyPlayer=/OPT:REF");
        println!("cargo:rustc-link-arg-bin=CandyPlayer=/OPT:ICF");
    }
}

#[cfg(target_os = "windows")]
mod windows_icon {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

    pub fn embed() {
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
        let icons_dir = manifest_dir.join("../../assets/icons");
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

        let svg_bytes = fs::read(icons_dir.join("logo-dark.svg"))
            .expect("failed to read assets/icons/logo-dark.svg");
        let app_ico_bytes = render_svg_to_multi_size_ico(&svg_bytes);
        let out_ico = out_dir.join("CandyPlayer.ico");
        fs::write(&out_ico, &app_ico_bytes).expect("failed to write OUT_DIR/CandyPlayer.ico");

        let mut rc_content = format!(
            "1 ICON \"{}\"\n",
            out_ico.to_string_lossy().replace('\\', "/")
        );

        let category_icons: &[(u16, &str, &str)] = &[
            (101, "doc-video.svg", "assoc_video.ico"),
            (102, "doc-audio.svg", "assoc_audio.ico"),
            (103, "doc-disc.svg", "assoc_disc.ico"),
            (104, "doc-playlist.svg", "assoc_playlist.ico"),
            (105, "doc-subtitle.svg", "assoc_subtitle.ico"),
        ];

        for &(res_id, svg_name, ico_name) in category_icons {
            let cat_svg = fs::read(icons_dir.join(svg_name))
                .unwrap_or_else(|e| panic!("failed to read assets/icons/{svg_name}: {e}"));
            let cat_ico = render_svg_to_multi_size_ico(&cat_svg);
            let cat_path = out_dir.join(ico_name);
            fs::write(&cat_path, &cat_ico).expect("failed to write category association ico");
            rc_content.push_str(&format!(
                "{res_id} ICON \"{}\"\n",
                cat_path.to_string_lossy().replace('\\', "/")
            ));
        }

        let rc_path = out_dir.join("CandyPlayer.rc");
        fs::write(&rc_path, rc_content).expect("failed to write CandyPlayer.rc");

        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .expect("failed to compile Win32 icon resource");
    }

    fn render_svg_to_multi_size_ico(svg_bytes: &[u8]) -> Vec<u8> {
        let opts = usvg::Options::default();
        let tree = usvg::Tree::from_data(svg_bytes, &opts).expect("valid logo-dark.svg");
        let svg_size = tree.size();

        let mut blobs: Vec<(u32, Vec<u8>)> = Vec::with_capacity(ICON_SIZES.len());
        for &sz in ICON_SIZES {
            let mut pixmap = tiny_skia::Pixmap::new(sz, sz).expect("pixmap alloc");
            let tx = tiny_skia::Transform::from_scale(
                sz as f32 / svg_size.width(),
                sz as f32 / svg_size.height(),
            );
            resvg::render(&tree, tx, &mut pixmap.as_mut());
            // Keep small icons (<=32px) as raw DIB for legacy Win32 compatibility;
            // use lossless PNG-in-ICO (natively supported since Windows Vista) for >=48px.
            let blob = if sz >= 48 {
                pixmap.encode_png().expect("encode icon png")
            } else {
                encode_bgra_dib(&pixmap)
            };
            blobs.push((sz, blob));
        }

        let count = blobs.len() as u16;
        let header_bytes = 6 + (blobs.len() * 16);
        let total_bytes: usize = header_bytes + blobs.iter().map(|(_, b)| b.len()).sum::<usize>();
        let mut ico = Vec::with_capacity(total_bytes);

        // ICONDIR (6 bytes)
        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes()); // 1 = ICON
        ico.extend_from_slice(&count.to_le_bytes());

        // ICONDIRENTRY array (16 bytes each)
        let mut offset = header_bytes as u32;
        for (sz, blob) in &blobs {
            let dim_byte = if *sz >= 256 { 0u8 } else { *sz as u8 };
            let len = blob.len() as u32;
            ico.push(dim_byte);
            ico.push(dim_byte);
            ico.push(0); // palette count
            ico.push(0); // reserved
            ico.extend_from_slice(&1u16.to_le_bytes()); // color planes
            ico.extend_from_slice(&32u16.to_le_bytes()); // 32 bpp
            ico.extend_from_slice(&len.to_le_bytes());
            ico.extend_from_slice(&offset.to_le_bytes());
            offset += len;
        }

        for (_, blob) in blobs {
            ico.extend_from_slice(&blob);
        }
        ico
    }

    /// Encode a premultiplied RGBA `Pixmap` into a bottom-up 32-bit straight-BGRA `BITMAPINFOHEADER` DIB + 1-bpp AND mask.
    fn encode_bgra_dib(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
        let w = pixmap.width();
        let h = pixmap.height();
        let src = pixmap.data();
        let xor_len = (w * h * 4) as usize;
        let and_row_stride = (w.div_ceil(32) * 4) as usize;
        let and_len = and_row_stride * (h as usize);

        let mut dib = Vec::with_capacity(40 + xor_len + and_len);
        // BITMAPINFOHEADER (40 bytes)
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(w as i32).to_le_bytes());
        dib.extend_from_slice(&((h * 2) as i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes()); // planes
        dib.extend_from_slice(&32u16.to_le_bytes()); // bit count
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&((xor_len + and_len) as u32).to_le_bytes());
        dib.extend_from_slice(&[0u8; 16]);

        let mut and_mask = vec![0u8; and_len];

        // Bottom-up scanlines
        for row_from_bottom in 0..h {
            let y = h - 1 - row_from_bottom;
            let and_row_off = (row_from_bottom as usize) * and_row_stride;
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let r_pa = src[idx];
                let g_pa = src[idx + 1];
                let b_pa = src[idx + 2];
                let a = src[idx + 3];
                let (b, g, r) = if a > 0 {
                    let af = f32::from(a) / 255.0;
                    (
                        (f32::from(b_pa) / af).round().clamp(0.0, 255.0) as u8,
                        (f32::from(g_pa) / af).round().clamp(0.0, 255.0) as u8,
                        (f32::from(r_pa) / af).round().clamp(0.0, 255.0) as u8,
                    )
                } else {
                    and_mask[and_row_off + (x as usize / 8)] |= 0x80 >> (x % 8);
                    (0, 0, 0)
                };
                dib.extend_from_slice(&[b, g, r, a]);
            }
        }

        dib.extend_from_slice(&and_mask);
        dib
    }
}
