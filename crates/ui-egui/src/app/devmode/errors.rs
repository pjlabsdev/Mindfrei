//! Fehlertexte, die in einem offenen Fenster stehen statt in der Statusleiste.

use super::*;

impl Mindfrei {
    /// Ort (deutsch) und Text aller Fehler, die gerade zu sehen sind.
    pub(super) fn shown_errors(&self) -> Vec<(&'static str, String)> {
        let mut out: Vec<(&'static str, Option<String>)> = vec![
            ("Rückfrage", self.dialog_error.clone()),
            ("Kennwort", self.password_dlg.as_ref().and_then(|d| d.error.clone())),
            ("Speichern unter", self.save_page.error().map(str::to_string)),
            ("Vorschau", self.export_preview.error().map(str::to_string)),
            ("Makros", self.macros.error().map(str::to_string)),
        ];
        #[cfg(not(target_arch = "wasm32"))]
        {
            out.push(("Drucken", self.printing.error().map(str::to_string)));
            out.push(("Updates", self.updates.failure()));
        }
        out.into_iter().filter_map(|(p, e)| Some((p, e?))).collect()
    }
}
