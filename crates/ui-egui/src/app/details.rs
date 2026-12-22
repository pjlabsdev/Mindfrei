//! Fenster hinter dem kleinen Pfeil rechts unten in einer Menübandgruppe: alle Einstellungen der
//! Gruppe auf einen Blick, wie „Schriftart“ und „Absatz“ in Word. Übernommen wird erst mit OK, und
//! nur, was geändert wurde: bei mehreren ausgewählten Punkten bleibt alles andere je Punkt gleich.

use super::dialog::{Dialog, Role};
use super::syslook::{Slider, SysUi as _};
use super::*;
use crate::i18n::tr;
use egui::{RichText, Ui};
use serde_json::Value as Json;

mod map_look;
mod topic;
mod topic_ui;
#[cfg(test)]
mod tests;
use map_look::*;
use topic::*;

pub(super) enum Details {
    /// Schriftart, Absatz oder Thema formatieren: Stand beim Öffnen und Entwurf
    Topic(Part, Box<TopicFormat>, Box<TopicFormat>),
    /// Form und Linie der Map
    Map(MapLook, MapLook),
    Zoom(ZoomTo, f32),
}

/// Welcher Teil des Punktformats gezeigt wird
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
            "dialog.zoom" => {
                self.details = Some(Details::Zoom(ZoomTo::Percent, (self.zoom * 100.0).round()));
                return true;
            }
            _ => return false,
        };
        self.commit_edit();
        let now = Box::new(TopicFormat::of(&self.s.map, self.s.sel));
        self.details = Some(Details::Topic(part, now.clone(), now));
        true
    }

    /// Schritte als ein Verlaufsschritt ausführen, Fehler in die Statuszeile.
    fn apply_steps(&mut self, label: &str, ids: &[NodeId], steps: &[(&'static str, Json)]) {
        if steps.is_empty() {
            return;
        }
        if let Err(e) = self.s.execute_batch(label, ids, steps) {
            self.status = e;
        }
        self.run_search();
    }

    pub(super) fn details_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.details.take() else { return };
        let buttons = |d: Dialog| d.button("OK", Role::Default).button("Abbrechen", Role::Cancel);
        let r = match &mut d {
            Details::Topic(part, _, draft) => {
                let (title, w) = match part {
                    Part::Font => ("Schriftart", 420.0),
                    Part::Paragraph => ("Absatz", 380.0),
                    Part::Topic => ("Thema formatieren", 420.0),
                };
                let r = buttons(Dialog::new(tr(title)).id("details").width(w)).show(ctx, |ui| draft.ui(ui, *part));
                if r.is("OK") {
                    if let Details::Topic(_, old, new) = &d {
                        let steps = new.steps(old);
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
            Details::Zoom(to, pct) => {
                let r = buttons(Dialog::new(tr("Zoom")).width(300.0)).show(ctx, |ui| zoom_ui(ui, to, pct));
                if r.is("OK") {
                    match to {
                        ZoomTo::Percent => {
                            self.zoom = (*pct / 100.0).clamp(0.15, 4.0);
                            self.center_on = Some(self.s.sel);
                        }
                        ZoomTo::Map => self.run("view.fit"),
                        ZoomTo::Selection => self.run("view.selection"),
                    }
                    return;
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

/// Auswahlliste mit übersetzten Einträgen (Text, Wert)
fn choice<T: PartialEq + Clone>(ui: &mut Ui, id: &str, cur: &mut T, items: &[(&str, T)]) {
    let shown = items.iter().find(|i| i.1 == *cur).map_or("–", |i| tr(i.0));
    egui::ComboBox::from_id_salt(id).width(150.0).selected_text(shown).show_ui(ui, |ui| {
        for (l, v) in items {
            ui.selectable_value(cur, v.clone(), tr(l));
        }
    });
}

/// Farbe wählen: automatisch (wie das Design) oder eine beliebige Farbe; `none` bietet zusätzlich
/// „Keine Farbe“ an.
fn color_choice(ui: &mut Ui, cur: &mut Option<String>, none: bool) {
    ui.horizontal(|ui| {
        if ui.sys_radio(cur.is_none(), tr("Automatisch")).clicked() {
            *cur = None;
        }
        if none && swatch_none(ui, theme::is_no_color(cur.as_deref())).clicked() {
            *cur = Some(theme::NO_COLOR.into());
        }
        for c in ["#242424", "#c42b1c", "#d08a1f", "#2f8f6b", "#2f6db5", "#8a5cc2"] {
            if swatch(ui, parse_hex(c).unwrap_or(Color32::GRAY), cur.as_deref() == Some(c), c).clicked() {
                *cur = Some(c.into());
            }
        }
        let c = cur.as_deref().and_then(parse_hex).unwrap_or(Color32::GRAY);
        let mut rgb = [c.r(), c.g(), c.b()];
        if ui.color_edit_button_srgb(&mut rgb).on_hover_text(tr("Weitere Farben …")).changed() {
            *cur = Some(to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2])));
        }
    });
}

fn zoom_ui(ui: &mut Ui, to: &mut ZoomTo, pct: &mut f32) {
    heading(ui, "Zoommodus");
    ui.columns(2, |c| {
        for p in [200.0f32, 100.0, 75.0, 50.0] {
            if c[0].sys_radio(*to == ZoomTo::Percent && *pct == p, format!("{p:.0} %")).clicked() {
                (*to, *pct) = (ZoomTo::Percent, p);
            }
        }
        for (z, l) in [(ZoomTo::Map, "Ganze Map"), (ZoomTo::Selection, "Auswahl")] {
            if c[1].sys_radio(*to == z, tr(l)).clicked() {
                *to = z;
            }
        }
        c[1].horizontal(|ui| {
            ui.label(tr("Prozent:"));
            if ui.add(egui::DragValue::new(pct).range(15.0..=400.0).fixed_decimals(0).suffix(" %")).changed() {
                *to = ZoomTo::Percent;
            }
        });
    });
}
