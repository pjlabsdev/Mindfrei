//! Zeitbalken mit der Maus ziehen: in der Mitte verschieben, an den Enden Start oder Ende ändern.

use super::*;

/// Angefasster Teil eines Balkens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::app) enum Part {
    /// ganzer Balken, die Dauer bleibt
    Move,
    /// linkes Ende
    Start,
    /// rechtes Ende
    End,
}

/// Laufendes Ziehen. Tagesbreite und Beginn der Zeitachse bleiben dabei stehen, damit sich der
/// Balken nicht unter dem Zeiger wegbewegt; nur am linken Rand kommen frühere Tage dazu.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct GanttDrag {
    pub id: NodeId,
    pub part: Part,
    /// Daten vor dem Ziehen (Tagnummern)
    pub start: Option<i64>,
    pub end: Option<i64>,
    /// Tag unter dem Zeiger beim Anfassen (Tagnummer mit Bruchteil)
    pub grab: f64,
    /// Verschiebung in ganzen Tagen
    pub delta: i64,
    pub min: i64,
    pub max: i64,
    pub day_w: f32,
    /// angefangener Tag beim Erweitern nach links
    pub ahead: f32,
}

impl GanttDrag {
    /// Start und Ende nach dem Ziehen.
    pub fn dates(&self) -> (Option<i64>, Option<i64>) {
        dragged(self.start, self.end, self.part, self.delta)
    }

    /// Aufgaben, die durch das Ziehen hinter ihre Vorgänger rücken (auch die gezogene selbst).
    pub fn pushed(&self, map: &crate::model::Map, links: &[crate::plan::Link]) -> Vec<(NodeId, crate::plan::Dates)> {
        use crate::plan::Change;
        let change = match self.part {
            Part::Move => Change::Move,
            Part::Start => Change::Start,
            Part::End => Change::End,
        };
        if self.delta == 0 { Vec::new() } else { crate::plan::pushed(map, links, self.id, self.dates(), change) }
    }
}

/// Neue Daten nach `delta` Tagen. Verschieben ändert nur vorhandene Daten; ein gezogenes Ende
/// ergänzt das fehlende Datum und überholt das andere nicht.
pub(super) fn dragged(start: Option<i64>, end: Option<i64>, part: Part, delta: i64) -> (Option<i64>, Option<i64>) {
    let (Some(s), Some(e)) = (start.or(end), end.or(start)) else { return (start, end) };
    if delta == 0 {
        return (start, end);
    }
    match part {
        Part::Move => (start.map(|d| d + delta), end.map(|d| d + delta)),
        Part::Start => (Some((s + delta).min(e)), Some(e)),
        Part::End => (Some(s), Some((e + delta).max(s))),
    }
}

/// Zeitraum eines Balkens als Text, mit Arbeitstagen.
fn span_text(s: i64, e: i64) -> String {
    let t = |day| crate::i18n::date(&crate::plan::day_iso(day));
    let days = crate::i18n::trf("{} AT", &[&crate::more::workdays(s, e)]);
    if s == e { format!("{} · {days}", t(s)) } else { format!("{} – {} · {days}", t(s), t(e)) }
}

impl Mindfrei {
    /// Mausbedienung eines Balkens. `s`/`e` sind die gezeigten Daten (beim Ziehen die neuen).
    pub(super) fn gantt_bar_input(&mut self, ui: &mut Ui, chart: &egui::Painter, bar: Rect, id: NodeId, (s, e): (Option<i64>, Option<i64>), ax: Axis) {
        let node = &self.s.map.nodes[id];
        let diamond = crate::more::is_milestone(node);
        // ein markierter Meilenstein hat keine Dauer zum Ziehen; ein eintägiger Balken (auch als
        // Raute gezeigt) lässt sich dagegen neben der Raute wieder länger ziehen
        let marked = node.prop(crate::model::P_MILESTONE) == Some("true");
        let (out, inner) = if diamond { (8.0, 0.0) } else { (4.0, (bar.width() / 3.0).min(6.0)) };
        let left = Rect::from_min_max(pos2(bar.left() - out, bar.top()), pos2(bar.left() + inner, bar.bottom()));
        let right = Rect::from_min_max(pos2(bar.right() - inner, bar.top()), pos2(bar.right() + out, bar.bottom()));
        let zones = [(Part::Move, bar), (Part::Start, left), (Part::End, right)];
        for (part, rect) in zones.into_iter().take(if marked { 1 } else { 3 }) {
            // unter der stehenden Namensspalte und dem Kopf ist nichts anzufassen
            let rect = rect.intersect(chart.clip_rect());
            if !rect.is_positive() && self.gantt_drag.is_none_or(|d| d.id != id) {
                continue;
            }
            let r = ui.interact(rect, ui.scope_id().with(("gantt-bar", id, part)), Sense::CLICK | Sense::DRAG).means(|| {
                let what = match part {
                    Part::Move => "Balken von Punkt {}",
                    Part::Start => "Anfang des Balkens von Punkt {}",
                    Part::End => "Ende des Balkens von Punkt {}",
                };
                crate::i18n::trf(what, &[&id])
            });
            let cursor = if part != Part::Move {
                egui::CursorIcon::ResizeHorizontal
            } else if r.dragged() {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            };
            let r = r.on_hover_and_drag_cursor(cursor);
            if r.clicked() {
                self.gantt_pick(id, ui.input(|i| i.modifiers));
                self.show_pane_soon(ui.ctx());
            }
            if r.double_clicked() {
                self.pick_topic(id);
                self.run("node.taskEdit");
            }
            let day_at = |x: f32| ax.min as f64 + f64::from((x - ax.x0) / ax.day_w);
            if r.drag_started_by(egui::PointerButton::Primary) {
                if let Some(p) = ui.input(|i| i.pointer.press_origin()) {
                    self.pick_topic(id);
                    self.multi.clear();
                    self.gantt_links = GanttLinks::default();
                    self.gantt_drag = Some(GanttDrag { id, part, start: s, end: e, grab: day_at(p.x), delta: 0, min: ax.min, max: ax.max, day_w: ax.day_w, ahead: 0.0 });
                }
            }
            let Some(mut drag) = self.gantt_drag.filter(|d| d.id == id && d.part == part) else {
                if let (Some(a), Some(b), None) = (s.or(e), e.or(s), self.gantt_drag) {
                    // mit festgehaltenem Plan auch die Abweichung
                    let late = match crate::plan::delay(&self.s.map.nodes[id]).unwrap_or(0) {
                        0 => String::new(),
                        n if n > 0 => format!("\n{}", crate::i18n::trf("{} AT später als geplant", &[&n])),
                        n => format!("\n{}", crate::i18n::trf("{} AT früher als geplant", &[&-n])),
                    };
                    r.on_hover_text(span_text(a, b) + &late);
                }
                continue;
            };
            if let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
                let delta = (day_at(p.x) - drag.grab).round() as i64;
                if delta != drag.delta {
                    drag.delta = delta;
                    self.gantt_drag = Some(drag);
                    ui.ctx().request_repaint();
                }
                // ganz links angekommen: frühere Tage davorsetzen, ab dem nächsten Bild sichtbar
                let clip = chart.clip_rect();
                if r.dragged() && p.x < clip.left() && ax.x0 >= clip.left() - 0.5 {
                    drag.ahead += (clip.left() - p.x).min(6.0) / ax.day_w;
                    drag.min -= drag.ahead.floor() as i64;
                    drag.ahead = drag.ahead.fract();
                    self.gantt_drag = Some(drag);
                    ui.ctx().request_repaint();
                } else if r.dragged() {
                    scroll_along(ui, chart.clip_rect(), p);
                }
            }
            // hinter einen Vorgänger kommt der Balken nicht zurück
            let map = &self.s.map;
            let held = drag.pushed(map, &crate::plan::links(map)).into_iter().find(|(i, _)| *i == id).map(|(_, d)| d);
            let (ns, ne) = held.unwrap_or_else(|| drag.dates());
            if r.drag_stopped() {
                self.gantt_drag = None;
                let mut params = json!({"id": id});
                for (key, old, new) in [("start", drag.start, ns), ("end", drag.end, ne)] {
                    if let Some(d) = new.filter(|_| new != old) {
                        params[key] = json!(crate::plan::day_iso(d));
                    }
                }
                if (ns, ne) != (drag.start, drag.end) {
                    self.exec("node.task", params);
                }
                if held.is_some() {
                    self.refuse(Some("Verschieben"), "Die Aufgabe beginnt erst nach ihrem Vorgänger");
                }
            } else if let (Some(a), Some(b)) = (ns.or(ne), ne.or(ns)) {
                // am rechten Rand nicht umbrechen
                r.show_tooltip_ui(|ui| {
                    ui.add(egui::Label::new(span_text(a, b)).extend());
                });
            }
        }
    }

    /// Esc bricht das Ziehen ab, die Daten bleiben wie vorher.
    pub(super) fn gantt_drag_cancel(&mut self, ui: &Ui) {
        if self.gantt_drag.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.gantt_drag = None;
            ui.ctx().stop_dragging();
        }
    }
}

/// Zeiger links oder rechts außerhalb des Diagramms: Zeitachse langsam mitrollen.
fn scroll_along(ui: &Ui, chart: Rect, p: Pos2) {
    let step = if p.x > chart.right() {
        -(p.x - chart.right()).min(6.0)
    } else if p.x < chart.left() {
        (chart.left() - p.x).min(6.0)
    } else {
        return;
    };
    ui.scroll_with_delta_animation(vec2(step, 0.0), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}
