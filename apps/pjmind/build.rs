// Windows: App-Icon und Versionsangaben in die .exe einbetten.
fn main() {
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
