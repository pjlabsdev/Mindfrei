//! Abstürze, die keine Panik von Rust sind: ein Fehler im Grafiktreiber oder in einer Systembibliothek beendet das
//! Programm, ohne dass `std::panic` davon erfährt. [`install`] hängt dann einen Eintrag an den Absturzbericht:
//!
//! ```text
//! === Mindfrei 1.2.3 (unix 1790000000)
//! native crash: SIGSEGV (invalid memory access), code 1, address 0x10 (at 0x7f0a12345678, main thread)
//! in libGLX_vendor.so.0+0x45678
//! ```
//!
//! Die letzte Zeile nennt das Programm oder die Bibliothek, in der es passiert ist; sie fehlt, wo das System es nicht
//! sagt. Danach läuft der Absturz weiter wie ohne Mindfrei, auch der Bericht des Systems entsteht. Unter Windows
//! hinterlassen `abort` und ein beschädigter Heap nichts. Nach einer Panik mit Abbruch kommt kein zweiter Eintrag dazu.
//!
//! Übernommen aus `craft-native-crash` von craft-libs (MIT OR Apache-2.0, siehe ATTRIBUTION.md). Geändert ist nur der
//! Name der Datei, damit Verbesserungen von dort leicht nachzuziehen sind; deshalb bleiben die Kommentare englisch.

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd", windows))]
mod entry;
#[cfg(any(test, target_os = "linux"))]
mod maps;
#[cfg(any(test, windows))]
mod slot;
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
#[allow(unsafe_code)]
mod unix;
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;

// Nur für Prozessoren, für die der Test einen Befehl zum Abstürzen kennt
#[cfg(all(
    test,
    any(target_os = "linux", target_os = "macos", target_os = "freebsd", windows),
    any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")
))]
#[allow(unsafe_code)]
mod tests;

use std::io;
use std::path::Path;

/// Hängt ab jetzt jeden solchen Absturz an `file` in `dir` an; den Ordner legt es an. Auf dem Hauptfaden aufrufen,
/// damit der Eintrag ihn erkennt. Ein weiterer Aufruf ändert Namen, Version und Ort.
pub fn install(app: &str, version: &str, dir: &Path, file: &str) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "freebsd"))]
    return unix::install(entry::head(app, version)?, dir, entry::file(file)?);
    #[cfg(windows)]
    return windows::install(entry::head(app, version)?, dir, entry::file(file)?);
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "freebsd", windows)))]
    {
        let _ = (app, version, dir, file);
        Err(io::ErrorKind::Unsupported.into())
    }
}
