fn main() {
    #[cfg(target_family = "windows")]
    {
        // Configure Windows 7-compatible PE subsystem (/SUBSYSTEM:WINDOWS,6.0 + /ENTRY:mainCRTStartup)
        // and link YY-Thunks (Win7 API polyfills) + VC-LTL5 (system msvcrt.dll CRT redirection).
        oldwin::overwrite_subsystem(oldwin::Subsystem::Windows);
        oldwin::inject();
    }
}
