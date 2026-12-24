//! Fenster hinter dem kleinen Pfeil rechts unten in einer Menübandgruppe: alle Einstellungen der
//! Gruppe auf einen Blick, wie „Schriftart“ und „Absatz“ in Word. Übernommen wird erst mit OK, und
//! nur, was geändert wurde: bei mehreren ausgewählten Punkten bleibt alles andere je Punkt gleich.

use super::colors_ui::{ColorTarget, Pick};
use super::dialog::{Dialog, Role};
use super::syslook::{Slider, SysUi as _};
use super::*;
use crate::i18n::{tr, trc};
use egui::{RichText, Ui};
use serde_json::Value as Json;

mod fill;
mod map_look;
mod topic;
mod topic_ui;
mod watermark;
#[cfg(test)]
mod tests;
pub(super) use fill::FillTab;
use fill::FillLook;
use map_look::*;
use topic::*;
use watermark::*;

pub(super) enum Details {
    /// Schriftart, Absatz oder Thema formatieren: Stand beim Öffnen und Entwurf
    Topic(Part, Box<TopicFormat>, Box<TopicFormat>),
    /// Form und Linie der Map
    Map(MapLook, MapLook),
    /// Fülleffekte der Seite: Registerkarte, Stand beim Öffnen und Entwurf
    Fill(FillTab, Box<FillLook>, Box<FillLook>),
    Watermark(Box<WatermarkDraft>, Box<WatermarkDraft>),
    Zoom(ZoomTo, f32),
    /// Zeitachse und Sammelbalken der Gantt-Ansicht: wirkt sofort, Abbrechen stellt diesen Stand wieder her
    Gantt(GanttShow),
}

/// Welcher Teil des Registers Format gezeigt wird
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Font,
    Paragraph,
    Topic,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum ZoomTo {
    Percent,
    Map,
    Selection,
}

impl Mindfrei {
    /// Befehle, die ein Detail-Fenster öffnen; `true`, wenn `id` hierher gehört.
    pub(super) fn run_details(&mut self, id: &str) -> bool {
        let part = match id {
            "dialog.font" => Part::Font,
            "dialog.paragraph" => Part::Paragraph,
            "dialog.topic" => Part::Topic,
            "dialog.mapLook" => {
                self.commit_edit();
                let now = MapLook::of(&self.s.map.style);
                self.details = Some(Details::Map(now.clone(), now));
                return true;
            }
            "dialog.fillEffects" => {
                self.commit_edit();
                let now = Box::new(FillLook::of(&self.s.map));
                self.details = Some(Details::Fill(now.tab(), now.clone(), now));
                return true;
            }
            "dialog.watermark" => {
                self.commit_edit();
                let now = Box::new(WatermarkDraft::of(&self.s.map.style));
                self.details = Some(Details::Watermark(now.clone(), now));
                return true;
            }
            "dialog.zoom" => {
                self.details = Some(Details::Zoom(ZoomTo::Percent, (self.view_zoom().unwrap_or(1.0) * 100.0).round()));
                return true;
            }
            "dialog.gantt" => {
                self.commit_edit();
                self.view = View::Gantt;
                self.details = Some(Details::Gantt(self.gantt));
                return true;
            }
            _ => return false,
        };
        self.commit_edit();
        let mut now = Box::new(TopicFormat::of(&self.s.map, self.s.sel));
        if self.cell_cursor().is_some() {
            match part {
                // Ausrichtung und Abstände von Zellen stehen in den Tabelleneigenschaften
                Part::Paragraph => {
                    self.run("table.props");
                    return true;
                }
                Part::Font => now.use_cell(&self.format_node(), self.s.map.depth(self.s.sel)),
                Part::Topic => {}
            }
        } else if self.targets().iter().any(|&i| crate::more::scriptable(&self.s.map.nodes[i].text)) {
            now.no_script = None;
        }
        self.details = Some(Details::Topic(part, now.clone(), now));
        true
    }

    /// Schritte als ein Verlaufsschritt ausführen; ein Fehler erscheint als Hinweis.
    fn apply_steps(&mut self, label: &str, ids: &[NodeId], steps: &[(&'static str, Json)]) {
        if steps.is_empty() {
            return;
        }
        if let Err(e) = self.s.execute_batch(label, ids, steps) {
            self.failed(&e);
        }
        self.run_search();
    }

    pub(super) fn details_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.details.take() else { return };
        // liegt unter dem Fenster „Farben“, solange das offen ist
        let below = self.color_dlg.is_some() || egui::Popup::is_any_open(ctx);
        let buttons = |d: Dialog| d.passive(below).button("OK", Role::Default).button("Abbrechen", Role::Cancel);
        let r = match &mut d {
            Details::Topic(part, _, draft) => {
                let (title, w) = match part {
                    Part::Font => ("Schriftart", 420.0),
                    Part::Paragraph => ("Absatz", 380.0),
                    Part::Topic => ("Thema formatieren", 420.0),
                };
                let r = buttons(Dialog::new(tr(title)).id("details").width(w)).show(ctx, |ui| draft.ui(self, ui, *part));
                if r.is("OK") {
                    if let Details::Topic(part, old, new) = &d {
                        let steps = new.steps(old);
                        if *part == Part::Font && self.cell_cursor().is_some() {
                            self.apply_font_to_cells(title, steps);
                            return;
                        }
                        let ids = self.targets();
                        self.apply_steps(title, &ids, &steps);
                    }
                    return;
                }
                r
            }
            Details::Map(old, new) => {
                let r = buttons(Dialog::new(tr("Form und Linie der Map")).width(400.0)).show(ctx, |ui| new.ui(ui));
                if r.is("OK") {
                    if let Some(p) = new.params(old) {
                        self.apply_steps("Form und Linie der Map", &[], &[("style.set", p)]);
                    }
                    return;
                }
                r
            }
            Details::Fill(tab, old, new) => {
                let r = buttons(Dialog::new(tr("Fülleffekte")).width(530.0)).show(ctx, |ui| new.ui(self, ui, tab));
                if r.is("OK") {
                    if let Some(p) = new.params(old) {
                        self.apply_steps("Fülleffekte", &[], &[("style.canvas", p)]);
                    }
                    return;
                }
                r
            }
            Details::Watermark(old, new) => {
                let r = buttons(Dialog::new(tr("Wasserzeichen")).width(450.0)).show(ctx, |ui| new.ui(self, ui));
                if r.is("OK") {
                    if let Some(p) = new.params(old) {
                        self.apply_steps("Wasserzeichen", &[], &[("style.set", p)]);
                    }
                    return;
                }
                r
            }
            Details::Zoom(to, pct) => {
                let (map, range) = (self.view == View::Map, self.zoom_range());
                let r = buttons(Dialog::new(tr("Zoom")).width(300.0)).show(ctx, |ui| zoom_ui(ui, to, pct, map, range));
                if r.is("OK") {
                    match to {
                        ZoomTo::Percent => {
                            self.set_view_zoom(*pct / 100.0);
                            self.center_on = map.then_some(self.s.sel);
                        }
                        ZoomTo::Map => self.run("view.fit"),
                        ZoomTo::Selection => self.run("view.selection"),
                    }
                    return;
                }
                r
            }
            Details::Gantt(before) => {
                let r = buttons(Dialog::new(tr("Zeitachse und Sammelbalken")).width(380.0)).show(ctx, |ui| {
                    heading(ui, "Zeitachse");
                    backstage::axis_fields(self, ui, backstage::DIALOG_LABEL_W);
                    heading(ui, "Sammelbalken");
                    backstage::summary_fields(self, ui, backstage::DIALOG_LABEL_W);
                });
                if r.is("OK") {
                    return;
                }
                if r.cancel {
                    self.gantt = *before;
                }
                r
            }
        };
        if !r.cancel {
            self.details = Some(d);
        }
    }
}

/// Überschrift eines Abschnitts mit Linie, wie in den Word-Dialogen
fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(text)).strong());
        let r = ui.available_rect_before_wrap();
        ui.painter().hline(r.x_range(), r.center().y, ui.visuals().widgets.noninteractive.bg_stroke);
        ui.allocate_space(vec2(r.width(), 1.0));
    });
    ui.add_space(2.0);
}

/// Auswahlliste mit übersetzten Einträgen (Text, Wert), mit Vorrang für die Bedeutung bei Füllungen (Punkte = Muster, nicht Themen).
fn choice<T: PartialEq + Clone>(ui: &mut Ui, id: &str, cur: &mut T, items: &[(&str, T)]) {
    let shown = items.iter().find(|i| i.1 == *cur).map_or("–", |i| trc("Füllung", i.0));
    syslook::combo(id).width(150.0).selected_text(shown).show_ui(ui, |ui| {
        for (l, v) in items {
            ui.selectable_value(cur, v.clone(), trc("Füllung", l));
        }
    });
}

/// Welche Farbe des Entwurfs das Farbmenü ändert
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    Text,
    Fill,
    Gradient,
    Border,
}

/// Farbe wählen: automatisch (wie das Design), eine der Schnellfarben oder jede andere über das
/// gemeinsame Farbmenü; `none` bietet zusätzlich „Keine Farbe“ an.
fn color_choice(app: &mut Mindfrei, ui: &mut Ui, cur: &mut Option<String>, slot: Slot, none: bool) {
    const QUICK: [&str; 6] = ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#2f6db5", "#8a5cc2"];
    ui.horizontal(|ui| {
        if ui.sys_radio(cur.is_none(), tr("Automatisch")).clicked() {
            *cur = None;
        }
        if none && swatch_none(ui, theme::is_no_color(cur.as_deref())).clicked() {
            *cur = Some(theme::NO_COLOR.into());
        }
        for c in QUICK {
            if swatch(ui, parse_hex(c).unwrap_or(Color32::GRAY), cur.as_deref() == Some(c), c).clicked() {
                *cur = Some(c.into());
            }
        }
        let own = cur.as_deref().filter(|c| !QUICK.contains(c)).and_then(parse_hex);
        let wheel = colors_ui::wheel(ui, own);
        syslook::popup(&wheel).show(|ui| {
            let opts = colors_ui::MenuOpts { auto: Some("Automatisch"), none, ..Default::default() };
            match app.color_grid(ui, cur.as_deref(), opts) {
                Some(Pick::More) => app.open_colors(ColorTarget::Details(slot), cur.as_deref()),
                Some(Pick::Color(c)) => *cur = Some(c),
                Some(Pick::Auto) => *cur = None,
                Some(Pick::NoColor) => *cur = Some(theme::NO_COLOR.into()),
                None => return,
            }
            ui.close();
        });
    });
}

/// Farbe als Auswahlliste wie im Fenster „Schriftart“ von Word: Farbfeld bzw. `auto` („Automatisch“)
/// mit Winkel, darunter das gemeinsame Farbmenü.
fn color_list(app: &mut Mindfrei, ui: &mut Ui, cur: &mut Option<String>, slot: Slot, auto: &'static str) {
    let k = ribbon::Tok::palette(ui.visuals().dark_mode);
    let (r, resp) = ui.allocate_exact_size(vec2(158.0, syslook::field_height(ui)), Sense::click());
    let p = ui.painter();
    p.rect(r, 4.0, k.input_bg, Stroke::new(1.0, if resp.hovered() { k.dim } else { k.input_border }), StrokeKind::Inside);
    let left = r.left_center() + vec2(8.0, 0.0);
    match cur.as_deref().and_then(parse_hex) {
        Some(c) => {
            let chip = Rect::from_min_max(pos2(left.x, r.top() + 5.0), pos2(r.right() - 24.0, r.bottom() - 5.0));
            p.rect(chip, 2.0, c, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
        }
        None => {
            p.text(left, Align2::LEFT_CENTER, tr(auto), egui::TextStyle::Button.resolve(ui.style()), k.text);
        }
    }
    syslook::chevron(p, pos2(r.right() - 12.0, r.center().y), k.text);
    syslook::popup(&resp).show(|ui| {
        match app.color_grid(ui, cur.as_deref(), colors_ui::MenuOpts { auto: Some(auto), ..Default::default() }) {
            Some(Pick::More) => app.open_colors(ColorTarget::Details(slot), cur.as_deref()),
            Some(Pick::Color(c)) => *cur = Some(c),
            Some(Pick::Auto | Pick::NoColor) => *cur = None,
            None => return,
        }
        ui.close();
    });
}

impl Mindfrei {
    /// Wahl aus dem Fenster „Farben“ in den Entwurf übernehmen.
    pub(super) fn set_details_color(&mut self, slot: Slot, color: Option<&str>) {
        let color = color.map(str::to_string);
        match &mut self.details {
            Some(Details::Topic(_, _, draft)) => *draft.color_mut(slot) = color,
            Some(Details::Fill(_, _, draft)) => draft.gradient = color,
            Some(Details::Watermark(_, draft)) => (draft.look.color, draft.on) = (color, true),
            _ => {}
        }
    }
}

/// `map`: gezoomt wird die Map, sonst die Zeitskala der Gantt-Ansicht (dort gibt es keine Auswahl).
fn zoom_ui(ui: &mut Ui, to: &mut ZoomTo, pct: &mut f32, map: bool, range: std::ops::RangeInclusive<f32>) {
    heading(ui, "Zoommodus");
    ui.columns(2, |c| {
        for p in [200.0f32, 100.0, 75.0, 50.0] {
            if c[0].sys_radio(*to == ZoomTo::Percent && *pct == p, format!("{p:.0} %")).clicked() {
                (*to, *pct) = (ZoomTo::Percent, p);
            }
        }
        for (z, l) in [(ZoomTo::Map, if map { "Ganze Map" } else { "Ganzer Plan" }), (ZoomTo::Selection, "Auswahl")] {
            if z == ZoomTo::Selection && !map {
                continue;
            }
            if c[1].sys_radio(*to == z, tr(l)).clicked() {
                *to = z;
            }
        }
        syslook::field_row(&mut c[1], |ui| {
            ui.label(tr("Prozent:"));
            if syslook::spin(ui, pct, range.start() * 100.0..=range.end() * 100.0, 10.0, 74.0, |d| d.fixed_decimals(0).suffix(" %")).changed() {
                *to = ZoomTo::Percent;
            }
        });
    });
}
