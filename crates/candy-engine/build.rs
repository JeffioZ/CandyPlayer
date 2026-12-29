fn main() {
    println!("cargo:rerun-if-changed=src/mpv/macos_gl_layer.m");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        cc::Build::new()
            .file("src/mpv/macos_gl_layer.m")
            .flag("-fobjc-arc")
            .flag("-Wno-deprecated-declarations")
            .compile("candy_macos_gl_layer");
        println!("cargo:rustc-link-lib=framework=AppKit");
        println!("cargo:rustc-link-lib=framework=QuartzCore");
        println!("cargo:rustc-link-lib=framework=OpenGL");
        println!("cargo:rustc-link-lib=framework=CoreFoundation");
    }
}
