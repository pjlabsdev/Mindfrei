//! Bausteine der Einstellungen: Abschnittsbalken, Zeile aus Beschriftung und Feld, Kästchen,
//! Erklärung hinter einem ⓘ. Alle Felder einer Seite stehen dadurch in derselben Spalte.

use super::*;
use crate::app::syslook;

/// Breite der Beschriftungen und der Auswahlfelder
const LABEL_W: f32 = 260.0;
pub(in crate::app::backstage) const FIELD_W: f32 = 250.0;
/// Einzug von Zeilen, die zu einem Kästchen darüber gehören
const INDENT: f32 = 24.0;
/// Platz für das ⓘ samt Abstand
const INFO_W: f32 = 28.0;

/// Breite der Beschriftungen; im schmalen Fenster brechen sie um, das Feld bleibt ganz.
pub(in crate::app::backstage) fn label_width(ui: &Ui) -> f32 {
    LABEL_W.min(ui.available_width() - FIELD_W - INFO_W - 8.0).max(120.0)
}

/// Überschrift eines Abschnitts als grauer Balken über die ganze Breite, wie in den Word-Optionen.
pub(in crate::app::backstage) fn band(ui: &mut Ui, k: &Tok, title: &str) {
    ui.add_space(12.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    ui.painter().rect_filled(r, 4.0, k.window);
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, crate::i18n::tr(title), FontId::new(13.5, draw::ui_bold()), k.text);
    find::at_band(ui, title, r);
    ui.add_space(4.0);
}

/// Felder einer Zeile mit einer Schaltfläche dahinter; im schmalen Fenster steht sie darunter.
/// `true` beim Klick.
pub(in crate::app::backstage) fn with_button(row: Row, ui: &mut Ui, k: &Tok, label: &str, fields: impl FnOnce(&mut Ui) -> syslook::Gate) -> bool {
    use syslook::Gated as _;
    let text = ui.painter().layout_no_wrap(crate::i18n::tr(label).to_string(), egui::TextStyle::Button.resolve(ui.style()), k.text).size().x;
    let need = LABEL_W + FIELD_W + 32.0 + text + 2.0 * ui.spacing().button_padding.x + INFO_W;
    if ui.available_width() >= need {
        return row.show(ui, k, |ui| {
            let ready = fields(ui);
            ui.button_if(ready, label).clicked()
        });
    }
    let left = label_width(ui) + 8.0;
    let ready = row.show(ui, k, fields);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(left);
        ui.button_if(ready, label).clicked()
    })
    .inner
}

/// Kurze, immer sichtbare Erklärung; Tastenkürzel in der Schreibweise des Systems.
pub(in crate::app::backstage) fn hint(ui: &mut Ui, k: &Tok, t: &str) {
    ui.vertical(|ui| {
        ui.set_max_width(ui.available_width().min(560.0));
        ui.add(egui::Label::new(RichText::new(crate::app::keys(t)).size(12.0).color(k.dim)).wrap());
    });
}

/// ⓘ, das seine Erklärung zeigt, sobald die Maus darauf steht. Bewusst unabhängig von den
/// abschaltbaren Infotexten: Hier ist die Erklärung der einzige Zweck.
fn info(ui: &mut Ui, k: &Tok, t: &str) {
    let t = crate::app::keys(t);
    let (r, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &t));
    let c = if resp.hovered() { k.accent } else { k.dim };
    icons::paint(ui.painter(), r.shrink(1.0), Icon::Info, c, c);
    resp.on_hover_ui(|ui| {
        ui.set_max_width(340.0);
        ui.label(&t);
    });
}

/// Kästchen mit Text und auf Wunsch einem ⓘ dahinter.
pub(in crate::app::backstage) fn check(ui: &mut Ui, k: &Tok, on: &mut bool, text: &str, about: Option<&str>) -> egui::Response {
    let row = ui.horizontal(|ui| {
        let r = ui.sys_checkbox(on, crate::i18n::tr(text));
        if let Some(t) = about {
            info(ui, k, t);
        }
        r
    });
    find::at_row(ui, text, about, row.response.rect);
    row.inner
}

/// Schaltfläche, die selbst eine Einstellung ist und deshalb in der Suche steht.
pub(in crate::app::backstage) fn button(ui: &mut Ui, text: &str) -> egui::Response {
    let r = ui.button(crate::i18n::tr(text));
    find::at_row(ui, text, None, r.rect);
    r
}

/// Eine Zeile: Beschriftung links, Feld rechts in der gemeinsamen Spalte.
pub(in crate::app::backstage) struct Row<'a> {
    label: &'a str,
    about: Option<&'a str>,
    /// gehört zu einem Kästchen darüber: eingerückt, und grau, wenn es aus ist
    under: Option<bool>,
}

impl<'a> Row<'a> {
    pub(in crate::app::backstage) fn new(label: &'a str) -> Self {
        Row { label, about: None, under: None }
    }

    pub(in crate::app::backstage) fn info(mut self, t: &'a str) -> Self {
        self.about = Some(t);
        self
    }

    pub(in crate::app::backstage) fn under(mut self, on: bool) -> Self {
        self.under = Some(on);
        self
    }

    pub(in crate::app::backstage) fn show<R>(self, ui: &mut Ui, k: &Tok, add: impl FnOnce(&mut Ui) -> R) -> R {
        let h = syslook::field_height(ui);
        let label_w = label_width(ui);
        let indent = if self.under.is_some() { INDENT } else { 0.0 };
        let (label, about) = (self.label, self.about);
        let row = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let r = ui
                .gated(gate(self.under.unwrap_or(true), gates::UNDER), self.label, |ui| {
                    let text = ui.visuals().text_color();
                    let g = ui.painter().layout(crate::i18n::tr(self.label).to_string(), egui::TextStyle::Body.resolve(ui.style()), text, label_w - indent);
                    let (r, resp) = ui.allocate_exact_size(vec2(label_w, h.max(g.size().y)), Sense::hover());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, g.text()));
                    ui.painter().galley(pos2(r.left() + indent, r.center().y - g.size().y / 2.0), g, text);
                    add(ui)
                })
                .inner;
            if let Some(t) = self.about {
                info(ui, k, t);
            }
            r
        });
        find::at_row(ui, label, about, row.response.rect);
        row.inner
    }

    /// Zeile mit einem Auswahlfeld aus festen Möglichkeiten.
    pub(in crate::app::backstage) fn select<T: PartialEq + Copy>(self, ui: &mut Ui, k: &Tok, cur: &mut T, options: &[(T, &str)]) {
        let id = ("opt_row", self.label);
        self.show(ui, k, |ui| {
            let shown = options.iter().find(|o| o.0 == *cur).map_or("", |o| crate::i18n::tr(o.1));
            // ein langer Eintrag wird im Feld gekürzt, statt es zu verbreitern
            ui.scope(|ui| {
                ui.set_max_width(FIELD_W);
                syslook::combo(id).width(FIELD_W).truncate().selected_text(shown).show_ui(ui, |ui| {
                    for &(v, l) in options {
                        ui.selectable_value(cur, v, crate::i18n::tr(l));
                    }
                });
            });
        });
    }
}
