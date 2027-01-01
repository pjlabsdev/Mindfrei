//! Bedingung zusammenstellen, für den Filter und für Regeln.

use super::*;
use crate::app::ribbon::Tok;
use crate::app::syslook::{self, SysUi as _};
use egui::{RichText, Ui};
use mindfrei_core::condition::{NumberTest, OPS, STATES};
use mindfrei_core::filter::Choices;

/// Textfeld, das erst mit der Eingabetaste oder beim Verlassen gilt: So ist es ein Schritt im Verlauf.
pub(super) fn settled_field(ui: &mut Ui, id: egui::Id, value: &mut String, hint: &str) -> bool {
    let mut draft: String = ui.data(|d| d.get_temp(id)).unwrap_or_else(|| value.clone());
    let r = ui.add(egui::TextEdit::singleline(&mut draft).id(id.with("feld")).hint_text(hint).desired_width(f32::INFINITY).char_limit(200));
    if r.lost_focus() && *value != draft.trim() {
        *value = draft.trim().to_string();
        ui.data_mut(|d| d.remove::<String>(id));
        return true;
    }
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, draft));
    } else {
        ui.data_mut(|d| d.remove::<String>(id));
    }
    false
}

fn head(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(tr(text)).strong());
}

/// Kästchen für jede Möglichkeit mit ihrer Anzahl.
fn boxes(ui: &mut Ui, all: &[(String, usize)], on: &mut Vec<String>, name: impl Fn(&str) -> String, mark: impl Fn(&mut Ui, &str)) -> bool {
    let mut changed = false;
    // was gewählt ist, in der Map aber nicht mehr vorkommt, muss sich noch abwählen lassen
    let gone: Vec<(String, usize)> = on.iter().filter(|o| !all.iter().any(|a| a.0.eq_ignore_ascii_case(o))).map(|o| (o.clone(), 0)).collect();
    for (t, n) in all.iter().chain(&gone) {
        let mut is = on.iter().any(|o| o.eq_ignore_ascii_case(t));
        ui.horizontal(|ui| {
            // ein langer Name bricht um, sonst macht er den Bereich breiter
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            if ui.sys_checkbox(&mut is, format!("{} ({n})", name(t))).changed() {
                on.retain(|o| !o.eq_ignore_ascii_case(t));
                if is {
                    on.push(t.clone());
                }
                changed = true;
            }
            mark(ui, t);
        });
    }
    changed
}

/// Alle Teile einer Bedingung; `true`, wenn sich etwas geändert hat.
pub(super) fn editor(ui: &mut Ui, k: &Tok, salt: &str, c: &mut Condition, ch: &Choices) -> bool {
    let id = egui::Id::unique(("pj_condition", salt));
    ui.label(RichText::new(tr("Text enthält:")).strong());
    let mut changed = settled_field(ui, id.with("text"), &mut c.text, tr("Text oder Notiz"));

    head(ui, "Aufgaben");
    for (state, _, name) in STATES {
        let mut on = c.states.contains(&state);
        if ui.sys_checkbox(&mut on, tr(name)).changed() {
            c.states.retain(|s| *s != state);
            if on {
                c.states.push(state);
            }
            changed = true;
        }
    }
    if !ch.owners.is_empty() || !c.owners.is_empty() {
        head(ui, "Verantwortlich");
        changed |= boxes(ui, &ch.owners, &mut c.owners, |t| t.to_string(), |_, _| {});
    }
    if !ch.tags.is_empty() || !c.tags.is_empty() {
        head(ui, "Tags");
        changed |= boxes(ui, &ch.tags, &mut c.tags, |t| t.to_string(), |_, _| {});
    }
    if !ch.icons.is_empty() || !c.icons.is_empty() {
        head(ui, "Symbole");
        changed |= boxes(ui, &ch.icons, &mut c.icons, ribbon::icon_label, |ui, t| {
            let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
            draw::paint_icon(&mut draw::EguiPen { painter: ui.painter() }, t, r.center(), 15.0);
        });
    }
    if !ch.numbers.is_empty() || c.number.is_some() {
        head(ui, "Zahl");
        changed |= number(ui, id, c, ch);
    }
    if ch.tags.is_empty() && ch.icons.is_empty() && ch.owners.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Tags, Symbole und Verantwortliche erscheinen hier, sobald die Mindmap welche hat.")).size(12.0).color(k.dim));
    }
    changed
}

fn number(ui: &mut Ui, id: egui::Id, c: &mut Condition, ch: &Choices) -> bool {
    let mut changed = false;
    let now = c.number.as_ref().map_or(tr("Keine Angabe").to_string(), |n| n.name.clone());
    syslook::combo(id.with("name")).width(ui.available_width() - 8.0).truncate().selected_text(now).show_ui(ui, |ui| {
        if ui.selectable_label(c.number.is_none(), tr("Keine Angabe")).clicked() && c.number.is_some() {
            c.number = None;
            changed = true;
        }
        for (name, _) in &ch.numbers {
            if ui.selectable_label(c.number.as_ref().is_some_and(|n| n.name == *name), name).clicked() {
                let old = c.number.take().unwrap_or(NumberTest { name: String::new(), op: ">=".into(), value: 0.0 });
                c.number = Some(NumberTest { name: name.clone(), ..old });
                changed = true;
            }
        }
    });
    let Some(n) = &mut c.number else { return changed };
    syslook::field_row(ui, |ui| {
        let shown = OPS.iter().find(|o| o.0 == n.op).map_or("", |o| tr(o.1));
        syslook::combo(id.with("op")).width(110.0).selected_text(shown).show_ui(ui, |ui| {
            for (op, name) in OPS {
                if ui.selectable_label(n.op == op, tr(name)).clicked() && n.op != op {
                    n.op = op.into();
                    changed = true;
                }
            }
        });
        changed |= syslook::spin(ui, &mut n.value, -1e12..=1e12, 1.0, 90.0, |d| d.max_decimals(2).update_while_editing(false)).changed();
    });
    changed
}
