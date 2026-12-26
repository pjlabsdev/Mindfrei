//! „Form und Linie der Map“: Form der Punkte, Linienführung, Farben, Nummerierung und Abstand.

use super::*;
use crate::model::{LineStyle, MapStyle, Shape};

#[derive(Clone, PartialEq, Debug)]
pub(in crate::app) struct MapLook {
    /// None = Haupt- und Unterthemen verschieden
    pub shape: Option<Shape>,
    pub line: LineStyle,
    pub colored: bool,
    pub rainbow: bool,
    pub numbering: bool,
    /// Abstand zwischen den Punkten in Prozent
    pub spacing: f32,
}

const LINES: [LineStyle; 6] = [LineStyle::Curve, LineStyle::Taper, LineStyle::Elbow, LineStyle::RoundElbow, LineStyle::Arc, LineStyle::Straight];

impl MapLook {
    pub fn of(st: &MapStyle) -> Self {
        MapLook { shape: st.one_shape(), line: st.line, colored: st.colored_lines, rainbow: st.rainbow, numbering: st.numbering, spacing: (st.spacing * 100.0).round() }
    }

    /// Parameter für `style.set`: nur Geändertes (eine eigene Form löst z. B. das Design).
    pub fn params(&self, old: &MapLook) -> Option<Json> {
        let mut p = serde_json::Map::new();
        if let Some(s) = self.shape.filter(|_| self.shape != old.shape) {
            p.insert("shape".into(), json!(s.id()));
        }
        if self.line != old.line {
            p.insert("line".into(), json!(self.line.id()));
        }
        for (k, a, b) in [("coloredLines", self.colored, old.colored), ("rainbow", self.rainbow, old.rainbow), ("numbering", self.numbering, old.numbering)] {
            if a != b {
                p.insert(k.into(), json!(a));
            }
        }
        if self.spacing != old.spacing {
            p.insert("spacing".into(), json!(self.spacing / 100.0));
        }
        (!p.is_empty()).then_some(Json::Object(p))
    }

    pub(super) fn ui(&mut self, app: &Mindfrei, ui: &mut Ui) {
        heading(ui, "Form");
        ui.horizontal_wrapped(|ui| {
            for s in Shape::ALL {
                ui.sys_radio_value(&mut self.shape, Some(s), tr(s.label()));
            }
        });
        heading(ui, "Linie");
        egui::Grid::new("map_look").num_columns(2).spacing(vec2(14.0, 8.0)).show(ui, |ui| {
            ui.label(tr("Linienführung:"));
            ui.gated(app.line_form_gate(), "Linienführung", |ui| choice(ui, "map_line", &mut self.line, &LINES.map(|l| (l.label(), l))));
            ui.end_row();
        });
        ui.gated(app.line_color_gate(), "Farbige Linien", |ui| ui.sys_checkbox(&mut self.colored, tr("Linien in Astfarbe statt grau")));
        ui.gated(app.rainbow_gate(), "Regenbogen", |ui| ui.sys_checkbox(&mut self.rainbow, tr("Jeder Hauptast in eigener Farbe")));
        heading(ui, "Abstand");
        syslook::field_row(ui, |ui| {
            ui.label(tr("Abstand zwischen den Punkten"));
            ui.add(Slider::new(&mut self.spacing, 40.0..=300.0).integer().suffix(" %"));
        });
        ui.sys_checkbox(&mut self.numbering, tr("Hauptäste und Unterpunkte nummerieren (1., 1.1 …)"));
    }
}
