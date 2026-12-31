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
    assert!(pick_asset(&r.assets, &Install::Exe("x".into())).is_some());
}

fn asset(name: &str) -> Asset {
    Asset { name: name.into(), url: String::new(), api_url: String::new(), size: 1, digest: None }
}

#[test]
fn asset_only_current_name() {
    let zip = Install::Exe("x".into());
    let suf = package_suffix(&zip).unwrap();
    let ok = vec![asset(&format!("other-{suf}")), asset(&format!("mindfrei-{suf}"))];
    assert_eq!(pick_asset(&ok, &zip).unwrap().name, format!("mindfrei-{suf}"));
    assert!(pick_asset(&ok[..1], &zip).is_none());
}

/// Jede Art der Installation bekommt ihr eigenes Paket, Systempakete gar keines.
#[test]
fn asset_fits_the_install() {
    let all: Vec<Asset> = ["linux-x86_64.zip", "linux-x86_64.AppImage", "linux-x86_64.deb", "linux-x86_64.rpm", "windows-x86_64.zip", "windows-x86_64.msi"]
        .iter()
        .map(|s| asset(&format!("mindfrei-{s}")))
        .collect();
    let name = |i: Install| pick_asset(&all, &i).map(|a| a.name.clone());
    assert_eq!(name(Install::AppImage("a".into())).as_deref(), Some("mindfrei-linux-x86_64.AppImage"));
    assert_eq!(name(Install::Msi("a".into())).as_deref(), Some("mindfrei-windows-x86_64.msi"));
    assert_eq!(name(Install::System), None);
}

/// Solange das eigene Paket fehlt, ist die Version noch nicht zu haben; Systempakete warten auf nichts.
#[test]
fn a_release_is_ready_with_its_package() {
    let mut r = Release { version: "9.0".into(), tag: "v9.0".into(), notes: String::new(), page: String::new(), assets: vec![asset("mindfrei-linux-x86_64.deb")] };
    let app = Install::AppImage("a".into());
    assert!(still_building(&r, Some(&app)));
    assert!(!still_building(&r, Some(&Install::System)) && !still_building(&r, None));
    r.assets.push(asset("mindfrei-linux-x86_64.AppImage"));
    assert!(!still_building(&r, Some(&app)));
}

#[test]
fn linux_install_by_place() {
    let p = |s: &str| Some(PathBuf::from(s));
    assert_eq!(linux_install("/usr/bin/mindfrei".into(), None, None), Install::System);
    assert_eq!(linux_install("/usr/local/bin/mindfrei".into(), None, None), Install::Exe("/usr/local/bin/mindfrei".into()));
    assert_eq!(linux_install("/tmp/.mount_x/usr/bin/mindfrei".into(), p("/home/a/M.AppImage"), p("/tmp/.mount_x")), Install::AppImage("/home/a/M.AppImage".into()));
    // Variablen eines fremden AppImage, aus dem heraus gestartet wurde
    assert_eq!(linux_install("/opt/m/mindfrei".into(), p("/home/a/Editor.AppImage"), p("/tmp/.mount_y")), Install::Exe("/opt/m/mindfrei".into()));
    assert_eq!(linux_install("/opt/m/mindfrei".into(), p(""), p("")), Install::Exe("/opt/m/mindfrei".into()));
}

#[test]
fn checksums() {
    // bekannter Wert aus FIPS 180-4
    let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(sha256_hex(b"abc"), abc);
    let other = "0".repeat(64);
    let mut a = asset("mindfrei-linux-x86_64.zip");
    let list = format!("{other}  mindfrei-linux-x86_64.AppImage\n{}  *mindfrei-linux-x86_64.zip\r\n", abc.to_uppercase());

    // ohne jede Prüfsumme wird nichts eingesetzt
    assert!(expected_sums(&a, None).is_err());
    assert!(expected_sums(&a, Some("kaputt")).is_err());
    assert!(expected_sums(&a, Some("zz  mindfrei-linux-x86_64.zip")).is_err());
    let from_list = expected_sums(&a, Some(&list)).unwrap();
    assert!(check_sum(b"abc", &from_list).is_ok());
    assert!(check_sum(b"abd", &from_list).is_err());

    a.digest = Some(format!("sha256:{abc}"));
    assert!(check_sum(b"abc", &expected_sums(&a, None).unwrap()).is_ok());
    // widersprechen sich beide Quellen, gilt das Paket als falsch
    let wrong = format!("{other}  mindfrei-linux-x86_64.zip");
    assert!(check_sum(b"abc", &expected_sums(&a, Some(&wrong)).unwrap()).is_err());
    assert!(check_sum(b"abc", &[]).is_err());
}

#[test]
fn package_kinds() {
    assert!(check_kind("a.zip", b"PK\x03\x04").is_ok());
    assert!(check_kind("a.zip", b"<html>").is_err());
    assert!(check_kind("a.AppImage", b"\x7fELF").is_ok());
    assert!(check_kind("a.msi", b"PK").is_err());
}

#[test]
fn appimage_is_replaced_in_place() {
    let d = std::env::temp_dir().join(format!("mindfrei-appimage-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join("Mein Mindfrei.AppImage");
    std::fs::write(&f, b"alt").unwrap();
    assert_eq!(replace_file(b"neu", &f).unwrap(), f);
    assert_eq!(std::fs::read(&f).unwrap(), b"neu");
    assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1, "keine Reste");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o755);
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Am Mac darf die neue Fassung erst starten, wenn die alte beendet ist, sonst stehen zwei Symbole im Dock.
#[cfg(unix)]
#[test]
fn new_version_starts_after_the_old_one_is_gone() {
    let f = std::env::temp_dir().join(format!("mindfrei-neu start-{}", std::process::id()));
    let _ = std::fs::remove_file(&f);
    let mut old = std::process::Command::new("sleep").arg("60").spawn().unwrap();
    let mut wait = when_gone(old.id(), "touch", &[f.as_os_str()]).spawn().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(700));
    assert!(!f.exists() && wait.try_wait().unwrap().is_none(), "die alte läuft noch");
    old.kill().unwrap();
    old.wait().unwrap();
    assert!(wait.wait().unwrap().success() && f.exists());
    let _ = std::fs::remove_file(&f);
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

/// Hält ein anderes Programm die Datei kurz fest, klappt das Umbenennen einen Moment später.
#[test]
fn a_briefly_blocked_file_still_moves() {
    let d = std::env::temp_dir().join(format!("mindfrei-gehalten-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let (from, to) = (d.join("mindfrei.old"), d.join("ziel").join("mindfrei.exe"));
    std::fs::write(&from, b"alt").unwrap();
    #[cfg(windows)]
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::create_dir(d.join("ziel")).unwrap();
        // nur Mitlesen erlaubt, wie bei einem Virenscanner
        std::fs::OpenOptions::new().read(true).share_mode(1).open(&from).unwrap()
    };
    #[cfg(windows)]
    assert!(std::fs::rename(&from, &to).is_err());
    let free = std::thread::spawn({
        let d = d.clone();
        move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            #[cfg(windows)]
            drop(held);
            let _ = std::fs::create_dir(d.join("ziel"));
        }
    });
    super::place::moved(&from, &to).unwrap();
    free.join().unwrap();
    assert!(!from.exists() && std::fs::read(&to).unwrap() == b"alt");
    let _ = std::fs::remove_dir_all(&d);
}

/// Echtes Update mit dem Windows-Installer, während Programme aus dem Ordner laufen
/// (`packaging/windows/try-msi.ps1`).
#[cfg(windows)]
#[test]
#[ignore]
fn real_msi() {
    let var = |n: &str| PathBuf::from(std::env::var_os(n).unwrap_or_else(|| panic!("{n} fehlt")));
    let (msi, exe) = (var("MINDFREI_TEST_MSI"), var("MINDFREI_TEST_MSI_EXE"));
    let bytes = std::fs::read(msi).unwrap();
    let inst = Install::Msi(exe.clone());
    // beschädigter Download: Die alte Fassung bleibt
    let e = install(&bytes[..bytes.len() / 2], &inst).unwrap_err();
    println!("{e}");
    assert!(exe.exists());
    assert_eq!(install(&bytes, &inst), Ok(exe.clone()));
    assert!(exe.exists());
}
