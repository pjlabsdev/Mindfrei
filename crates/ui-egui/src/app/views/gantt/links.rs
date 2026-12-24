//! Abhängigkeiten in der Gantt-Ansicht: Pfeile zeichnen, neue vom Griff am Balken ziehen,
//! vorhandene anklicken und lösen.

use super::*;
use super::route::path;
use crate::plan::Link;

/// Farbe des kritischen Pfads.
pub(super) const CRITICAL: Color32 = Color32::from_rgb(0xD1, 0x34, 0x38);

/// Bearbeiten der Abhängigkeiten.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct GanttLinks {
    /// Vorgänger der Verknüpfung, die gerade entsteht
    pub from: Option<NodeId>,
    /// mit dem Knopf „Verknüpfen“ begonnen: der nächste Klick wählt den Nachfolger (sonst wird gezogen)
    pub by_click: bool,
    /// angeklickte Verknüpfung (Vorgänger, Nachfolger)
    pub sel: Option<(NodeId, NodeId)>,
}

/// Wo Balken und die Namen daneben im aktuellen Bild stehen.
pub(super) struct Places {
    pub bars: HashMap<NodeId, Rect>,
    pub names: HashMap<NodeId, Rect>,
}

impl Places {
    /// Weg der Verknüpfung; `None`, wenn eine der Aufgaben nicht zu sehen ist.
    fn path(&self, from: NodeId, to: NodeId) -> Option<Vec<Pos2>> {
        Some(path(*self.bars.get(&from)?, *self.bars.get(&to)?, self.names.get(&from), self.names.values()))
    }
}

fn arrow(p: &egui::Painter, pts: &[Pos2], stroke: Stroke) {
    p.add(egui::Shape::line(pts.to_vec(), stroke));
    if let [.., from, tip] = pts {
        let dir = (*tip - *from).normalized();
        let side = dir.rot90() * 3.5;
        let back = *tip - dir * 6.0;
        p.add(egui::Shape::convex_polygon(vec![*tip, back + side, back - side], stroke.color, Stroke::NONE));
    }
}

/// Lage des Griffs rechts neben einem Balken.
pub(super) fn handle(bar: Rect, diamond: bool) -> Rect {
    Rect::from_center_size(pos2(bar.right() + if diamond { 15.0 } else { 11.0 }, bar.center().y), vec2(14.0, 14.0))
}

impl Mindfrei {
    /// Zeichnet alle Abhängigkeiten; ein Klick wählt eine aus, Entf oder das Kontextmenü löst sie.
    pub(super) fn gantt_links_draw(&mut self, ui: &mut Ui, p: &egui::Painter, k: &Tok, links: &[Link], at: &Places, critical: &HashSet<NodeId>) {
        for l in links {
            let Some(pts) = at.path(l.from, l.to) else { continue };
            let key = (l.from, l.to);
            let mut hovered = false;
            let mut remove = false;
            for (i, w) in pts.windows(2).enumerate() {
                let hit = Rect::from_two_pos(w[0], w[1]).expand(4.0);
                let r = ui.interact(hit.intersect(p.clip_rect()), ui.scope_id().with(("gantt-link", key, i)), Sense::click());
                let r = r.means(|| crate::i18n::trf("Verknüpfung von Punkt {} zu Punkt {}", &[&l.from, &l.to]));
                hovered |= r.hovered();
                if r.clicked() || r.secondary_clicked() {
                    self.gantt_links.sel = Some(key);
                }
                r.context_menu(|ui| {
                    if crate::app::syslook::icon_item(ui, crate::app::icons::Icon::Delete, "Verknüpfung lösen", true).clicked() {
                        remove = true;
                        ui.close();
                    }
                });
                let name = |id: NodeId| self.s.map.nodes[id].text.replace('\n', " ");
                r.on_hover_text(crate::i18n::trf("„{}“ beginnt nach „{}“ (anklicken und Entf löst die Verknüpfung)", &[&name(l.to), &name(l.from)]));
            }
            let sel = self.gantt_links.sel == Some(key);
            let color = if sel {
                k.accent
            } else if critical.contains(&l.from) && critical.contains(&l.to) {
                CRITICAL
            } else {
                k.dim
            };
            arrow(p, &pts, Stroke::new(if sel || hovered { 2.0 } else { 1.2 }, color));
            if remove {
                self.gantt_unlink(key);
            }
        }
    }

    /// Griff am Balken: von hier zum Nachfolger ziehen. Sichtbar, solange der Zeiger in der Zeile ist.
    pub(super) fn gantt_link_handle(&mut self, ui: &mut Ui, p: &egui::Painter, k: &Tok, bar: Rect, id: NodeId, row_hovered: bool) {
        if self.gantt_links.by_click || self.gantt_drag.is_some() {
            return;
        }
        let rect = handle(bar, crate::more::is_milestone(&self.s.map.nodes[id]));
        let r = ui.interact(rect.intersect(p.clip_rect()), ui.scope_id().with(("gantt-handle", id)), Sense::drag()).on_hover_cursor(egui::CursorIcon::Crosshair);
        if r.drag_started_by(egui::PointerButton::Primary) {
            self.gantt_links = GanttLinks { from: Some(id), by_click: false, sel: None };
        }
        let active = self.gantt_links.from == Some(id);
        if active || (row_hovered && self.gantt_links.from.is_none()) {
            p.circle(rect.center(), 4.0, if active || r.hovered() { k.accent } else { k.card }, Stroke::new(1.5, k.accent));
        }
        if self.gantt_links.from.is_none() {
            r.tip_icon(crate::i18n::tr("Auf eine andere Aufgabe ziehen: sie beginnt dann erst nach dieser"));
        }
    }

    /// Entstehende Verknüpfung bis zum Zeiger zeichnen und beim Loslassen anlegen. `target` ist die
    /// Aufgabe in der Zeile unter dem Zeiger.
    pub(super) fn gantt_link_drag(&mut self, ui: &Ui, p: &egui::Painter, k: &Tok, places: &Places, target: Option<NodeId>) {
        let Some(from) = self.gantt_links.from else { return };
        let (Some(a), Some(at)) = (places.bars.get(&from), ui.input(|i| i.pointer.latest_pos())) else { return };
        let target = target.filter(|&t| t != from);
        let start = pos2(a.right(), a.center().y);
        match target.and_then(|t| places.bars.get(&t).zip(places.path(from, t))) {
            Some((b, pts)) => {
                arrow(p, &pts, Stroke::new(1.5, k.accent));
                p.rect_stroke(b.expand(2.0), 5.0, Stroke::new(1.5, k.accent), egui::StrokeKind::Outside);
            }
            None => arrow(p, &[start, at], Stroke::new(1.5, k.accent)),
        }
        if !self.gantt_links.by_click && ui.input(|i| i.pointer.any_released()) {
            self.gantt_links.from = None;
            if let Some(to) = target {
                self.gantt_link(from, to);
            }
        }
    }

    pub(super) fn gantt_link(&mut self, from: NodeId, to: NodeId) {
        self.exec("task.link", json!({"from": from, "to": to}));
    }

    fn gantt_unlink(&mut self, (from, to): (NodeId, NodeId)) {
        self.exec("task.unlink", json!({"from": from, "to": to}));
        self.gantt_links.sel = None;
    }

    /// Knopf „Verknüpfen“: von der ausgewählten Aufgabe zur nächsten angeklickten.
    pub(in crate::app) fn gantt_link_toggle(&mut self) {
        let on = self.gantt_links.from.is_none();
        self.gantt_links = GanttLinks { from: on.then_some(self.s.sel), by_click: on, sel: None };
    }

    /// Klick auf eine Aufgabe: auswählen oder, nach „Verknüpfen“, als Nachfolger nehmen.
    pub(super) fn gantt_pick(&mut self, id: NodeId, keys: Modifiers) {
        match self.gantt_links.from.filter(|_| self.gantt_links.by_click) {
            Some(from) => {
                self.gantt_links = GanttLinks::default();
                if from != id {
                    self.gantt_link(from, id);
                }
            }
            None => {
                self.gantt_links.sel = None;
                let order: Vec<NodeId> = self.gantt_rows().iter().map(|r| r.id).collect();
                return self.select_row(id, &order, keys);
            }
        }
        self.multi.clear();
        self.pick_topic(id);
    }

    /// Esc bricht das Verknüpfen ab, Entf löst die ausgewählte Verknüpfung.
    pub(super) fn gantt_link_keys(&mut self, ui: &Ui) {
        if ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        if (self.gantt_links.from.is_some() || self.gantt_links.sel.is_some()) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.gantt_links = GanttLinks::default();
            ui.ctx().stop_dragging();
        }
        if let Some(key) = self.gantt_links.sel {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace)) {
                self.gantt_unlink(key);
            }
        }
    }
}
