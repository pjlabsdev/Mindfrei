//! Links, hinter denen kein Dokument steckt, sondern ein Programm: Öffnen hieße, es zu starten.
//! Geprüft wird für alle Systeme gleich, damit eine Map überall dieselbe Antwort bekommt.

use std::path::Path;

/// Endungen, die Windows, macOS oder Linux beim Öffnen ausführen oder installieren.
const PROGRAMS: &[&str] = &[
    "exe", "com", "bat", "cmd", "msi", "msp", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "scr", "pif", "ps1", "psm1", "vb", "vbs", "vbe", "js", "jse", "ws", "wsf", "wsh", "hta", "cpl", "msc", "jar", "jnlp", "lnk", "url", "scf",
    "reg", "inf", "chm", "hlp", "gadget", "application", "appref-ms", "library-ms", "search-ms", "settingcontent-ms", "diagcab", "xll", "app", "command", "tool", "terminal", "workflow", "action", "pkg", "mpkg", "dmg", "iso", "img", "vhd", "vhdx",
    "scpt", "applescript", "prefpane", "inetloc", "webloc", "fileloc", "desktop", "sh", "bash", "zsh", "csh", "run", "bin", "out", "appimage", "deb", "rpm", "flatpakref", "snap", "py", "pyw", "pyz", "pl", "rb", "php",
];

/// Adressen, mit denen andere Programme Befehle entgegennehmen.
const SCHEMES: &[&str] = &["ms-msdt", "search-ms", "search", "ms-appinstaller", "ms-officecmd", "ms-word", "ms-excel", "ms-powerpoint", "javascript", "vbscript", "data", "shell", "ssh", "telnet", "itms-services", "applescript", "x-apple.systempreferences"];

/// Startet das Öffnen dieser Datei ein Programm? Verknüpfungen zählen nach ihrem Ziel.
pub fn is_program(path: &Path) -> bool {
    named_like_one(path) || std::fs::canonicalize(path).is_ok_and(|to| named_like_one(&to) || executable(&to))
}

fn named_like_one(path: &Path) -> bool {
    let Some(name) = path.file_name() else { return false };
    // Windows lässt Punkte und Leerzeichen am Ende weg und kennt „datei.exe::$DATA“
    let name = name.to_string_lossy().to_lowercase();
    let name = name.split(':').next().unwrap_or("").trim_end_matches(['.', ' ']);
    name.rsplit_once('.').is_some_and(|(_, ext)| PROGRAMS.contains(&ext))
}

/// Ausführbar ist unter Unix, was es sein darf und wie ein Programm beginnt. Das Recht allein sagt
/// nichts: auf USB-Sticks tragen es auch Bilder und Texte.
#[cfg(unix)]
fn executable(path: &Path) -> bool {
    use std::io::Read as _;
    use std::os::unix::fs::PermissionsExt as _;
    let allowed = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    if !allowed {
        return false;
    }
    let mut head = [0u8; 4];
    let Ok(n) = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) else { return false };
    let head = &head[..n];
    head.starts_with(b"#!") || head == b"\x7fELF" || matches!(head, [0xcf | 0xce, 0xfa, 0xed, 0xfe] | [0xca, 0xfe, 0xba, 0xbe])
}

#[cfg(not(unix))]
fn executable(_: &Path) -> bool {
    false
}

/// Gibt die Adresse einem anderen Programm einen Befehl, statt eine Seite zu zeigen?
pub fn is_command_url(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, _)| SCHEMES.contains(&scheme.trim().to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_told_from_documents() {
        for p in ["/x/Setup.EXE", "C:/a/start.bat", "/Applications/Rechner.app", "a/skript.sh", "setup.exe.", "setup.exe::$DATA", "Rechnung.pdf.exe", "x.lnk"] {
            assert!(is_program(Path::new(p)), "{p}");
        }
        for p in ["/x/Bericht.pdf", "Plan.mm", "exe", "/x/Ordner", "Bild.png", ".profile", "exe.txt"] {
            assert!(!is_program(Path::new(p)), "{p}");
        }
        assert!(is_command_url("MS-MSDT://x") && is_command_url("search-ms://q"));
        assert!(!is_command_url("https://beispiel.de/setup.exe") && !is_command_url("mailto:a@b.de"));
    }

    #[test]
    #[cfg(unix)]
    fn a_script_without_a_name_ending_and_a_link_to_a_program() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = std::env::temp_dir().join(format!("mindfrei-danger-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let make = |name: &str, text: &str, mode: u32| {
            let p = dir.join(name);
            std::fs::write(&p, text).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
            p
        };
        assert!(is_program(&make("starten", "#!/bin/sh\n", 0o755)));
        assert!(!is_program(&make("lesen", "#!/bin/sh\n", 0o644)));
        assert!(!is_program(&make("bild.png", "\u{89}PNG", 0o755)), "Recht allein reicht nicht");
        let hidden = dir.join("Bericht.pdf");
        let _ = std::fs::remove_file(&hidden);
        std::os::unix::fs::symlink(make("weg.sh", "", 0o644), &hidden).unwrap();
        assert!(is_program(&hidden), "Verknüpfung auf ein Skript");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
