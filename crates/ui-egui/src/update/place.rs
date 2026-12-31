//! Wie diese Kopie installiert ist, und wie eine neue Version an ihre Stelle kommt.

use super::*;
use std::ffi::OsStr;

/// Diese Datei legt der Windows-Installer neben das Programm.
pub const MSI_MARKER: &str = "installed-by-msi.txt";

/// Wie diese Kopie installiert ist.
#[derive(Debug, Clone, PartialEq)]
pub enum Install {
    MacApp(PathBuf),
    /// entpacktes Zip
    Exe(PathBuf),
    /// mit dem Windows-Installer
    Msi(PathBuf),
    /// eine einzelne AppImage-Datei
    AppImage(PathBuf),
    /// über die Paketverwaltung (deb, rpm)
    System,
}

pub fn this_install() -> Option<Install> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    if cfg!(target_os = "macos") {
        if let Some(app) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
            return Some(Install::MacApp(app.to_path_buf()));
        }
    }
    if cfg!(windows) && exe.parent().is_some_and(|d| d.join(MSI_MARKER).exists()) {
        return Some(Install::Msi(exe));
    }
    if cfg!(target_os = "linux") {
        let var = |n| std::env::var_os(n).map(PathBuf::from);
        return Some(linux_install(exe, var("APPIMAGE"), var("APPDIR")));
    }
    Some(Install::Exe(exe))
}

/// Unter Linux verrät der Ort die Art. `APPIMAGE` allein genügt nicht: Wer Mindfrei aus dem Terminal
/// eines anderen AppImage startet, erbt dessen Variablen.
pub(super) fn linux_install(exe: PathBuf, appimage: Option<PathBuf>, appdir: Option<PathBuf>) -> Install {
    if let (Some(file), Some(dir)) = (appimage, appdir) {
        let dir = dir.canonicalize().unwrap_or(dir);
        if !dir.as_os_str().is_empty() && exe.starts_with(&dir) {
            return Install::AppImage(file);
        }
    }
    if exe.starts_with("/usr") && !exe.starts_with("/usr/local") {
        return Install::System;
    }
    Install::Exe(exe)
}

/// Neue Version an die Stelle der laufenden setzen. Rückgabe: Programm für den Neustart.
pub fn install(bytes: &[u8], inst: &Install) -> Result<PathBuf, String> {
    match inst {
        Install::MacApp(app) => staged(bytes, app, |stage| replace_app(stage, app)),
        Install::Exe(exe) => staged(bytes, exe, |stage| replace_exe(stage, exe)),
        Install::Msi(exe) => run_msi(bytes, exe),
        Install::AppImage(file) => replace_file(bytes, file),
        Install::System => Err(SYSTEM_HINT.into()),
    }
}

/// Hinweis für Installationen, die der Paketverwaltung gehören.
pub const SYSTEM_HINT: &str = "Mindfrei wurde als Systempaket installiert. Bitte das neue Paket von der Release-Seite laden und wie beim ersten Mal installieren.";

/// Paket in einen Ordner neben dem Ziel entpacken, einsetzen und den Ordner wieder entfernen.
fn staged(bytes: &[u8], target: &Path, put: impl FnOnce(&Path) -> Result<PathBuf, String>) -> Result<PathBuf, String> {
    let base = target.parent().ok_or("Installationsort nicht gefunden")?;
    let stage = base.join(format!(".mindfrei-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| mindfrei_core::disk::failed(&stage, &e))?;
    let result = unzip(bytes, &stage).and_then(|()| put(&stage));
    let _ = std::fs::remove_dir_all(&stage);
    result
}

fn replace_app(stage: &Path, app: &Path) -> Result<PathBuf, String> {
    let new_app = std::fs::read_dir(stage)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or("im Paket fehlt die App")?;
    let old = app.with_extension("app.alt");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(app, &old).map_err(|e| format!("alte Version nicht verschiebbar: {e}"))?;
    if let Err(e) = std::fs::rename(&new_app, app) {
        let _ = std::fs::rename(&old, app);
        return Err(format!("neue Version nicht einsetzbar: {e}"));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(app.to_path_buf())
}

fn exe_name(n: &str) -> String {
    if cfg!(windows) { format!("{n}.exe") } else { n.to_string() }
}

fn replace_exe(stage: &Path, exe: &Path) -> Result<PathBuf, String> {
    let dir = exe.parent().ok_or("kein Ordner")?;
    // ohne die laufende Datei im Paket wäre „installiert“ gelogen
    let own = exe.file_name().ok_or("kein Dateiname")?.to_string_lossy().to_string();
    if !stage.join(&own).exists() {
        return Err(format!("im Paket fehlt {own}"));
    }
    for name in NAMES {
        let file = exe_name(name);
        let new = stage.join(&file);
        if !new.exists() {
            continue;
        }
        let target = dir.join(&file);
        let old = target.with_extension("old");
        let _ = std::fs::remove_file(&old);
        if target.exists() {
            moved(&target, &old).map_err(|e| format!("{}: {e}", target.display()))?;
        }
        if let Err(e) = std::fs::rename(&new, &target).or_else(|_| std::fs::copy(&new, &target).map(|_| ())) {
            let lost = put_back(&old, &target).err().unwrap_or_default();
            return Err(format!("{}: {e}{lost}", target.display()));
        }
    }
    Ok(dir.join(own))
}

/// Eine einzelne Programmdatei ersetzen. Die laufende Kopie behält ihre alten Daten.
pub(super) fn replace_file(bytes: &[u8], file: &Path) -> Result<PathBuf, String> {
    let mut name = file.file_name().ok_or("kein Dateiname")?.to_os_string();
    name.push(".neu");
    let new = file.with_file_name(name);
    let put = || -> std::io::Result<()> {
        std::fs::write(&new, bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
        }
        std::fs::rename(&new, file)
    };
    put().map_err(|e| {
        let _ = std::fs::remove_file(&new);
        format!("{}: {e}", file.display())
    })?;
    Ok(file.to_path_buf())
}

/// Installer ausführen. Die laufenden Programme weichen vorher auf `.old` aus, damit Windows ihre
/// Dateien ersetzen kann; schlägt der Installer fehl, kommen sie zurück.
fn run_msi(bytes: &[u8], exe: &Path) -> Result<PathBuf, String> {
    let dir = exe.parent().ok_or("Installationsort nicht gefunden")?;
    let msi = std::env::temp_dir().join(format!("mindfrei-update-{}.msi", std::process::id()));
    std::fs::write(&msi, bytes).map_err(|e| mindfrei_core::disk::failed(&msi, &e))?;
    let pairs: Vec<(PathBuf, PathBuf)> = NAMES.iter().map(|n| dir.join(exe_name(n))).map(|t| (t.with_extension("old"), t)).collect();
    for (old, target) in &pairs {
        let _ = std::fs::remove_file(old);
        if target.exists() {
            let _ = moved(target, old);
        }
    }
    let log = std::env::temp_dir().join("mindfrei-update.log");
    let status = std::process::Command::new("msiexec")
        .arg("/i")
        .arg(&msi)
        .args(["/passive", "/norestart", "/l*v"])
        .arg(&log)
        .status();
    let _ = std::fs::remove_file(&msi);
    // 3010 = fertig, Windows möchte irgendwann neu starten
    let ok = status.as_ref().is_ok_and(|s| matches!(s.code(), Some(0 | 3010))) && exe.exists();
    if ok {
        return Ok(exe.to_path_buf());
    }
    let lost: String = pairs.iter().filter_map(|(old, target)| put_back(old, target).err()).collect();
    Err(match status {
        Ok(s) => format!("Der Installer wurde nicht fertig (Code {}). Protokoll: {}{lost}", s.code().unwrap_or(-1), log.display()),
        Err(e) => format!("msiexec: {e}{lost}"),
    })
}

/// Datei umbenennen. Ein Virenscanner oder die Windows-Suche hält eine gerade bewegte Datei oft kurz
/// fest; dann ein paar Sekunden lang weiter versuchen.
pub(super) fn moved(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(_) if tries < 50 && from.exists() => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            done => return done,
        }
    }
}

/// Die alte Fassung nach einem gescheiterten Update zurück an ihren Platz, notfalls als Kopie: Ohne sie
/// wäre Mindfrei weg. Der Fehler ist ein Nachsatz für die Meldung.
fn put_back(old: &Path, target: &Path) -> Result<(), String> {
    if target.exists() || !old.exists() {
        return Ok(());
    }
    moved(old, target).or_else(|_| std::fs::copy(old, target).map(|_| ())).map_err(|e| format!(" {}: {e}", target.display()))
}

/// Neue Version starten (die laufende beendet sich danach selbst).
pub fn relaunch(target: &Path) -> Result<(), String> {
    let mut cmd = if cfg!(target_os = "macos") && target.extension().is_some_and(|e| e == "app") {
        when_gone(std::process::id(), "open", &[OsStr::new("-n"), target.as_os_str()])
    } else {
        std::process::Command::new(target)
    };
    // das neue AppImage setzt seine Variablen selbst
    cmd.env_remove("APPIMAGE").env_remove("APPDIR");
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Wartet, bis das Programm `pid` beendet ist, höchstens eine Minute, und führt dann `program` aus.
/// Liefen am Mac beide Fassungen zugleich, stünden zwei Symbole im Dock: Das feste gehört noch zur alten.
pub(super) fn when_gone(pid: u32, program: &str, args: &[&OsStr]) -> std::process::Command {
    const WAIT: &str = r#"n=0
while kill -0 "$0" 2>/dev/null && [ $n -lt 600 ]; do sleep 0.1; n=$((n+1)); done
"$@" || { sleep 1; "$@"; }"#;
    let mut c = std::process::Command::new("/bin/sh");
    c.arg("-c").arg(WAIT).arg(pid.to_string()).arg(program).args(args);
    c
}

/// Reste eines früheren Updates (.old-Dateien) aufräumen.
pub fn cleanup() {
    if let Some(Install::Exe(exe) | Install::Msi(exe)) = this_install() {
        for name in NAMES {
            if let Some(d) = exe.parent() {
                let _ = std::fs::remove_file(d.join(format!("{name}.old")));
            }
        }
    }
}
