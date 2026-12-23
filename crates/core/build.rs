//! Buildnummer: aus welchem Stand des Quelltexts dieses Programm gebaut ist (siehe `src/build.rs`).
//!
//! Ein unveränderter Stand hat überall dieselbe Nummer, den Zeitpunkt des Commits (UTC). Ist der
//! Quelltext geändert oder fehlt git, gilt der Zeitpunkt des Bauens.

use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    // im Container von GitHub gehört der Ordner einem anderen Benutzer
    let out = Command::new("git").args(["-c", "safe.directory=*"]).args(args).env("TZ", "UTC").output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Jetzt als „261223.2104“ (UTC); Kalenderrechnung nach Howard Hinnant.
fn now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let z = secs / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + u64::from(month <= 2);
    format!("{:02}{month:02}{day:02}.{:02}{:02}", year % 100, secs / 3600 % 24, secs / 60 % 60)
}

fn main() {
    let release = std::env::var("PROFILE").is_ok_and(|p| p == "release");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    for f in ["HEAD", "logs/HEAD"] {
        if let Some(p) = git(&["rev-parse", "--git-path", f]).filter(|p| Path::new(p).exists()) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    // Nur das fertige Programm achtet auf jede Änderung; beim Entwickeln müsste sonst nach jeder der
    // ganze Kern neu übersetzt werden.
    if release {
        for d in ["../../crates", "../../apps", "../../assets", "../../Cargo.lock"] {
            if Path::new(d).exists() {
                println!("cargo:rerun-if-changed={d}");
            }
        }
    }
    let commit = git(&["rev-parse", "--short=7", "HEAD"]);
    let changed = release && git(&["status", "--porcelain", "--untracked-files=no", "--", "../../crates", "../../apps", "../../assets"]).is_some_and(|s| !s.is_empty());
    let number = commit.as_ref().filter(|_| !changed).and_then(|_| git(&["log", "-1", "--format=%cd", "--date=format-local:%y%m%d.%H%M"])).filter(|n| !n.is_empty()).unwrap_or_else(now);
    let commit = commit.or_else(|| std::env::var("GITHUB_SHA").ok().and_then(|s| s.get(..7).map(str::to_string))).unwrap_or_default();
    println!("cargo:rustc-env=MINDFREI_BUILD={number}");
    println!("cargo:rustc-env=MINDFREI_COMMIT={commit}{}", if changed { "+" } else { "" });
}
