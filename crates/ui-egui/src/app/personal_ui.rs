//! Fenster „Persönliche Angaben entfernen“ (Datei › Informationen), wie die Dokumentprüfung in Word.

use super::dialog::{Dialog, Role};
use super::syslook::SysUi as _;
use super::*;
use crate::i18n::tr;
use mindfrei_core::personal::{self, Found};

pub(super) const ID: &str = "file.inspect";

pub(super) struct PersonalDlg {
    /// Funde mit Häkchen
    found: Vec<(Found, bool)>,
}

impl Mindfrei {
    pub(super) fn open_personal(&mut self) {
        self.commit_edit();
        // Kommentare und Notizen sind Inhalt: nur auf ausdrücklichen Wunsch
        let found = personal::find_in(&self.s).into_iter().map(|f| { let on = !matches!(f.kind, "comments" | "notes"); (f, on) }).collect();
        self.personal_dlg = Some(PersonalDlg { found });
    }

    pub(super) fn personal_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.personal_dlg.take() else { return };
        let empty = d.found.is_empty();
        let mut dlg = Dialog::new(tr("Persönliche Angaben entfernen")).id("persoenlich").width(460.0);
        dlg = if empty {
            dlg.button("Schließen", Role::Default)
        } else {
            let any = d.found.iter().any(|f| f.1);
            dlg.button_if("Entfernen", Role::Default, gate(any, "Zuerst ankreuzen, was weg soll")).button("Abbrechen", Role::Cancel)
        };
        let r = dlg.show(ctx, |ui| {
            if empty {
                ui.label(tr("Die Mindmap enthält keine persönlichen Angaben."));
                return;
            }
            ui.label(tr("Das steckt in allen Seiten dieser Mindmap. Angekreuztes wird entfernt, „Rückgängig“ holt es zurück."));
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(360.0).follow(ui, |ui| {
                for (f, on) in &mut d.found {
                    ui.sys_checkbox(on, format!("{} ({})", tr(f.name), f.count));
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        let text = f.examples.iter().map(|e| review_ui::first_line(e)).collect::<Vec<_>>().join(" · ");
                        ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).weak()).truncate());
                    });
                    ui.add_space(4.0);
                }
            });
        });
        if r.is("Entfernen") {
            let kinds: Vec<&str> = d.found.iter().filter(|f| f.1).map(|f| f.0.kind).collect();
            if let Some(v) = self.exec("file.removePersonal", json!({"kinds": kinds})) {
                self.status = crate::i18n::trn(v["removed"].as_u64().unwrap_or(0) as usize, "1 Angabe entfernt", "{} Angaben entfernt");
            }
        } else if !r.cancel && r.pressed.is_none() {
            self.personal_dlg = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_and_comments_stay() {
        let mut p = surfaces::start(|_| {});
        p.app.exec("node.comment", json!({"id": 1, "text": "Stimmt das?", "author": "Kim Berger"}));
        p.app.run(ID);
        p.frames(vec![], 3);
        assert!(p.app.personal_dlg.as_ref().unwrap().found.iter().any(|f| f.0.kind == "authors" && f.1));
        p.press("Entfernen");
        let c = p.app.s.map.nodes[1].comments();
        assert!(c[0].author.is_empty() && c[0].text == "Stimmt das?" && p.app.personal_dlg.is_none());
        // nichts gefunden: das Fenster sagt es
        p.app.s = Session::new(crate::model::Map::new("Leer"));
        p.app.run(ID);
        p.frames(vec![], 3);
        assert!(p.shows("Die Mindmap enthält keine persönlichen Angaben."));
    }
}
