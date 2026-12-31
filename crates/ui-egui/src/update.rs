//! Aktualisierung über GitHub-Releases, nach dem Muster von craft-update der Crafting Apps:
//! neueste Version abfragen, passendes Paket für Betriebssystem und Prozessor wählen,
//! herunterladen, prüfen, die laufende Kopie austauschen und neu starten.
//!
//! | Installiert als | Austausch |
//! |---|---|
//! | macOS `.app` | neues Bundle neben das alte entpacken, umbenennen, alte Kopie entfernen |
//! | Windows `.exe` | laufende exe in `.old` umbenennen (Windows sperrt sie), neue daneben legen |
//! | Linux Binärdatei | wie Windows (Umbenennen geht auch während des Laufs) |
//! | Windows-Installer | laufende exe umbenennen, neuen Installer ausführen |
//! | Linux AppImage | die eine Datei ersetzen |
//! | Linux deb/rpm | gar nicht: das ist Sache der Paketverwaltung |
//!
//! Ein Paket wird erst angerührt, wenn seine SHA-256-Prüfsumme stimmt (siehe `verify`).

use serde_json::Value;
use std::path::{Path, PathBuf};

pub const REPO: &str = "pjlabsdev/Mindfrei";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_DOWNLOAD: u64 = 400 << 20;

mod place;
mod verify;
pub use place::*;
pub use verify::*;

#[derive(Clone, Debug)]
pub struct Asset {
    pub name: String,
    pub url: String,
    /// API-Adresse (für private Repos mit Token)
    pub api_url: String,
    pub size: u64,
    /// Prüfsumme, die GitHub zu jeder Datei nennt („sha256:…“)
    pub digest: Option<String>,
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
                            digest: x["digest"].as_str().map(str::to_string),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// Paketname für eine Art der Installation, wie ihn die CI veröffentlicht; `None` = kein Paket zum Selbsteinsetzen.
pub fn package_suffix(inst: &Install) -> Option<&'static str> {
    Some(match inst {
        Install::System => return None,
        Install::AppImage(_) => "linux-x86_64.AppImage",
        Install::Msi(_) => "windows-x86_64.msi",
        Install::MacApp(_) | Install::Exe(_) => platform_suffix(),
    })
}

/// Zip-Paket dieser Plattform.
fn platform_suffix() -> &'static str {
    if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") { "macos-arm64-app.zip" } else { "macos-x86_64-app.zip" }
    } else if cfg!(windows) {
        "windows-x86_64.zip"
    } else if cfg!(target_arch = "aarch64") {
        "linux-aarch64.zip"
    } else {
        "linux-x86_64.zip"
    }
}

const NAMES: [&str; 2] = ["mindfrei", "mindfrei-cli"];

pub fn pick_asset<'a>(assets: &'a [Asset], inst: &Install) -> Option<&'a Asset> {
    let want = format!("mindfrei-{}", package_suffix(inst)?);
    assets.iter().find(|a| a.name == want)
}

/// Ist die Version schon veröffentlicht, ihr Paket für diese Installation aber noch nicht hochgeladen? Das
/// Bauen dauert nach der Veröffentlichung bis zu einer Stunde.
pub fn still_building(rel: &Release, inst: Option<&Install>) -> bool {
    inst.is_some_and(|i| package_suffix(i).is_some() && pick_asset(&rel.assets, i).is_none())
}

fn token() -> Option<String> {
    std::env::var("MINDFREI_GITHUB_TOKEN").ok().filter(|t| !t.trim().is_empty())
}

fn agent(limit_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(limit_secs)))
        .user_agent(concat!("Mindfrei/", env!("CARGO_PKG_VERSION")))
        // Zertifikate des Betriebssystems (auch Firmen-Proxys mit eigener Zertifizierungsstelle)
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

/// Neueste Version abfragen; `Ok(None)` = schon aktuell.
pub fn check() -> Result<Option<Release>, String> {
    check_within(30)
}

/// Wie [`check`], gibt aber nach so vielen Sekunden auf.
pub(crate) fn check_within(secs: u64) -> Result<Option<Release>, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let mut req = agent(secs).get(&url).header("Accept", "application/vnd.github+json");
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

/// Obergrenze fürs Herunterladen: auch langsame Leitungen sollen das Paket ganz bekommen.
const DOWNLOAD_SECS: u64 = 30 * 60;

/// Paket herunterladen und prüfen: Größe, Prüfsumme und Dateiart.
pub fn download(rel: &Release, a: &Asset, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    // erst die Liste: ohne Prüfsumme lohnt der große Download nicht
    let sums = match rel.assets.iter().find(|x| x.name == SUMS_FILE) {
        Some(x) => Some(String::from_utf8_lossy(&fetch(x, &|_, _| {})?).into_owned()),
        None => None,
    };
    let want = expected_sums(a, sums.as_deref())?;
    let out = fetch(a, progress)?;
    check_sum(&out, &want)?;
    check_kind(&a.name, &out)?;
    Ok(out)
}

/// Eine Datei an fester Adresse laden, deren Größe und Prüfsumme bekannt sind.
pub(crate) fn fetch_known(url: &str, size: u64, sha256: &str) -> Result<Vec<u8>, String> {
    let a = Asset { name: String::new(), url: url.into(), api_url: String::new(), size, digest: None };
    let out = fetch(&a, &|_, _| {})?;
    check_sum(&out, &[sha256.to_string()])?;
    Ok(out)
}

/// Eine Datei des Releases laden (mit Größenprüfung).
fn fetch(a: &Asset, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let (url, api) = match token() {
        Some(_) if !a.api_url.is_empty() => (a.api_url.as_str(), true),
        _ => (a.url.as_str(), false),
    };
    let mut req = agent(DOWNLOAD_SECS).get(url);
    if api {
        req = req.header("Accept", "application/octet-stream");
        if let Some(t) = token() {
            req = req.header("Authorization", &format!("Bearer {t}"));
        }
    }
    let mut resp = req.call().map_err(|e| format!("Download fehlgeschlagen: {e}"))?;
    let mut out = Vec::with_capacity(a.size.min(MAX_DOWNLOAD) as usize);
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
    Ok(out)
}

/// Pfad ohne `.` und `..` (rein textuell, ohne das Dateisystem zu fragen); `None`, wenn `..` über die Wurzel hinausgeht.
#[cfg(unix)]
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
        let Some(rel) = f.enclosed_name() else { return Err(format!("unsicherer Pfad im Paket: {}", String::from_utf8_lossy(f.name_raw()))) };
        let out = dest.join(rel);
        // nie durch einen zuvor entpackten Link hindurch schreiben
        if through_link(dest, &out) {
            return Err(format!("unsicherer Pfad im Paket: {}", String::from_utf8_lossy(f.name_raw())));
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
                    return Err(format!("unsicherer Link im Paket: {}", String::from_utf8_lossy(f.name_raw())));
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

#[cfg(test)]
mod tests;
