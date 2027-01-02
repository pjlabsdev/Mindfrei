//! Designgruppen: auf- und zuklappen in „Alle Designs“ und wählen, welche dort stehen (auch auf der Seite
//! Einstellungen › Anzeige). Gemerkt wird beides im Kern ([`mindfrei_core::design_groups`]).

use super::*;
use crate::app::sheet_ui::office;
use crate::app::syslook::{self, Gated as _, SysUi as _, Tips as _};
use crate::i18n::tr;
use mindfrei_core::design_groups::{self, Choice, GROUPS};
use serde_json::json;

/// Breite einer Spalte mit Kästchen
const COLUMN: f32 = 148.0;

/// Überschrift einer Gruppe; ein Klick klappt sie auf oder zu. Ergibt, ob sie aufgeklappt ist.
pub(in crate::app) fn head(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, chosen: &Choice, group: &str, count: usize) -> bool {
    let open = chosen.open(group);
    if office::fold_band(ui, k, tr(group), count, open).clicked() {
        app.exec("style.designGroups", json!({"name": group, "open": !open}));
    }
    open
}

/// Zeile über den Gruppen: welche zu sehen sind, alle auf- oder zuklappen (nur Symbole, die Galerie ist schmal).
pub(super) fn bar(app: &mut Mindfrei, ui: &mut Ui, k: &Tok, chosen: &Choice) {
    let id = ui.scope_id().with("pj_design_groups");
    let mut choosing = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    ui.horizontal(|ui| {
        ui.add_space(6.0);
        if small(ui, k, Icon::Settings, "Gruppen wählen", "Wählen, welche Designgruppen hier stehen", choosing, true).clicked() {
            choosing = !choosing;
            ui.data_mut(|d| d.insert_temp(id, choosing));
        }
        let shown = || GROUPS.iter().filter(|g| chosen.shown(g));
        if small(ui, k, Icon::ExpandAll, "", "Alle Designgruppen aufklappen", false, gate(shown().any(|g| !chosen.open(g)), "Alle Gruppen sind schon aufgeklappt")).clicked() {
            app.exec("style.designGroups", json!({"open": true}));
        }
        if small(ui, k, Icon::CollapseAll, "", "Alle Designgruppen zuklappen", false, gate(shown().any(|g| chosen.open(g)), "Alle Gruppen sind schon zugeklappt")).clicked() {
            app.exec("style.designGroups", json!({"open": false}));
        }
    });
    if choosing {
        syslook::menu_body(ui, |ui| boxes(app, ui, chosen));
    }
    if GROUPS.iter().all(|g| !chosen.shown(g)) {
        syslook::menu_body(ui, |ui| ui.label(RichText::new(tr("Alle Designgruppen sind ausgeblendet.")).color(k.dim)));
    }
}

/// Je Gruppe ein Kästchen, darunter „Alle anzeigen“.
pub(in crate::app) fn boxes(app: &mut Mindfrei, ui: &mut Ui, chosen: &Choice) {
    let columns = ((ui.available_width() / COLUMN) as usize).clamp(1, 3);
    for row in GROUPS.chunks(columns) {
        ui.horizontal(|ui| {
            for g in row {
                let left = ui.cursor().left();
                let mut on = chosen.shown(g);
                if ui.sys_checkbox(&mut on, tr(g)).changed() {
                    app.exec("style.designGroups", json!({"name": g, "shown": on}));
                }
                ui.add_space((left + COLUMN - ui.cursor().left()).max(0.0));
            }
        });
    }
    ui.add_space(2.0);
    if ui.button_if(gate(!chosen.hidden.is_empty(), "Alle Gruppen werden schon angezeigt"), "Alle anzeigen").tip(tr("Alle Designgruppen wieder zeigen")).clicked() {
        app.exec("style.designGroups", json!({"shown": true}));
    }
}

/// Abschnitt der Einstellungen.
pub(in crate::app) fn settings(app: &mut Mindfrei, ui: &mut Ui) {
    boxes(app, ui, &design_groups::load());
}

#[cfg(test)]
mod tests;
