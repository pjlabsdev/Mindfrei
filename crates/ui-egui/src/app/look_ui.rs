//! Gestaltung der Arbeitsfläche: Hintergrundmuster, Hintergrundbild und handgezeichneter Stil.

use super::*;

impl Mindfrei {
    /// Hintergrundbild aus einer Datei wählen.
    pub(super) fn pick_background_image(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(f) = native::FileDlg::new().add_filter(crate::i18n::tr("Bilder"), &["png", "jpg", "jpeg", "gif", "bmp", "webp"]).pick_file() {
                self.exec("style.canvas", json!({"image": f.to_string_lossy()}));
            }
        }
    }
}
