//! Aktualisierung über GitHub-Releases, nach dem Muster von craft-update der Crafting Apps:
//! neueste Version abfragen, passendes Paket für Betriebssystem und Prozessor wählen,
//! herunterladen, prüfen, die laufende Kopie austauschen und neu starten.
//!
//! | Installiert als | Austausch |
//! |---|---|
//! | macOS `.app` | neues Bundle neben das alte entpacken, umbenennen, alte Kopie entfernen |
//! | Windows `.exe` | laufende exe in `.old` umbenennen (Windows sperrt sie), neue daneben legen |
//! | Linux Binärdatei | wie Windows (Umbenennen geht auch während des Laufs) |

use serde_json::Value;
use std::path::{Path, PathBuf};

pub const REPO: &str = "pjlabsdev/Mindfrei";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_DOWNLOAD: u64 = 400 << 20;

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    /// API-Adresse (für private Repos mit Token)
    pub api_url: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub page: String,
    pub assets: Vec<Asset>,
}

/// Version „v1.2.3“, „1.2“ … als Zahlen; Vorabversionen („-beta“) zählen weniger.
pub fn parse_version(s: &str) -> Option<(Vec<u64>, bool)> {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = match s.split_once(['-', '+']) {
        Some((c, _)) => (c, true),
        None => (s, false),
    };
    let nums: Option<Vec<u64>> = core.split('.').map(|p| p.parse().ok()).collect();
    nums.filter(|n| !n.is_empty()).map(|n| (n, pre))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let (Some((a, apre)), Some((b, bpre))) = (parse_version(candidate), parse_version(current)) else { return false };
    let len = a.len().max(b.len());
    for i in 0..len {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    !apre && bpre
}

pub fn parse_release(v: &Value) -> Option<Release> {
    let tag = v["tag_name"].as_str()?.to_string();
    Some(Release {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        tag,
        notes: v["body"].as_str().unwrap_or("").to_string(),
        page: v["html_url"].as_str().unwrap_or("").to_string(),
        assets: v["assets"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| {
                        Some(Asset {
                            name: x["name"].as_str()?.to_string(),
                            url: x["browser_download_url"].as_str().unwrap_or("").to_string(),
                            api_url: x["url"].as_str().unwrap_or("").to_string(),
                            size: x["size"].as_u64().unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Paketname dieser Plattform, wie ihn die CI veröffentlicht.
pub fn platform_suffixes() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") { &["macos-arm64-app.zip", "macos-arm64-15-app.zip"] } else { &["macos-x86_64-app.zip"] }
    } else if cfg!(windows) {
        &["windows-x86_64.zip"]
    } else if cfg!(target_arch = "aarch64") {
        &["linux-aarch64.zip"]
    } else {
        &["linux-x86_64.zip"]
    }
}

/// Frühere Namen der Programmdateien (bis 0.4.0 hieß die App PJmind).
const LEGACY: [&str; 2] = ["pjmind", "pjmind-cli"];
const NAMES: [&str; 2] = ["mindfrei", "mindfrei-cli"];

pub fn pick_asset(assets: &[Asset]) -> Option<&Asset> {
    // neuer Name zuerst; Pakete unter dem alten Namen nur, wenn ein Release noch keine neuen hat
    ["mindfrei", "pjmind"].iter().find_map(|prefix| {
        platform_suffixes().iter().find_map(|suf| assets.iter().find(|a| a.name.ends_with(&format!("{prefix}-{suf}"))))
    })
}

fn token() -> Option<String> {
    ["MINDFREI_GITHUB_TOKEN", "PJMIND_GITHUB_TOKEN"].iter().find_map(|k| std::env::var(k).ok().filter(|t| !t.trim().is_empty()))
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent(concat!("Mindfrei/", env!("CARGO_PKG_VERSION")))
        // Zertifikate des Betriebssystems (auch Firmen-Proxys mit eigener Zertifizierungsstelle)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

/// Neueste Version abfragen; `Ok(None)` = schon aktuell.
pub fn check() -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut req = agent().get(&url).header("Accept", "application/vnd.github+json");
    if let Some(t) = token() {
        req = req.header("Authorization", &format!("Bearer {t}"));
    }
    let mut resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(404)) => return Err("Noch keine Version veröffentlicht (oder das Projekt ist privat).".into()),
        Err(ureq::Error::StatusCode(403)) => return Err("GitHub begrenzt gerade die Abfragen – bitte später erneut versuchen.".into()),
        Err(e) => return Err(format!("Keine Verbindung zu GitHub: {e}")),
    };
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let rel = parse_release(&v).ok_or("unerwartete Antwort von GitHub")?;
    Ok(is_newer(&rel.version, CURRENT).then_some(rel))
}

/// Paket herunterladen (mit Größenprüfung).
pub fn download(a: &Asset, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let (url, api) = match token() {
        Some(_) if !a.api_url.is_empty() => (a.api_url.as_str(), true),
        _ => (a.url.as_str(), false),
    };
    let mut req = agent().get(url);
    if api {
        req = req.header("Accept", "application/octet-stream");
        if let Some(t) = token() {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
    }
    let mut resp = req.call().map_err(|e| format!("Download fehlgeschlagen: {e}"))?;
    let mut out = Vec::with_capacity(a.size as usize);
    let mut reader = resp.body_mut().with_config().limit(MAX_DOWNLOAD).reader();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        progress(out.len() as u64, a.size);
    }
    if a.size > 0 && out.len() as u64 != a.size {
        return Err(format!("Download unvollständig ({} von {} Bytes)", out.len(), a.size));
    }
    if !out.starts_with(b"PK") {
        return Err("Download ist kein ZIP-Paket".into());
    }
    Ok(out)
}

/// Pfad ohne `.` und `..` (rein textuell, ohne das Dateisystem zu fragen); `None`, wenn `..` über die Wurzel hinausgeht.
fn normalize(p: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    Some(out)
}

/// Liegt zwischen `dest` und `out` ein symbolischer Link?
fn through_link(dest: &Path, out: &Path) -> bool {
    let Ok(rel) = out.strip_prefix(dest) else { return true };
    let mut cur = dest.to_path_buf();
    for c in rel.components() {
        cur.push(c);
        if std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_symlink()) {
            return true;
        }
    }
    false
}

/// ZIP in einen Ordner entpacken (Pfade außerhalb werden abgelehnt, Rechte bleiben erhalten).
pub fn unzip(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = f.enclosed_name() else { return Err(format!("unsicherer Pfad im Paket: {}", f.name())) };
        let out = dest.join(rel);
        // nie durch einen zuvor entpackten Link hindurch schreiben
        if through_link(dest, &out) {
            return Err(format!("unsicherer Pfad im Paket: {}", f.name()));
        }
        if f.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        #[cfg(unix)]
        let mode = f.unix_mode();
        let is_link = {
            #[cfg(unix)]
            {
                mode.is_some_and(|m| m & 0o170000 == 0o120000)
            }
            #[cfg(not(unix))]
            {
                false
            }
        };
        if is_link {
            // macOS-Bundles enthalten Symlinks (Frameworks); Ziel innerhalb des Pakets anlegen
            #[cfg(unix)]
            {
                use std::io::Read;
                let mut target = String::new();
                f.read_to_string(&mut target).map_err(|e| e.to_string())?;
                let inside = out.parent().and_then(|p| normalize(&p.join(&target))).is_some_and(|t| t.starts_with(dest) && t != dest);
                if target.starts_with('/') || !inside {
                    return Err(format!("unsicherer Link im Paket: {}", f.name()));
                }
                std::os::unix::fs::symlink(&target, &out).map_err(|e| e.to_string())?;
            }
            continue;
        }
        let mut w = std::fs::File::create(&out).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(m & 0o777));
        }
    }
    Ok(())
}

/// Wie diese Kopie installiert ist.
#[derive(Debug, Clone)]
pub enum Install {
    MacApp(PathBuf),
    Exe(PathBuf),
}

pub fn this_install() -> Option<Install> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    if cfg!(target_os = "macos") {
        if let Some(app) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")) {
            return Some(Install::MacApp(app.to_path_buf()));
        }
    }
    Some(Install::Exe(exe))
}

/// Neue Version an die Stelle der laufenden setzen. Rückgabe: Programm für den Neustart.
pub fn install(bytes: &[u8]) -> Result<PathBuf, String> {
    let inst = this_install().ok_or("Installationsort nicht gefunden")?;
    let base = match &inst {
        Install::MacApp(app) => app.parent().map(Path::to_path_buf),
        Install::Exe(exe) => exe.parent().map(Path::to_path_buf),
    }
    .ok_or("Installationsort nicht gefunden")?;
    let stage = base.join(format!(".mindfrei-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    let result = (|| {
        unzip(bytes, &stage)?;
        match &inst {
            Install::MacApp(app) => {
                let new_app = std::fs::read_dir(&stage)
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
                Ok(app.clone())
            }
            Install::Exe(exe) => {
                let dir = exe.parent().ok_or("kein Ordner")?;
                let exe_name = |n: &str| if cfg!(windows) { format!("{n}.exe") } else { n.to_string() };
                // ohne die laufende Datei im Paket wäre „installiert“ gelogen
                let own = exe.file_name().ok_or("kein Dateiname")?.to_string_lossy().to_string();
                let legacy = LEGACY.iter().any(|n| exe_name(n) == own);
                let new_own = if legacy { exe_name(NAMES[0]) } else { own.clone() };
                if !stage.join(&new_own).exists() {
                    return Err(format!("im Paket fehlt {new_own}"));
                }
                for name in NAMES.iter().chain(LEGACY.iter()) {
                    let file = exe_name(name);
                    let new = stage.join(&file);
                    if !new.exists() {
                        continue;
                    }
                    let target = dir.join(&file);
                    let old = target.with_extension("old");
                    let _ = std::fs::remove_file(&old);
                    if target.exists() {
                        std::fs::rename(&target, &old).map_err(|e| format!("{}: {e}", target.display()))?;
                    }
                    if let Err(e) = std::fs::rename(&new, &target).or_else(|_| std::fs::copy(&new, &target).map(|_| ())) {
                        let _ = std::fs::rename(&old, &target);
                        return Err(format!("{}: {e}", target.display()));
                    }
                }
                // alte Installation unter dem Namen PJmind: die alten Dateien weglegen (Aufräumen beim nächsten Start)
                if legacy {
                    for name in LEGACY {
                        let target = dir.join(exe_name(name));
                        if target.exists() && !stage.join(exe_name(name)).exists() {
                            let _ = std::fs::rename(&target, target.with_extension("old"));
                        }
                    }
                }
                Ok(dir.join(new_own))
            }
        }
    })();
    let _ = std::fs::remove_dir_all(&stage);
    result
}

/// Neue Version starten (die laufende beendet sich danach selbst).
pub fn relaunch(target: &Path) -> Result<(), String> {
    let mut cmd = if cfg!(target_os = "macos") && target.extension().is_some_and(|e| e == "app") {
        let mut c = std::process::Command::new("open");
        c.arg("-n").arg(target);
        c
    } else {
        std::process::Command::new(target)
    };
    cmd.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Reste eines früheren Updates (.old-Dateien) aufräumen.
pub fn cleanup() {
    if let Some(Install::Exe(exe)) = this_install() {
        for name in NAMES.iter().chain(LEGACY.iter()) {
            let file = format!("{name}.old");
            if let Some(d) = exe.parent() {
                let _ = std::fs::remove_file(d.join(file));
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
    fn asset_prefers_new_name() {
        let a = |n: &str| Asset { name: n.into(), url: String::new(), api_url: String::new(), size: 1 };
        let suf = platform_suffixes()[0];
        let both = vec![a(&format!("pjmind-{suf}")), a(&format!("mindfrei-{suf}"))];
        assert_eq!(pick_asset(&both).unwrap().name, format!("mindfrei-{suf}"));
        let old = vec![a(&format!("pjmind-{suf}"))];
        assert_eq!(pick_asset(&old).unwrap().name, format!("pjmind-{suf}"));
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
}
