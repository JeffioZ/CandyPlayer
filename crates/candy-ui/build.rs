fn main() {
    println!("cargo:rerun-if-changed=../../assets/icons/logo-dark.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-video.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-audio.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-disc.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-playlist.svg");
    println!("cargo:rerun-if-changed=../../assets/icons/doc-subtitle.svg");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "macos")]
    {
        println!("cargo:rerun-if-changed=src/renderer/macos_metal_bridge.m");
        cc::Build::new()
            .file("src/renderer/macos_metal_bridge.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("candy_macos_metal_bridge");
        println!("cargo:rustc-link-lib=framework=Metal");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
        println!("cargo:rustc-link-lib=framework=OpenGL");
        println!("cargo:rustc-link-lib=framework=IOSurface");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=CoreVideo");
        println!("cargo:rustc-link-lib=framework=CoreGraphics");
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
    }

    #[cfg(target_family = "windows")]
    {
        // Configure Windows 7-compatible PE subsystem (/SUBSYSTEM:WINDOWS,6.0 + /ENTRY:mainCRTStartup)
        // and YY-Thunks/VC-LTL5 redirection when targeting `x86_64-win7-windows-msvc`.
        let is_release = std::env::var("PROFILE").as_deref() == Ok("release");
        let is_win7_target = std::env::var("TARGET")
            .as_deref()
            .is_ok_and(|t| t.contains("-win7-"));
        if is_win7_target {
            if is_release {
                oldwin::overwrite_subsystem(oldwin::Subsystem::Windows);
            }
            oldwin::inject();
        }

        // Delay-load combase.dll so combase_compat.rs transparently redirects it to ole32.dll on Win7 SP1.
        println!("cargo:rustc-link-lib=delayimp");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:combase.dll");

        if is_release {
            println!("cargo:rustc-link-arg-bins=/OPT:REF");
            println!("cargo:rustc-link-arg-bins=/OPT:ICF");
        }

        windows_resources::embed_icons_manifest_and_version();
        windows_shaders::compile_egui_dxbc();
    }
}

#[cfg(target_family = "windows")]
mod windows_resources {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    const ICON_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

    fn render_app_manifest_xml(v0: u16, v1: u16, v2: u16, v3: u16) -> String {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity
    version="{v0}.{v1}.{v2}.{v3}"
    processorArchitecture="amd64"
    name="CandyPlayer.Desktop"
    type="win32"
  />
  <description>CandyPlayer — High-Performance Media Player</description>
  <dependency>
    <dependentAssembly>
      <assemblyIdentity
        type="win32"
        name="Microsoft.Windows.Common-Controls"
        version="6.0.0.0"
        processorArchitecture="*"
        publicKeyToken="6595b64144ccf1df"
        language="*"
      />
    </dependentAssembly>
  </dependency>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 and Windows 11 -->
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}"/>
      <!-- Windows 8.1 -->
      <supportedOS Id="{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}"/>
      <!-- Windows 8 -->
      <supportedOS Id="{{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}}"/>
      <!-- Windows 7 -->
      <supportedOS Id="{{35138b9a-5d96-4fbd-8e2d-a2440225f93a}}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/PM</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
      <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    </windowsSettings>
  </application>
</assembly>
"#
        )
    }

    pub fn embed_icons_manifest_and_version() {
        let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
        let icons_dir = manifest_dir.join("../../assets/icons");
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

        let pkg_ver = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.2.0".into());
        let ver_parts: Vec<u16> = pkg_ver
            .split('.')
            .filter_map(|p| p.parse::<u16>().ok())
            .collect();
        let (v0, v1, v2, v3) = (
            ver_parts.first().copied().unwrap_or(0),
            ver_parts.get(1).copied().unwrap_or(2),
            ver_parts.get(2).copied().unwrap_or(0),
            ver_parts.get(3).copied().unwrap_or(0),
        );

        let svg_bytes = fs::read(icons_dir.join("logo-dark.svg"))
            .expect("failed to read assets/icons/logo-dark.svg");
        let app_ico_bytes = render_svg_to_multi_size_ico(&svg_bytes);
        let out_ico = out_dir.join("CandyPlayer.ico");
        fs::write(&out_ico, &app_ico_bytes).expect("failed to write OUT_DIR/CandyPlayer.ico");

        let manifest_path = out_dir.join("CandyPlayer.manifest");
        fs::write(&manifest_path, render_app_manifest_xml(v0, v1, v2, v3))
            .expect("failed to write OUT_DIR/CandyPlayer.manifest");

        let mut rc_content = format!(
            "1 ICON \"{}\"\n1 24 \"{}\"\n",
            out_ico.to_string_lossy().replace('\\', "/"),
            manifest_path.to_string_lossy().replace('\\', "/"),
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

        rc_content.push_str(&format!(
            r#"
1 VERSIONINFO
FILEVERSION {v0},{v1},{v2},{v3}
PRODUCTVERSION {v0},{v1},{v2},{v3}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "CandyPlayer\0"
            VALUE "FileDescription", "CandyPlayer — High-Performance Media Player\0"
            VALUE "FileVersion", "{v0}.{v1}.{v2}.{v3}\0"
            VALUE "InternalName", "CandyPlayer\0"
            VALUE "LegalCopyright", "Copyright (C) CandyPlayer Contributors (Apache-2.0)\0"
            VALUE "OriginalFilename", "CandyPlayer.exe\0"
            VALUE "ProductName", "CandyPlayer\0"
            VALUE "ProductVersion", "{pkg_ver}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
        ));

        let rc_path = out_dir.join("CandyPlayer.rc");
        fs::write(&rc_path, rc_content).expect("failed to write CandyPlayer.rc");

        embed_resource::compile(&rc_path, embed_resource::NONE)
            .manifest_optional()
            .expect("failed to compile Win32 resources (icons, manifest, version)");
    }

    fn render_svg_to_multi_size_ico(svg_bytes: &[u8]) -> Vec<u8> {
        let opts = usvg::Options::default();
        let tree =
            usvg::Tree::from_data(svg_bytes, &opts, &usvg::Resolvers::default()).expect("valid svg");
        let svg_size = tree.size();

        let mut blobs: Vec<(u32, Vec<u8>)> = Vec::with_capacity(ICON_SIZES.len());
        for &sz in ICON_SIZES {
            let mut pixmap = tiny_skia::Pixmap::new(sz, sz).expect("pixmap alloc");
            let tx = tiny_skia::Transform::from_scale(
                sz as f32 / svg_size.width(),
                sz as f32 / svg_size.height(),
            );
            resvg::render(&tree, tx, &mut pixmap.as_mut());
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

        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&count.to_le_bytes());

        let mut offset = header_bytes as u32;
        for (sz, blob) in &blobs {
            let dim_byte = if *sz >= 256 { 0u8 } else { *sz as u8 };
            let len = blob.len() as u32;
            ico.push(dim_byte);
            ico.push(dim_byte);
            ico.push(0);
            ico.push(0);
            ico.extend_from_slice(&1u16.to_le_bytes());
            ico.extend_from_slice(&32u16.to_le_bytes());
            ico.extend_from_slice(&len.to_le_bytes());
            ico.extend_from_slice(&offset.to_le_bytes());
            offset += len;
        }

        for (_, blob) in blobs {
            ico.extend_from_slice(&blob);
        }
        ico
    }

    fn encode_bgra_dib(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
        let w = pixmap.width();
        let h = pixmap.height();
        let src = pixmap.data();
        let xor_len = (w * h * 4) as usize;
        let and_row_stride = (w.div_ceil(32) * 4) as usize;
        let and_len = and_row_stride * (h as usize);

        let mut dib = Vec::with_capacity(40 + xor_len + and_len);
        dib.extend_from_slice(&40u32.to_le_bytes());
        dib.extend_from_slice(&(w as i32).to_le_bytes());
        dib.extend_from_slice(&((h * 2) as i32).to_le_bytes());
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&0u32.to_le_bytes());
        dib.extend_from_slice(&((xor_len + and_len) as u32).to_le_bytes());
        dib.extend_from_slice(&[0u8; 16]);

        let mut and_mask = vec![0u8; and_len];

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

#[cfg(target_family = "windows")]
mod windows_shaders {
    use std::env;
    use std::ffi::{CStr, c_char, c_void};
    use std::fs;
    use std::path::PathBuf;
    use std::ptr;

    /// Exact HLSL port of `egui_glow 0.38.1` vertex + fragment shaders (gamma-space premultiplied alpha
    /// + Jimenez 2014 interleaved gradient noise dithering to eliminate dark-stage gradient banding).
    const EGUI_HLSL: &str = r#"
cbuffer ScreenUniform : register(b0) {
    float2 screen_size_points;
    float2 _pad;
};

struct VsIn {
    float2 pos   : POSITION;
    float2 uv    : TEXCOORD0;
    float4 color : COLOR0;
};

struct PsIn {
    float4 pos   : SV_POSITION;
    float2 uv    : TEXCOORD0;
    float4 color : COLOR0;
};

PsIn vs_main(VsIn input) {
    PsIn output;
    float2 ndc = float2(
        2.0 * input.pos.x / screen_size_points.x - 1.0,
        1.0 - 2.0 * input.pos.y / screen_size_points.y
    );
    output.pos = float4(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

Texture2D tex0 : register(t0);
SamplerState smp0 : register(s0);

float interleaved_gradient_noise(float2 n) {
    float f = 0.06711056 * n.x + 0.00583715 * n.y;
    return frac(52.9829189 * frac(f));
}

float4 ps_main(PsIn input) : SV_TARGET {
    float4 tex_gamma = tex0.Sample(smp0, input.uv);
    float4 frag = input.color * tex_gamma;
    // Scale dither noise by alpha so transparent pixels stay strictly (0,0,0,0) for DirectComposition!
    float noise = (interleaved_gradient_noise(input.pos.xy) - 0.5) * 0.95;
    frag.rgb = clamp(frag.rgb + (noise / 255.0) * frag.a, 0.0, frag.a);
    return frag;
}
"#;

    #[repr(C)]
    struct ID3DBlobVtbl {
        query_interface: *const c_void,
        add_ref: *const c_void,
        release: unsafe extern "system" fn(*mut ID3DBlob) -> u32,
        get_buffer_pointer: unsafe extern "system" fn(*mut ID3DBlob) -> *const c_void,
        get_buffer_size: unsafe extern "system" fn(*mut ID3DBlob) -> usize,
    }

    #[repr(C)]
    struct ID3DBlob {
        vtbl: *const ID3DBlobVtbl,
    }

    type FnD3DCompile = unsafe extern "system" fn(
        p_src_data: *const c_void,
        src_data_size: usize,
        p_source_name: *const c_char,
        p_defines: *const c_void,
        p_include: *const c_void,
        p_entrypoint: *const c_char,
        p_target: *const c_char,
        flags1: u32,
        flags2: u32,
        pp_code: *mut *mut ID3DBlob,
        pp_error_msgs: *mut *mut ID3DBlob,
    ) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(hmod: *mut c_void, name: *const c_char) -> *const c_void;
    }

    pub fn compile_egui_dxbc() {
        let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
        let hmod = unsafe { LoadLibraryA(c"d3dcompiler_47.dll".as_ptr()) };
        assert!(
            !hmod.is_null(),
            "d3dcompiler_47.dll not found on Windows build host"
        );
        let proc = unsafe { GetProcAddress(hmod, c"D3DCompile".as_ptr()) };
        assert!(!proc.is_null(), "D3DCompile not exported by d3dcompiler_47.dll");
        let d3d_compile: FnD3DCompile = unsafe { std::mem::transmute(proc) };

        let vs = compile_stage(d3d_compile, c"vs_main", c"vs_4_0");
        let ps = compile_stage(d3d_compile, c"ps_main", c"ps_4_0");
        fs::write(out_dir.join("egui_vs.dxbc"), &vs).expect("write egui_vs.dxbc");
        fs::write(out_dir.join("egui_ps.dxbc"), &ps).expect("write egui_ps.dxbc");
    }

    fn compile_stage(
        d3d_compile: FnD3DCompile,
        entry: &CStr,
        target: &CStr,
    ) -> Vec<u8> {
        let mut code: *mut ID3DBlob = ptr::null_mut();
        let mut err: *mut ID3DBlob = ptr::null_mut();
        // D3DCOMPILE_OPTIMIZATION_LEVEL3 = 1 << 15
        let hr = unsafe {
            d3d_compile(
                EGUI_HLSL.as_ptr().cast(),
                EGUI_HLSL.len(),
                c"egui_d3d11.hlsl".as_ptr(),
                ptr::null(),
                ptr::null(),
                entry.as_ptr(),
                target.as_ptr(),
                1 << 15,
                0,
                &mut code,
                &mut err,
            )
        };
        if hr < 0 || code.is_null() {
            let msg = if !err.is_null() {
                unsafe {
                    let p = ((*(*err).vtbl).get_buffer_pointer)(err).cast::<u8>();
                    let n = ((*(*err).vtbl).get_buffer_size)(err);
                    let s = String::from_utf8_lossy(std::slice::from_raw_parts(p, n)).into_owned();
                    ((*(*err).vtbl).release)(err);
                    s
                }
            } else {
                format!("HRESULT 0x{:08X}", hr as u32)
            };
            panic!("Failed to compile HLSL {:?}/{:?}: {msg}", entry, target);
        }
        unsafe {
            if !err.is_null() {
                ((*(*err).vtbl).release)(err);
            }
            let p = ((*(*code).vtbl).get_buffer_pointer)(code).cast::<u8>();
            let n = ((*(*code).vtbl).get_buffer_size)(code);
            let bytes = std::slice::from_raw_parts(p, n).to_vec();
            ((*(*code).vtbl).release)(code);
            bytes
        }
    }
}
