//! Kopf- oder Fußzeile, die gerade im Menü getippt wird. Sie gehört schon zum Dokument: Speichern,
//! Seitenwechsel und Schließen übernehmen sie, auch wenn das Feld noch den Cursor hat.

use super::*;

pub(super) struct BandDraft {
    pub(super) footer: bool,
    /// links, Mitte, rechts
    pub(super) text: [String; 3],
    /// Menü, in dem getippt wird
    pub(super) popup: egui::Id,
}

impl Mindfrei {
    /// Getippte Zeile übernehmen (ein Rückgängig-Schritt).
    pub(super) fn commit_band(&mut self) {
        let Some(d) = self.band_draft.take() else { return };
        let ps = self.page_setup();
        let (key, now) = if d.footer { ("footer", &ps.footer) } else { ("header", &ps.header) };
        if d.text != *now {
            self.exec("style.paper", json!({key: d.text}));
        }
    }

    /// Ist das Menü zu, gilt das Getippte.
    pub(super) fn flush_closed_band(&mut self, ctx: &egui::Context) {
        if self.band_draft.as_ref().is_some_and(|d| !egui::Popup::is_id_open(ctx, d.popup)) {
            self.commit_band();
        }
    }
}
