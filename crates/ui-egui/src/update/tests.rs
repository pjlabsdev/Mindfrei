use super::*;

#[test]
fn versions() {
    assert!(is_newer("v0.3.0", "0.2.0"));
    assert!(is_newer("0.2.1", "0.2.0"));
    assert!(is_newer("1.0", "0.9.9"));
    assert!(!is_newer("0.2.0", "0.2.0"));
    assert!(!is_newer("0.1.9", "0.2.0"));
    assert!(is_newer("0.3.0", "0.3.0-beta"));
    assert!(!is_newer("0.3.0-beta", "0.3.0"));
    assert!(!is_newer("kaputt", "0.2.0"));
}

#[test]
fn release_and_asset() {
    let v: Value = serde_json::json!({"tag_name": "v0.3.0", "html_url": "https://x", "body": "Neu",
        "assets": [{"name": "mindfrei-linux-x86_64.zip", "browser_download_url": "https://d/l", "url": "https://api/l", "size": 5},
                   {"name": "mindfrei-macos-arm64-app.zip", "browser_download_url": "https://d/m", "url": "https://api/m", "size": 5},
                   {"name": "mindfrei-macos-x86_64-app.zip", "browser_download_url": "https://d/mi", "url": "https://api/mi", "size": 5},
                   {"name": "mindfrei-linux-aarch64.zip", "browser_download_url": "https://d/la", "url": "https://api/la", "size": 5},
                   {"name": "mindfrei-windows-x86_64.zip", "browser_download_url": "https://d/w", "url": "https://api/w", "size": 5}]});
    let r = parse_release(&v).unwrap();
    assert_eq!(r.version, "0.3.0");
    assert!(pick_asset(&r.assets).is_some());
}

#[test]
fn asset_only_current_name() {
    let a = |n: &str| Asset { name: n.into(), url: String::new(), api_url: String::new(), size: 1 };
    let suf = platform_suffixes()[0];
    let ok = vec![a(&format!("other-{suf}")), a(&format!("mindfrei-{suf}"))];
    assert_eq!(pick_asset(&ok).unwrap().name, format!("mindfrei-{suf}"));
    assert!(pick_asset(&[a(&format!("other-{suf}"))]).is_none());
}

#[test]
fn unzip_rejects_escape() {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("../böse", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"x").unwrap();
    let b = z.finish().unwrap().into_inner();
    let d = std::env::temp_dir().join(format!("mindfrei-unzip-{}", std::process::id()));
    assert!(unzip(&b, &d).is_err());
    let _ = std::fs::remove_dir_all(&d);
}
