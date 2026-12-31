fn main() {
    #[cfg(target_family = "windows")]
    {
        // Configure Windows 7-compatible PE subsystem (/SUBSYSTEM:WINDOWS,6.0 + /ENTRY:mainCRTStartup)
        // and link YY-Thunks (Win7 API polyfills) + VC-LTL5 (system msvcrt.dll CRT redirection).
        oldwin::overwrite_subsystem(oldwin::Subsystem::Windows);
        oldwin::inject();

        // Delay-load combase.dll (imported by windows-sys for CoTaskMemAlloc/CoTaskMemFree) so
        // combase_compat.rs transparently redirects it to ole32.dll on Windows 7 SP1.
        println!("cargo:rustc-link-lib=delayimp");
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:combase.dll");
    }
}
