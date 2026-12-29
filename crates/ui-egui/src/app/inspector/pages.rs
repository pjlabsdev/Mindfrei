//! Formatbereich: Reiter „Inhalt“, „Formoptionen“ und „Textoptionen“, darunter wie in Office kleine
//! Symbole für die Seiten. Hier stehen auch die Zeilen, aus denen die Seiten gebaut sind.

use super::*;
use crate::app::ribbon::Tok;
use crate::app::syslook::{self, chevron, popup, Slider};
use crate::i18n::{tr, trc};
use egui::{Response, Ui};
use serde_json::{Map as Fields, Value as Json};

/// Seite des Formatbereichs
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(in crate::app) enum Page {
    Fill,
    Effects,
    Size,
    Picture,
    Font,
    TextBox,
    #[default]
    Content,
}

/// Breite der Zahlenfelder, Listen und Farbknöpfe am rechten Rand
pub(super) const SPIN: f32 = 78.0;
pub(super) const LIST: f32 = 140.0;
const COLOR: f32 = 52.0;
const ROW: f32 = 28.0;

const FORM: [(Page, Icon, &str); 4] = [
    (Page::Fill, Icon::Shading, "Füllung und Linie"),
    (Page::Effects, Icon::Shadow, "Effekte"),
    (Page::Size, Icon::TopicSize, "Größe und Eigenschaften"),
    (Page::Picture, Icon::Image, "Bild"),
];
const TEXT: [(Page, Icon, &str); 2] = [(Page::Font, Icon::TextColor, "Schrift und Textfüllung"), (Page::TextBox, Icon::LineSpacing, "Textfeld")];

impl Page {
    /// Alle Seiten, für die Tests
    #[cfg(test)]
    pub const ALL: [Page; 7] = [Page::Fill, Page::Effects, Page::Size, Page::Picture, Page::Font, Page::TextBox, Page::Content];

    pub fn title(self) -> &'static str {
        if self == Page::Content { "Eigenschaften" } else { "Thema formatieren" }
    }

    fn siblings(self) -> &'static [(Page, Icon, &'static str)] {
        match self {
            Page::Content => &[],
            Page::Font | Page::TextBox => &TEXT,
            _ => &FORM,
        }
    }
}

impl Mindfrei {
    /// Reiter und Seitensymbole unter dem Titel.
    pub(super) fn pane_tabs(&mut self, ui: &mut Ui) {
        let k = Tok::of(self.theme());
        let groups = [(Page::Content, "Inhalt"), (Page::Fill, "Formoptionen"), (Page::Font, "Textoptionen")];
        // lange Übersetzungen: enger und kleiner, damit die Leiste nicht wächst
        let width = |ui: &Ui, size: f32| groups.iter().map(|g| ui.painter().layout_no_wrap(tr(g.1).into(), FontId::new(size, draw::ui_bold()), k.text).size().x).sum::<f32>();
        let room = ui.available_width();
        let size = [13.0, 12.0, 11.0, 10.0].into_iter().find(|&s| width(ui, s) + 20.0 <= room).unwrap_or(9.0);
        let gap = ((room - width(ui, size)) / 2.0 - 1.0).clamp(4.0, 16.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (page, name) in groups {
                let on = page == self.pane_page || page.siblings().iter().any(|s| s.0 == self.pane_page);
                if syslook::page_tab(ui, &k, on, tr(name), size) && !on {
                    self.pane_page = page;
                }
            }
        });
        let pages = self.pane_page.siblings();
        if pages.is_empty() {
            return;
        }
        let image = self.s.map.nodes[self.s.sel].image.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for &(page, icon, name) in pages.iter().filter(|p| p.0 != Page::Picture || image) {
                if page_icon(ui, &k, self.pane_page == page, icon, tr(name)) {
                    self.pane_page = page;
                }
            }
        });
    }

    /// Farbknopf mit Farbmenü. `shown`: Farbe, die gerade gilt; bei verschiedenen bleibt das Feld leer.
    pub(in crate::app) fn color_field(&mut self, ui: &mut Ui, label: &str, target: colors_ui::ColorTarget, current: Option<&str>, shown: Color32, opts: colors_ui::MenuOpts) {
        let b = field(ui, tr(label), COLOR, |ui| color_button(ui, current, shown, tr(label)));
        popup(&b).show(|ui| self.color_menu(ui, target, current, opts));
    }

    /// Regler mit Zahlenfeld für einen Zahlenwert des Befehls `cmd`; Ziehen ergibt einen einzigen Schritt.
    pub(super) fn slide(&mut self, ui: &mut Ui, label: &str, cmd: (&str, &str), now: f32, range: std::ops::RangeInclusive<f32>, unit: &str) {
        let mut v = now;
        let (lo, hi) = (*range.start(), *range.end());
        let room = ui.available_width() - LABEL - SPIN - 12.0;
        let changed = row(ui, trc("Formatbereich", label), |ui| {
            let mut changed = false;
            if room >= 40.0 {
                ui.spacing_mut().slider_width = room;
                changed = ui.add(Slider::new(&mut v, lo..=hi).integer().show_value(false)).changed();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                syslook::spin(ui, &mut v, range, 1.0, SPIN, |d| d.max_decimals(0).suffix(unit).update_while_editing(false)).changed()
            })
            .inner
                || changed
        });
        if changed && (now.is_nan() || (v - now).abs() > 0.01) {
            let mut p = Fields::new();
            p.insert(cmd.1.into(), json!(v));
            self.exec_picture(ui, cmd.0, Json::Object(p));
        }
    }

    /// Auswahlliste am rechten Rand; liefert die neue Wahl.
    pub(super) fn list<T: Copy + PartialEq>(&self, ui: &mut Ui, label: &str, now: T, items: &[(&str, T)]) -> Option<T> {
        let shown = items.iter().find(|i| i.1 == now).map_or("", |i| trc("Formatbereich", i.0));
        let mut picked = None;
        field(ui, tr(label), LIST, |ui| {
            syslook::combo(("pj_list", label)).width(LIST).truncate().selected_text(shown).show_ui(ui, |ui| {
                for &(name, v) in items {
                    if ui.selectable_label(v == now, trc("Formatbereich", name)).clicked() && v != now {
                        picked = Some(v);
                    }
                }
            });
        });
        picked
    }
}

/// Zeile wie in Office: Beschriftung links, das Feld `width` breit am rechten Rand.
pub(super) fn field<R>(ui: &mut Ui, label: &str, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let k = Tok::palette(ui.visuals().dark_mode);
    syslook::field_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, resp) = ui.allocate_exact_size(vec2((ui.available_width() - width - 8.0).max(0.0), ROW), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
        let g = line(ui, label, FontId::proportional(13.0), k.dim, r.width());
        ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, k.dim);
        add(ui)
    })
    .inner
}

/// Farbfeld mit Winkel; ohne Farbe weiß mit roter Diagonale.
fn color_button(ui: &mut Ui, current: Option<&str>, shown: Color32, name: &str) -> Response {
    let k = Tok::palette(ui.visuals().dark_mode);
    let (r, resp) = ui.allocate_exact_size(vec2(COLOR, 26.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let p = ui.painter();
    p.rect(r, 4.0, k.card, Stroke::new(1.0, k.input_border), egui::StrokeKind::Inside);
    p.rect_filled(r, 4.0, ribbon::button_fill(ui, &resp, &k, false, true));
    let chip = Rect::from_min_size(r.min + vec2(7.0, 6.0), vec2(22.0, 14.0));
    let none = theme::is_no_color(current);
    let fill = match current {
        _ if none => Color32::WHITE,
        Some(shared_look::MIXED) => Color32::TRANSPARENT,
        _ => shown,
    };
    p.rect(chip, 2.0, fill, Stroke::new(1.0, k.input_border), egui::StrokeKind::Inside);
    if none {
        p.line_segment([chip.left_bottom(), chip.right_top()], Stroke::new(1.4, Color32::from_rgb(0xd1, 0x34, 0x38)));
    }
    chevron(p, pos2(r.right() - 11.0, r.center().y), k.dim);
    resp
}

/// Symbol einer Seite: das gewählte getönt und unterstrichen.
fn page_icon(ui: &mut Ui, k: &Tok, on: bool, icon: Icon, name: &str) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(34.0, 32.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
    let p = ui.painter();
    p.rect_filled(r, 4.0, if on { k.accent_soft } else { ribbon::button_fill(ui, &resp, k, false, true) });
    icons::paint(p, Rect::from_center_size(r.center(), vec2(20.0, 20.0)), icon, k.text, k.accent);
    if on {
        p.rect_filled(Rect::from_min_max(pos2(r.left() + 6.0, r.bottom() - 2.0), pos2(r.right() - 6.0, r.bottom())), 1.0, k.accent);
    }
    resp.tip_icon(name).clicked()
}
