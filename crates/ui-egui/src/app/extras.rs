//! Mehrfachauswahl, Format übertragen, Kontextmenü, Übersichtskarte, Drag & Drop,
//! Absturzsicherung und die zusätzlichen Felder der Seitenleiste.

use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};

mod context;
mod selection;
mod recovery;
mod node_tools;

/// Ordner für Wiederherstellungsdateien (wie die Craft-Apps: plattformüblicher Datenordner,
/// bei der portablen Fassung der Ordner neben dem Programm).
pub fn data_dir() -> Option<PathBuf> {
    mindfrei_core::portable::data_dir().or_else(|| data_dir_named("Mindfrei"))
}

fn data_dir_named(name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support").join(name))
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA").map(|h| PathBuf::from(h).join(name))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join(name))
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = name;
        None
    }
}

const IMAGE_EXT: [&str; 7] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif"];
const MAP_EXT: [&str; 11] = ["mm", "emmx", "xmind", "mmap", "itmz", "smmx", "mindnode", "mup", "opml", "md", "txt"];


// ---------- Absturzprotokoll ----------

const CRASH_FILE: &str = "Absturzbericht.txt";
const CRASH_SEEN: &str = "Absturzbericht (gelesen).txt";

/// Schreibt bei einem Absturz einen Bericht (Meldung, Stelle, Aufrufstapel, Version, System)
/// in den Datenordner; beim nächsten Start zeigt Mindfrei ihn an.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_crash_log() {
    let Some(dir) = data_dir() else { return };
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let when = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let trace = std::backtrace::Backtrace::force_capture();
        // läuft das Protokoll, kommt der Absturz hinein und seine letzten Zeilen in den Bericht
        let trail = crate::devlog::panicked(&format!("{msg} · {at}\n{trace}")).map(|t| format!("\n--- {} ---\n{t}", crate::i18n::tr("Protokoll"))).unwrap_or_default();
        let text = format!(
            "Mindfrei {} ({} {})\n{when}\nThread: {}\nStelle: {at}\nMeldung: {msg}\n\n{trace}\n{trail}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::thread::current().name().unwrap_or("?"),
        );
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(CRASH_FILE), text);
        prev(info);
    }));
}

/// Bericht vom letzten Absturz, falls noch nicht gezeigt; danach gilt er als gelesen.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn take_crash_report() -> Option<(PathBuf, String)> {
    let dir = data_dir()?;
    let text = std::fs::read_to_string(dir.join(CRASH_FILE)).ok()?;
    let seen = dir.join(CRASH_SEEN);
    std::fs::rename(dir.join(CRASH_FILE), &seen).ok()?;
    Some((seen, text))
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
