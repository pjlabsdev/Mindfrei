//! Fenster hinter dem kleinen Pfeil rechts unten in einer Menübandgruppe: alle Einstellungen der
//! Gruppe auf einen Blick, wie „Schriftart“ und „Absatz“ in Word. Übernommen wird erst mit OK, und
//! nur, was geändert wurde: bei mehreren ausgewählten Punkten bleibt alles andere je Punkt gleich.

use super::colors_ui::{ColorTarget, Pick};
use super::dialog::{below, heading, section, Dialog, Role};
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
    /// Schriftart oder Absatz: Stand beim Öffnen und Entwurf
    Topic(Part, Box<TopicFormat>, Box<TopicFormat>),
    /// Form und Linie der Map
    Map(MapLook, MapLook),
    /// Fülleffekte der Seite: Registerkarte, Stand beim Öffnen und Entwurf
    Fill(FillTab, Box<FillLook>, Box<FillLook>),
    Watermark(Box<WatermarkDraft>, Box<WatermarkDraft>),
    Zoom(ZoomTo, f32),
    /// Zeitachse und Balken der Gantt-Ansicht: wirkt sofort, Abbrechen stellt diesen Stand wieder her
    Gantt(GanttTab, GanttShow),
}

/// Welcher Teil des Registers Format gezeigt wird
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Font,
    Paragraph,
}

/// Registerkarten im Fenster der Gantt-Ansicht; jeder kleine Pfeil öffnet seine
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum GanttTab {
    Axis,
    Bars,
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
            "dialog.topic" => {
                self.open_format_pane(inspector::Page::Fill);
                return true;
            }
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
            "dialog.gantt" | "dialog.ganttBars" => {
                self.commit_edit();
                self.view = View::Gantt;
                self.details = Some(Details::Gantt(if id == "dialog.gantt" { GanttTab::Axis } else { GanttTab::Bars }, self.gantt));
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
                Part::Font => {
                    now.use_cell(&self.format_node(), self.s.map.depth(self.s.sel));
                    now.mixed = self.mixed_cells();
                }
            }
        } else {
            let ids = self.targets();
            now.compare(ids.iter().map(|&i| TopicFormat::of(&self.s.map, i)));
            if ids.iter().any(|&i| crate::more::scriptable(&self.s.map.nodes[i].text)) {
                now.no_script = None;
            }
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
                let r = buttons(Dialog::new(tr("Form und Linie der Map")).width(400.0)).show(ctx, |ui| new.ui(self, ui));
                if r.is("OK") {
                    if let Some(p) = new.params(old) {
                        self.apply_steps("Form und Linie der Map", &[], &[("style.set", p)]);
                    }
                    return;
                }
                r
            }
            Details::Fill(tab, old, new) => {
                let r = buttons(Dialog::new(tr("Fülleffekte")).width(562.0)).show(ctx, |ui| new.ui(self, ui, tab));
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
            Details::Gantt(tab, before) => {
                let r = buttons(Dialog::new(tr("Zeitachse und Balken")).width(410.0)).show(ctx, |ui| {
                    let names = [(GanttTab::Axis, tr("Zeitachse")), (GanttTab::Bars, tr("Balken"))];
                    super::dialog::tabs(ui, tab, &names, |ui, tab| match tab {
                        GanttTab::Axis => backstage::axis_fields(self, ui, backstage::DIALOG_LABEL_W),
                        GanttTab::Bars => {
                            heading(ui, "Aufgaben");
                            backstage::plan_fields(self, ui);
                            section(ui, "Sammelbalken");
                            backstage::summary_fields(self, ui, backstage::DIALOG_LABEL_W);
                        }
                    });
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

/// Auswahlliste mit übersetzten Einträgen (Text, Wert), mit Vorrang für die Bedeutung bei Füllungen (Punkte = Muster, nicht Themen).
fn choice<T: PartialEq + Clone>(ui: &mut Ui, id: &str, cur: &mut T, items: &[(&str, T)]) {
    let shown = items.iter().find(|i| i.1 == *cur).map_or("", |i| trc("Füllung", i.0));
    syslook::combo(id).width(150.0).selected_text(shown).show_ui(ui, |ui| {
        for (l, v) in items {
            ui.selectable_value(cur, v.clone(), trc("Füllung", l));
        }
    });
}

/// Farbe als Auswahlliste wie im Fenster „Schriftart“ von Word: Farbfeld bzw. `auto` („Automatisch“)
/// mit Winkel, darunter das gemeinsame Farbmenü. `true`: hier wurde gewählt.
fn color_list(app: &mut Mindfrei, ui: &mut Ui, cur: &mut Option<String>, auto: &'static str, mixed: bool) -> bool {
    let k = ribbon::Tok::palette(ui.visuals().dark_mode);
    let (r, resp) = ui.allocate_exact_size(vec2(158.0, syslook::field_height(ui)), Sense::click());
    let p = ui.painter();
    p.rect(r, 4.0, ui.visuals().widgets.inactive.weak_bg_fill, Stroke::new(1.0, if resp.hovered() { k.dim } else { k.input_border }), StrokeKind::Inside);
    let left = r.left_center() + vec2(8.0, 0.0);
    match cur.as_deref().and_then(parse_hex) {
        _ if mixed => {}
        Some(c) => {
            let chip = Rect::from_min_max(pos2(left.x, r.top() + 5.0), pos2(r.right() - 24.0, r.bottom() - 5.0));
            p.rect(chip, 2.0, c, Stroke::new(1.0, k.input_border), StrokeKind::Inside);
        }
        None => {
            p.text(left, Align2::LEFT_CENTER, tr(auto), egui::TextStyle::Button.resolve(ui.style()), k.text);
        }
    }
    syslook::chevron(p, pos2(r.right() - 12.0, r.center().y), k.text);
    // „Schriftfarbe“ kommt für Vorleseprogramme von der Beschriftung darüber
    ui.ctx().accesskit_node_builder(resp.id, |n| {
        n.set_role(egui::accesskit::Role::ComboBox);
        n.set_label(if mixed { "" } else { cur.as_deref().unwrap_or(tr(auto)) });
    });
    let mut picked = false;
    syslook::popup(&resp).show(|ui| {
        match app.color_grid(ui, cur.as_deref(), colors_ui::MenuOpts { auto: Some(auto), ..Default::default() }) {
            Some(Pick::Dropper) => {
                app.pick_from_screen(ColorTarget::Details, false);
                return ui.close();
            }
            Some(Pick::More) => {
                app.open_colors(ColorTarget::Details, cur.as_deref());
                return ui.close();
            }
            Some(Pick::Color(c)) => *cur = Some(c),
            Some(Pick::Auto | Pick::NoColor) => *cur = None,
            None => return,
        }
        picked = true;
        ui.close();
    });
    picked
}

impl Mindfrei {
    /// Wahl aus dem Fenster „Farben“ in den Entwurf übernehmen.
    pub(super) fn set_details_color(&mut self, color: Option<&str>) {
        let color = color.map(str::to_string);
        match &mut self.details {
            Some(Details::Topic(_, _, draft)) => {
                draft.color = color;
                draft.settle("color");
            }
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
            let field = syslook::spin(ui, pct, range.start() * 100.0..=range.end() * 100.0, 10.0, 74.0, |d| d.fixed_decimals(0).suffix(" %"));
            // wie in Word: gleich die Zahl tippen, Eingabetaste, fertig
            super::dialog::first_field(ui, &field);
            if field.changed() {
                *to = ZoomTo::Percent;
            }
        });
    });
}
