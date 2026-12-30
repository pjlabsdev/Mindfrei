//! Abschnitt „Beziehung“: Beschriftung, Form, Strichart, Pfeile, Farbe und Stärke der ausgewählten Linie.

use super::*;
use crate::app::syslook::{combo, pane_button, pane_toggle};
use crate::i18n::tr;
use egui::{TextEdit, Ui};
use mindfrei_core::look::{ArrowLook, LineShape};

const SHAPES: [(&str, &str); 3] = [("curve", "Gebogen"), ("straight", "Gerade"), ("elbow", "Gewinkelt")];
const DASHES: [(&str, &str); 3] = [("solid", "Durchgezogen"), ("dash", "Gestrichelt"), ("dot", "Gepunktet")];

/// Auswahlfeld über die ganze Spalte; liefert die neu gewählte Kennung.
fn choice(ui: &mut Ui, id: &str, now: &str, list: &[(&'static str, &str)], tip: &str) -> Option<&'static str> {
    let name = list.iter().find(|x| x.0 == now).map_or("", |x| x.1);
    let mut picked = None;
    let r = combo(id).width(ui.available_width()).selected_text(tr(name)).show_ui(ui, |ui| {
        for &(key, label) in list {
            if ui.selectable_label(key == now, tr(label)).clicked() && key != now {
                picked = Some(key);
            }
        }
    });
    r.response.tip(tr(tip));
    picked
}

impl Mindfrei {
    /// Ausgewählte Beziehung.
    pub(super) fn arrow_section(&mut self, ui: &mut Ui) {
        let Some(i) = self.sel_arrow.filter(|&i| i < self.s.map.arrows.len()) else { return };
        let focus = std::mem::take(&mut self.focus_relation);
        section(ui, "Beziehung", Sec { reveal: focus, ..Sec::open() }, |ui| {
            let a = self.s.map.arrows[i].clone();
            ui.label(format!("{}  →  {}", self.first_line(a.from), self.first_line(a.to)));
            let mut label = a.label.clone();
            let r = ui.add(TextEdit::singleline(&mut label).hint_text(tr("Beschriftung")).desired_width(f32::INFINITY));
            parts::land(ui, &r, focus, 0.0);
            self.panel_snap(&r);
            if r.changed() {
                self.s.map.arrows[i].label.clone_from(&label);
                self.s.rec_typed("arrow.set", a.from, json!({"index": i, "label": label}));
                self.s.dirty = true;
            }
            if !self.s.map.arrows[i].label.is_empty() {
                self.label_format_row(ui, mindfrei_core::textfmt::arrow(&a), json!({"part": "arrow", "index": i}));
            }
            self.arrow_rows(ui, i);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if pane_button(ui, None, tr("Umkehren")).tip(tr("Anfang und Ende der Beziehung tauschen")).clicked() {
                    self.reverse_arrow(i);
                }
                if pane_button(ui, Icon::Delete, tr("Löschen")).tip(tr("Diese Beziehung löschen; die Punkte bleiben")).clicked() {
                    self.remove_arrow(i);
                }
            });
        });
    }

    /// Anfang und Ende einer Beziehung tauschen; die Linie behält ihren Verlauf.
    pub(in crate::app) fn reverse_arrow(&mut self, i: usize) {
        let Some(a) = self.s.map.arrows.get(i) else { return };
        let bend = a.bend.map(|[p, q]| [q, p]);
        self.exec("arrow.set", json!({"index": i, "from": a.to, "to": a.from, "bend": bend}));
    }

    fn arrow_rows(&mut self, ui: &mut Ui, i: usize) {
        let lk = ArrowLook::of(&self.s.map.arrows[i]);
        let mut change = None;
        row(ui, tr("Form"), |ui| {
            let now = match lk.shape {
                LineShape::Curve => "curve",
                LineShape::Straight => "straight",
                LineShape::Elbow => "elbow",
            };
            if let Some(s) = choice(ui, "pj_arrow_shape", now, &SHAPES, "Verlauf der Beziehungslinie") {
                change = Some(json!({"shape": s}));
            }
        });
        row(ui, tr("Strichart"), |ui| {
            if let Some(d) = choice(ui, "pj_arrow_dash", lk.dash.id(), &DASHES, "Strichart der Beziehungslinie") {
                change = Some(json!({"dash": d}));
            }
        });
        for (end, (head, key)) in [("Ansatz Anfang", "fromSide"), ("Ansatz Ende", "toSide")].into_iter().enumerate() {
            row(ui, tr(head), |ui| {
                let list = ribbon::LINE_SIDES.map(|(label, id)| (id, label));
                let now = lk.sides[end].map_or("auto", |s| mindfrei_core::look::SIDES[usize::from(s)]);
                if let Some(side) = choice(ui, key, now, &list, "Seite, an der die Linie ansetzt") {
                    change = Some(json!({key: side}));
                }
            });
        }
        row(ui, tr("Liniensprung"), |ui| {
            let list = ribbon::LINE_JUMPS.map(|(label, id)| (id, label));
            if let Some(j) = choice(ui, "pj_arrow_jump", lk.jump.id(), &list, "Wie die Linie über eine andere Beziehung hinweggeht, die sie kreuzt") {
                change = Some(json!({"jump": j}));
            }
        });
        if self.line_through_topic(i) {
            ui.label(tr("Diese von Hand geführte Linie läuft durch ein Thema."));
        }
        row(ui, tr("Pfeile"), |ui| {
            for (key, name, on) in [("start", "Anfang", lk.start), ("end", "Ende", lk.end)] {
                if pane_toggle(ui, on, tr(name)).tip(tr("Pfeilspitze ein- oder ausschalten")).clicked() {
                    change = Some(json!({key: !on}));
                }
            }
        });
        row(ui, tr("Stärke"), |ui| {
            if let Some(w) = number(ui, "pj_arrow_width", lk.width, 0.5..=8.0, 0.5, " pt") {
                change = Some(json!({"width": w}));
            }
        });
        row(ui, tr("Farbe"), |ui| {
            let cur = self.s.map.arrows[i].color.clone();
            self.color_wheel(ui, colors_ui::ColorTarget::Exec("arrow.set", "color", json!({"index": i})), cur.as_deref(), &[], colors_ui::MenuOpts { auto: Some("Automatisch"), none: false, ..Default::default() });
        });
        let plain = self.s.map.arrows[i].color.is_none() && lk == ArrowLook { back: lk.back, ..Default::default() };
        if ui.gated(gate(!plain, "Die Beziehung sieht schon aus wie im Design"), "Zurücksetzen", |ui| pane_button(ui, None, tr("Zurücksetzen"))).inner.tip(tr("Beziehung wieder wie im Design zeichnen")).clicked() {
            change = Some(json!({"reset": true}));
        }
        if let Some(mut p) = change {
            p["index"] = json!(i);
            self.exec("arrow.style", p);
        }
    }
}
