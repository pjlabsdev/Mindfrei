//! Zuletzt geöffnete Mindmaps: merken, anzeigen und öffnen. Die Liste steht auf den Seiten Start
//! und Öffnen, auf Wunsch in der Symbolleiste und auf dem Mac im Menü Ablage. Unter
//! Einstellungen › Allgemein lässt sie sich ausschalten.

use super::*;

impl Mindfrei {
    /// Datei oben in die Liste setzen; ausgeschaltet merkt sich Mindfrei nichts.
    pub(super) fn remember(&mut self, path: &std::path::Path) {
        if !self.beh.recent_on {
            return;
        }
        // beim Start im Terminal kommt der Pfad oft relativ zum damaligen Ordner
        let s = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().to_string();
        self.recent.retain(|r| r != &s);
        self.recent.insert(0, s);
        self.recent.truncate(self.beh.recent_max);
    }

    /// Dateien, die gezeigt werden dürfen: neueste zuerst, leer bei ausgeschalteter Liste.
    pub(super) fn recent_files(&self) -> &[String] {
        if self.beh.recent_on { &self.recent } else { &[] }
    }

    /// Eintrag `i` aus einem Menü öffnen, mit Rückfrage bei ungespeicherten Änderungen.
    pub(super) fn open_recent(&mut self, i: usize) {
        if let Some(p) = self.recent_files().get(i).cloned() {
            self.request(Pending::OpenPath(p));
        }
    }

    /// Inhalt des Aufklappmenüs in der Symbolleiste.
    pub(super) fn recent_menu(&mut self, ui: &mut egui::Ui) {
        syslook::menu_head(ui, crate::i18n::tr("Zuletzt geöffnete Mindmaps"));
        let names = labels(self.recent_files());
        if names.is_empty() {
            ui.add_enabled(false, egui::Button::new(crate::i18n::tr("Noch keine Dateien geöffnet.")));
            return;
        }
        let mut open = None;
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for (i, name) in names.iter().enumerate() {
                if ui.button(name).tip(&self.recent[i]).clicked() {
                    open = Some(i);
                }
            }
        });
        ui.separator();
        if ui.button(crate::i18n::tr("Liste leeren")).clicked() {
            self.recent.clear();
        }
        if let Some(i) = open {
            self.open_recent(i);
        }
    }
}

/// Dateinamen für Menüs; gleiche Namen bekommen ihren Ordner dazu.
pub(super) fn labels(files: &[String]) -> Vec<String> {
    let name = |p: &str| std::path::Path::new(p).file_name().map_or_else(|| p.to_string(), |n| n.to_string_lossy().into_owned());
    let names: Vec<String> = files.iter().map(|p| name(p)).collect();
    files
        .iter()
        .zip(&names)
        .map(|(p, n)| {
            let dir = std::path::Path::new(p).parent().map(|d| d.display().to_string()).unwrap_or_default();
            if names.iter().filter(|o| *o == n).count() > 1 && !dir.is_empty() { format!("{n} – {dir}") } else { n.clone() }
        })
        .collect()
}
