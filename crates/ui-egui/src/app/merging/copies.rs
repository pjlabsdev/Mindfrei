//! Konfliktkopien: Was eindeutig eine ist, arbeitet Mindfrei von selbst ein, bei allem anderen fragt es.

use super::*;
use mindfrei_core::merge::says_conflict;
use std::path::{Path, PathBuf};

/// So viele gewollte Kopien merkt sich Mindfrei.
const KEPT: usize = 500;

/// Name dieses Rechners, wie ihn OneDrive an Konfliktkopien hängt.
pub(super) fn computer() -> Option<&'static str> {
    static NAME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let find = || {
        #[cfg(unix)]
        let name = gethostname::gethostname().into_string().ok();
        #[cfg(not(unix))]
        let name = std::env::var("COMPUTERNAME").ok();
        name.map(|n| n.trim_end_matches(".local").to_string()).filter(|n| !n.is_empty())
    };
    NAME.get_or_init(find).as_deref()
}

/// Liste der Kopien, die jemand behalten will: Prüfsumme von Ort und Inhalt je Zeile.
fn kept_file() -> Option<PathBuf> {
    super::news::folder().map(|d| d.join("Behaltene Kopien.txt"))
}

fn print_of(copy: &Path) -> Option<String> {
    let data = mindfrei_core::disk::read(copy).ok()?;
    let name = copy.file_name()?.to_string_lossy().into_owned();
    Some(format!("{:016x}", crate::engine::Session::print(&[name.as_bytes(), b"\n", &data].concat())))
}

/// Nach dieser Kopie nicht mehr fragen, solange sie bleibt, wie sie ist.
pub(super) fn keep(copy: &Path) {
    let (Some(file), Some(print)) = (kept_file(), print_of(copy)) else { return };
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let mut all: Vec<&str> = old.lines().filter(|l| *l != print).collect();
    all.push(&print);
    let from = all.len().saturating_sub(KEPT);
    // ohne Schreibrecht fragt Mindfrei beim nächsten Öffnen eben wieder
    let _ = file.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&file, all[from..].join("\n"));
}

fn is_kept(copy: &Path) -> bool {
    let list = kept_file().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    !list.is_empty() && print_of(copy).is_some_and(|p| list.lines().any(|l| l == p))
}

impl Mindfrei {
    /// Sieht die gefundenen Kopien durch. Mit AutoSpeichern kommen eindeutige Konfliktkopien ohne Rückfrage
    /// herein. Schreibgeschützt geöffnet geschieht nichts: Das Ergebnis ließe sich nicht speichern.
    pub(super) fn sort_copies(&mut self, found: Vec<PathBuf>) {
        for c in found {
            let Some(path) = self.s.path.clone().filter(|_| !self.s.read_only) else { return };
            if self.conflict_copies.contains(&c) {
                continue;
            }
            let telling = says_conflict(&path, &c, computer());
            if self.s.has_news(&c) {
                if telling && self.autosave && !self.disk_conflict {
                    self.merge_copy(&c);
                } else if !is_kept(&c) {
                    self.conflict_copies.push(c);
                }
            } else if telling && self.s.is_spent(&c) && !is_kept(&c) {
                // alles daraus ist schon da: in den Versionsverlauf damit
                self.put_away(&c);
            }
        }
    }

    fn put_away(&mut self, copy: &Path) {
        #[cfg(target_os = "macos")]
        let data = mindfrei_core::disk::read(copy).ok();
        if let Err(e) = self.s.put_away(copy) {
            self.failed(&format!("Zusammengeführt, aber die Kopie liegt noch im Ordner: {e}"));
        } else {
            #[cfg(target_os = "macos")]
            if let (Some(path), Some(data)) = (&self.s.path, data) {
                icloud::settle(path, &data);
            }
        }
    }

    /// Eine Konfliktkopie liegt neben der Mindmap: anbieten, sie zu übernehmen.
    pub(in crate::app) fn conflict_copy_dialog(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        const KEEP: &str = "Kopie behalten";
        let Some(copy) = self.conflict_copies.first().cloned().filter(|_| !self.confirm && !self.disk_conflict && self.recovery.is_none() && self.password_dlg.is_none()) else { return };
        let file = copy.file_name().unwrap_or_default().to_string_lossy().to_string();
        let (what, why) = (
            crate::i18n::trf("Zu „{}“ gibt es eine zweite Fassung: „{}“.", &[&self.title_text(), &file]),
            crate::i18n::tr("Meist entsteht sie, wenn zwei Personen gleichzeitig speichern. Beim Zusammenführen kommen ihre Änderungen in diese Mindmap, und die Kopie wandert in den Versionsverlauf."),
        );
        let r = Dialog::new("Mindfrei").id("konfliktkopie").width(420.0).button("Zusammenführen", Role::Default).button(KEEP, Role::Cancel).show(ctx, |ui| {
            ui.label(crate::app::dialog::lead(ui, what));
            ui.add_space(2.0);
            dialog::hint(ui, why);
        });
        if r.is("Zusammenführen") {
            self.conflict_copies.remove(0);
            self.merge_copy(&copy);
        } else if r.cancel || r.is(KEEP) {
            self.conflict_copies.remove(0);
            if r.is(KEEP) {
                keep(&copy);
            }
        }
    }

    /// Übernimmt eine Konfliktkopie, speichert und räumt sie weg. Geht etwas schief, bleibt sie liegen.
    pub(super) fn merge_copy(&mut self, copy: &std::path::Path) {
        if !self.commit_document_edits() {
            return;
        }
        let Some(told) = self.merge_versions(json!({"path": copy.to_string_lossy()})) else { return };
        if !self.save(false) {
            return;
        }
        self.status = told;
        self.put_away(copy);
    }
}
