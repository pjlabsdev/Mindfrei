// Windows: App-Icon und Versionsangaben in die .exe einbetten.
fn main() {
    // Größerer Stack für den Hauptthread (tief verschachtelte Maps): Windows hat sonst 1 MB, macOS 8 MB
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    match (target_os.as_str(), env.as_str()) {
        ("windows", "msvc") => println!("cargo:rustc-link-arg-bins=/STACK:33554432"),
        ("windows", _) => println!("cargo:rustc-link-arg-bins=-Wl,--stack,33554432"),
        ("macos", _) => println!("cargo:rustc-link-arg-bins=-Wl,-stack_size,0x2000000"),
        _ => {}
    }
    println!("cargo:rerun-if-changed=../../assets/app-icon/pjmind.ico");
    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut r = winresource::WindowsResource::new();
            r.set_icon("../../assets/app-icon/pjmind.ico");
            r.set("ProductName", "PJmind");
            r.set("FileDescription", "PJmind – Mindmaps");
            let _ = r.compile();
        }
    }
}
