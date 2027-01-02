//! „Als Vorlage speichern“: Vorschau links, Angaben rechts (wie „Als Vorlage speichern“ in Word).

use crate::app::syslook::SysUi as _;
use super::super::dialog::{hint, Dialog, Role};
use super::*;
use egui::RichText;

/// Gibt zurück, ob der Dialog offen bleibt.
pub(super) fn window(app: &mut Mindfrei, ctx: &egui::Context, name: &mut String, description: &mut String, paper: &mut bool, make_default: &mut bool, msg: &mut Option<String>) -> bool {
    let k = ribbon::Tok::of(app.theme());
    let ps = app.page_setup();
    let (list, _) = load();
    let exists = list.iter().any(|t| !t.builtin && t.name.eq_ignore_ascii_case(name.trim()));
    let ok = !name.trim().is_empty();
    let r = Dialog::new(tr("Als Vorlage speichern")).width(580.0).no_enter().button_if("Speichern", Role::Default, gate(ok, gates::NO_NAME)).button("Abbrechen", Role::Cancel).show(ctx, |ui| {
        ui.horizontal_top(|ui| {
            // Vorschau des Blatts, wie es gespeichert wird
            let (rect, _) = ui.allocate_exact_size(vec2(210.0, 160.0), Sense::hover());
            ui.painter().rect_filled(rect, 4.0, k.card);
            ui.painter().rect_stroke(rect, 4.0, Stroke::new(1.0, k.border), StrokeKind::Inside);
            paint_sheet_preview(ui.painter(), rect.shrink(8.0), &ps, &k);
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.set_width(350.0);
                hint(ui, tr("Schriftkopf (Felder, Aufteilung, Inhalte) und Rahmen dieser Map werden zur eigenen Vorlage."));
                ui.add_space(8.0);
                ui.label(tr("Name der Vorlage:"));
                let field = ui.add(egui::TextEdit::singleline(name).desired_width(350.0));
                crate::app::dialog::first_field(ui, &field);
                ui.add_space(6.0);
                ui.label(tr("Beschreibung:"));
                ui.add(egui::TextEdit::multiline(description).desired_width(350.0).desired_rows(3).hint_text(tr("wofür die Vorlage gedacht ist")));
                ui.add_space(8.0);
                ui.sys_checkbox(paper, tr("Papierformat, Rand und Kopfzeile mitspeichern"));
                ui.sys_checkbox(make_default, tr("Als Standard für neue Maps festlegen"));
                if exists {
                    ui.add_space(4.0);
                    ui.label(RichText::new(tr("Eine eigene Vorlage mit diesem Namen wird ersetzt.")).size(12.0).color(Color32::from_rgb(0x9D, 0x5D, 0x00)));
                }
                if let Some(m) = msg {
                    ui.label(RichText::new(m.as_str()).size(12.0).color(Color32::from_rgb(0xc0, 0x39, 0x2b)));
                }
            });
        });
    });
    let mut keep = !r.cancel;
    if r.is("Speichern") {
        app.commit_tb_edit();
        match app.s.execute("sheet.save", json!({"name": name.trim(), "description": description.trim(), "paper": *paper, "overwrite": exists})) {
            Ok(v) => {
                if *make_default {
                    if let Err(e) = app.s.execute("sheet.setDefault", json!({"id": v["id"]})) {
                        *msg = Some(tr_dyn(&e));
                        return true;
                    }
                }
                app.status = crate::i18n::trf("Vorlage „{}“ gespeichert", &[&v["name"].as_str().unwrap_or_default()]);
                keep = false;
            }
            Err(e) => *msg = Some(tr_dyn(&e)),
        }
    }
    keep
}
