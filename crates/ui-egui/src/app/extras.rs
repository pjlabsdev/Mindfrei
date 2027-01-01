//! Mehrfachauswahl, Format übertragen, Kontextmenü, Übersichtskarte,
//! Absturzsicherung und die zusätzlichen Felder der Seitenleiste.

use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod context;
pub(in crate::app) mod selection;
mod recovery;
mod mini_bar;

pub(super) use mini_bar::MiniDrag;

/// Ordner für Wiederherstellungsdateien (wie die Craft-Apps: plattformüblicher Datenordner,
/// bei der portablen Fassung der Ordner neben dem Programm).
pub fn data_dir() -> Option<PathBuf> {
    mindfrei_core::portable::app_data_dir()
}


// ---------- Absturzprotokoll ----------

use mindfrei_core::logs::{CRASH as CRASH_FILE, CRASH_SEEN};

/// Schreibt bei einem Absturz einen Bericht (Meldung, Stelle, Aufrufstapel, Version, System)
/// in den Datenordner; beim nächsten Start zeigt Mindfrei ihn an.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_crash_log() {
    let Some(dir) = data_dir() else { return };
    // Abstürze in Grafiktreibern und Systembibliotheken gehen an Rust vorbei
    let version = format!("{} ({} {})", mindfrei_core::build::full(), std::env::consts::OS, std::env::consts::ARCH);
    if let Err(e) = mindfrei_native_crash::install("Mindfrei", &version, &dir, CRASH_FILE) {
        eprintln!("Absturzbericht: {e}");
    }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        // den Bericht gibt man weiter: weder Benutzername noch Ordner und Dateinamen
        let msg = crate::devlog::without_paths(&msg);
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let trace = crate::devlog::anonymous(&std::backtrace::Backtrace::force_capture().to_string());
        // läuft das Protokoll, kommt der Absturz hinein und seine letzten Zeilen in den Bericht
        let trail = crate::devlog::panicked(&format!("{msg} · {at}\n{trace}")).map(|t| format!("\n--- {} ---\n{t}", crate::i18n::tr("Protokoll"))).unwrap_or_default();
        let text = format!(
            "Mindfrei {} ({} {})\n{when}\nThread: {}\nStelle: {at}\nMeldung: {msg}\n\n{trace}\n{trail}",
            mindfrei_core::build::full(),
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::thread::current().name().unwrap_or("?"),
        );
        let _ = std::fs::create_dir_all(&dir);
        // fängt der Befehl den Fehler ab, läuft Mindfrei weiter: Bericht ablegen, aber beim
        // nächsten Start nicht als Absturz melden
        let file = if mindfrei_core::engine::guard::catching() { CRASH_SEEN } else { CRASH_FILE };
        let _ = std::fs::write(dir.join(file), text);
        prev(info);
    }));
}

/// Bericht vom letzten Absturz, falls noch nicht gezeigt; danach gilt er als gelesen.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn take_crash_report() -> Option<(PathBuf, String)> {
    take_crash_report_in(&data_dir()?)
}

#[cfg(not(target_arch = "wasm32"))]
fn take_crash_report_in(dir: &std::path::Path) -> Option<(PathBuf, String)> {
    let raw = String::from_utf8_lossy(&std::fs::read(dir.join(CRASH_FILE)).ok()?).into_owned();
    let seen = dir.join(CRASH_SEEN);
    std::fs::rename(dir.join(CRASH_FILE), &seen).ok()?;
    let text = crate::devlog::anonymous(&with_dates(&raw));
    if text != raw {
        let _ = std::fs::write(&seen, &text);
    }
    Some((seen, text))
}

/// Während eines Absturzes lässt sich keine Ortszeit berechnen: Der Eintrag nennt Sekunden seit 1970,
/// hier wird daraus Datum und Uhrzeit.
#[cfg(not(target_arch = "wasm32"))]
fn with_dates(text: &str) -> String {
    let line = |l: &str| {
        let (head, secs) = l.strip_prefix("=== ")?.strip_suffix(")\n")?.rsplit_once(" (unix ")?;
        let at = chrono::DateTime::from_timestamp(secs.parse().ok()?, 0)?.with_timezone(&chrono::Local);
        Some(format!("=== {head}, {}\n", at.format("%Y-%m-%d %H:%M:%S")))
    };
    text.split_inclusive('\n').map(|l| line(l).unwrap_or_else(|| l.to_string())).collect()
}

impl Mindfrei {
    /// Hinweis nach einem Absturz beim letzten Mal.
    pub(super) fn crash_window(&mut self, ctx: &egui::Context) {
        use super::dialog::{Dialog, Role};
        let tr = crate::i18n::tr;
        let Some((path, text)) = self.crash_report.clone() else { return };
        let r = Dialog::new(tr("Mindfrei wurde unerwartet beendet"))
            .width(460.0)
            .button("OK", Role::Default)
            .button("Bericht kopieren", Role::Aside)
            .show(ctx, |ui| {
                ui.label(tr("Beim letzten Mal ist Mindfrei abgestürzt. Ungespeicherte Änderungen bietet Mindfrei, wenn vorhanden, zur Wiederherstellung an."));
                ui.add_space(6.0);
                super::dialog::hint(ui, &crate::i18n::trf("Der Bericht liegt in {} und hilft, den Fehler zu finden.", &[&path.display()]));
                ui.add_space(4.0);
                let first: String = text.lines().take(5).collect::<Vec<_>>().join("\n");
                ui.label(egui::RichText::new(first).monospace().small());
            });
        if r.is("Bericht kopieren") {
            ui_copy(ctx, &text);
        } else if r.cancel || r.is("OK") {
            self.crash_report = None;
        }
    }
}

fn ui_copy(ctx: &egui::Context, text: &str) {
    ctx.copy_text(text.to_string());
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_crash_outside_rust_is_reported_with_its_date() {
        let dir = std::env::temp_dir().join(format!("mindfrei-absturz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(take_crash_report_in(&dir).is_none());
        // ein Dateiname ohne gültiges UTF-8 darf den Bericht nicht unlesbar machen
        let raw = b"=== Mindfrei 0.8.0 (linux x86_64) (unix 1790000000)\nnative crash: SIGSEGV (at 0x7f, main thread)\nin /home/ada/libGLX\xff.so+0x45\n\n";
        std::fs::write(dir.join(CRASH_FILE), raw).unwrap();
        let (seen, text) = take_crash_report_in(&dir).unwrap();
        let first = text.lines().next().unwrap();
        // je nach Zeitzone der 21. oder 22. September
        assert!(first.starts_with("=== Mindfrei 0.8.0 (linux x86_64), 2026-09-2"), "{first}");
        assert!(text.contains("SIGSEGV") && text.contains("~/libGLX") && !text.contains("ada"));
        assert_eq!(std::fs::read_to_string(&seen).unwrap(), text);
        assert!(take_crash_report_in(&dir).is_none(), "nur einmal gemeldet");
        assert_eq!(with_dates("=== a (unix x)\n=== b\nStelle: c"), "=== a (unix x)\n=== b\nStelle: c");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
