//! Links und Anhänge, die ein Programm starten: erst fragen, wie in Word. Eine Map kommt oft von
//! anderen, und „Rechnung.pdf.exe“ sieht im Punkt aus wie ein Dokument.

use super::*;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum RiskyLink {
    File(PathBuf),
    Url(String),
}

impl RiskyLink {
    fn text(&self) -> String {
        match self {
            RiskyLink::File(p) => p.display().to_string(),
            RiskyLink::Url(u) => u.clone(),
        }
    }
}

impl Mindfrei {
    /// Öffnet eine Datei aus der Map; vor einem Programm kommt die Rückfrage.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn open_with_care(&mut self, path: PathBuf) {
        if mindfrei_core::links::is_program(&path) {
            self.risky = Some(RiskyLink::File(path));
        } else {
            self.status = crate::i18n::trf("Link geöffnet: {}", &[&path.display()]);
            self.open_outside(&path);
        }
    }

    pub(super) fn risky_window(&mut self, ctx: &egui::Context) {
        use dialog::{Dialog, Role};
        let Some(link) = self.risky.clone() else { return };
        // „Nicht öffnen“ ist die Standard-Schaltfläche: die Eingabetaste startet nichts
        let r = Dialog::new(crate::i18n::tr("Programm starten?")).width(460.0).button("Trotzdem öffnen", Role::Plain).button("Nicht öffnen", Role::Default).show(ctx, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(link.text()).strong()).wrap_mode(egui::TextWrapMode::Wrap));
            ui.add_space(4.0);
            ui.label(crate::i18n::tr("Dieser Link öffnet kein Dokument, sondern startet ein Programm. Es kann Ihren Computer verändern oder beschädigen. Öffnen Sie es nur, wenn Sie der Herkunft der Map vertrauen."));
        });
        if r.cancel || r.pressed.is_some() {
            self.risky = None;
        }
        if r.is("Trotzdem öffnen") {
            self.status = crate::i18n::trf("Link geöffnet: {}", &[&link.text()]);
            match link {
                #[cfg(not(target_arch = "wasm32"))]
                RiskyLink::File(p) => self.open_outside(&p),
                #[cfg(target_arch = "wasm32")]
                RiskyLink::File(_) => {}
                RiskyLink::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
            }
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_program_asks_first_and_a_document_does_not() {
        let mut p = surfaces::start(|_| {});
        native::take_requests();
        let program = PathBuf::from("/tmp/Rechnung.pdf.exe");
        for (button, opened) in [("Nicht öffnen", 0), ("Trotzdem öffnen", 1)] {
            p.app.open_with_care(program.clone());
            p.frames(vec![], 3);
            assert!(p.shows("Programm starten?") && native::take_requests().is_empty(), "erst fragen");
            p.press(button);
            assert_eq!((native::take_requests().len(), p.app.risky.is_none()), (opened, true), "{button}");
        }
        p.app.open_with_care("/tmp/Rechnung.pdf".into());
        assert!(p.app.risky.is_none());
        assert_eq!(native::take_requests().len(), 1);
    }
}
