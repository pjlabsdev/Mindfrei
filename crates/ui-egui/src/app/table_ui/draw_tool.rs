//! Zeichenstift und Radierer: Tabelle aufziehen, Zellen mit einer Linie teilen, Rahmenlinien
//! nachziehen oder wegnehmen (wie „Tabelle zeichnen“ in Word).

use super::*;
use mindfrei_core::table::{HEIGHT_RANGE, WIDTH_RANGE};

/// Rahmenlinie nahe einer Stelle: waagrecht?, Zeile, Spalte der Zelle davor bzw. darüber, Linie.
fn border_at(h: &TableHit, p: Pos2) -> Option<(bool, usize, usize)> {
    let v = (p - h.origin) / h.z;
    let near = 5.0 / h.z;
    let g = &h.grid;
    let (r, c) = cell_at_raw(h, p);
    let line = |l: &[f32], x: f32| (0..l.len()).find(|i| (l[*i] - x).abs() <= near);
    match (line(&g.ys, v.y), line(&g.xs, v.x)) {
        (Some(i), None) => Some((true, i, c)),
        (None, Some(i)) => Some((false, i, r)),
        _ => None,
    }
}

/// Zelle unter einer Stelle, ohne auf verbundene Zellen zu achten.
fn cell_at_raw(h: &TableHit, p: Pos2) -> (usize, usize) {
    let v = (p - h.origin) / h.z;
    let index = |l: &[f32], x: f32| l[1..].iter().position(|y| x < *y).unwrap_or(l.len() - 2);
    (index(&h.grid.ys, v.y), index(&h.grid.xs, v.x))
}

impl Mindfrei {
    /// Zeichnen auf der ganzen Arbeitsfläche, solange Stift oder Radierer an ist.
    pub(super) fn tool_layer(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, area: Rect, hits: &[TableHit], t: &Theme) {
        let resp = ui.interact(area, egui::Id::unique("pj_table_tool"), Sense::click_and_drag());
        if resp.dragged_by(egui::PointerButton::Middle) {
            self.pan += resp.drag_delta();
            return;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }
        let (pressed, down, now) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.primary_down(), i.pointer.latest_pos()));
        if pressed && resp.is_pointer_button_down_on() {
            self.commit_edit();
            self.leave_table();
            self.tbl.tool_from = now;
        }
        let Some((from, to)) = self.tbl.tool_from.zip(now) else { return };
        let inside = hits.iter().rev().find(|h| h.rect().expand(4.0).contains(from));
        let pen = Stroke::new(1.5, t.select);
        match inside {
            Some(_) if self.tbl.tool == DrawTool::Eraser => {
                painter.add(egui::Shape::dashed_line(&[from, to], Stroke::new(3.0, t.select.gamma_multiply(0.5)), 4.0, 3.0));
            }
            Some(_) => {
                painter.add(egui::Shape::dashed_line(&straight(from, to), pen, 5.0, 3.0));
            }
            None if self.tbl.tool == DrawTool::Pen => {
                painter.rect_stroke(Rect::from_two_pos(from, to), 0.0, pen, StrokeKind::Middle);
            }
            None => {}
        }
        if down {
            ui.ctx().request_repaint();
            return;
        }
        self.tbl.tool_from = None;
        let hit = inside.cloned();
        match (self.tbl.tool, hit) {
            (DrawTool::Pen, None) => self.draw_new_table(Rect::from_two_pos(from, to), area),
            (DrawTool::Pen, Some(h)) => self.draw_line(&h, from, to),
            (DrawTool::Eraser, Some(h)) => self.erase_line(&h, from, to),
            _ => {}
        }
    }

    /// Was mit dem eingeschalteten Werkzeug zu tun ist; steht oben über der Map.
    pub(in crate::app) fn table_tool_banner(&self) -> Option<&'static str> {
        match self.tbl.tool {
            DrawTool::Off => None,
            DrawTool::Pen => Some(crate::i18n::tr("Tabelle zeichnen: Rechteck aufziehen oder Linien in eine Tabelle ziehen – Esc beendet")),
            DrawTool::Eraser => Some(crate::i18n::tr("Radierer: über eine Linie der Tabelle ziehen – Esc beendet")),
        }
    }

    /// Rechteck im Leeren: neues freies Thema mit einer Zelle dieser Größe.
    fn draw_new_table(&mut self, r: Rect, area: Rect) {
        if r.width() < 14.0 || r.height() < 10.0 {
            return;
        }
        let world = (r.center() - area.center() - self.pan) / self.zoom;
        let root = self.last_layout.as_ref().and_then(|l| l.get(self.s.map.root)).map_or((0.0, 0.0), |p| p.rect.center());
        let id = self.s.map.nodes.len();
        let steps = vec![
            ("node.addFloating", json!({"x": world.x - root.0, "y": world.y - root.1})),
            ("table.create", json!({"id": id, "rows": 1, "cols": 1, "colWidth": r.width() / self.zoom, "rowHeight": r.height() / self.zoom})),
        ];
        if self.exec_steps("Tabelle zeichnen", steps).is_some() {
            self.s.sel = id;
            self.deselected = None;
        }
    }

    /// Linie in der Tabelle: auf einem Rahmen gilt sie als neue Rahmenlinie, sonst teilt sie Zellen.
    fn draw_line(&mut self, h: &TableHit, from: Pos2, to: Pos2) {
        let [a, b] = straight(from, to);
        if a.distance(b) < 8.0 {
            return;
        }
        let flat = a.y == b.y;
        let line = json!({"line": self.tbl.line.kind.id(), "width": self.tbl.line.width, "color": self.tbl.line.color});
        let g = &h.grid;
        let (r0, c0) = cell_at_raw(h, a.min(b));
        let (r1, c1) = cell_at_raw(h, a.max(b));
        if let Some((_, i, _)) = border_at(h, a + (b - a) * 0.37).filter(|x| x.0 == flat) {
            let (count, which) = if flat { (g.rows(), if i == g.rows() { "bottom" } else { "top" }) } else { (g.cols(), if i == g.cols() { "right" } else { "left" }) };
            let k = if i == count { i - 1 } else { i };
            let mut p = if flat { json!({"id": h.id, "row": k, "col": c0, "cols": c1 - c0 + 1, "which": which}) } else { json!({"id": h.id, "row": r0, "col": k, "rows": r1 - r0 + 1, "which": which}) };
            if let (Some(o), Json::Object(x)) = (p.as_object_mut(), line) {
                o.extend(x);
            }
            self.exec("table.border", p);
        } else {
            // quer durch Zellen: jede getroffene Zelle in zwei teilen, von hinten nach vorn,
            // damit die Nummern der übrigen gleich bleiben
            let mut cells: Vec<(usize, usize)> = if flat { (c0..=c1).map(|c| g.fmt.anchor(r0, c)).collect() } else { (r0..=r1).map(|r| g.fmt.anchor(r, c0)).collect() };
            cells.dedup();
            let steps = cells.into_iter().rev().map(|(r, c)| ("table.splitCells", json!({"id": h.id, "row": r, "col": c, "rows": if flat { 2 } else { 1 }, "cols": if flat { 1 } else { 2 }}))).collect();
            if self.exec_steps("Zellen teilen", steps).is_some() {
                self.place_line(h, a, flat);
            }
        }
        self.s.sel = h.id;
        self.deselected = None;
    }

    /// Nach dem Teilen einer unverbundenen Zeile bzw. Spalte die Linie dorthin legen, wo gezeichnet wurde.
    fn place_line(&mut self, h: &TableHit, at: Pos2, flat: bool) {
        let g = &h.grid;
        let Some(t) = self.table_of(h.id) else { return };
        let (old, new) = if flat { (g.rows(), t.rows()) } else { (g.cols(), t.cols()) };
        if new != old + 1 {
            return;
        }
        let lines = if flat { &g.ys } else { &g.xs };
        let v = if flat { (at.y - h.origin.y) / h.z } else { (at.x - h.origin.x) / h.z };
        let (r, c) = cell_at_raw(h, at);
        let i = if flat { r } else { c };
        let range = if flat { HEIGHT_RANGE } else { WIDTH_RANGE };
        let mut sizes: Vec<f32> = lines.windows(2).map(|w| w[1] - w[0]).collect();
        let first = (v - lines[i]).max(range.0);
        let rest = (sizes[i] - first).max(range.0);
        sizes[i] = first;
        sizes.insert(i + 1, rest);
        // gehört noch zum Teilen: kein eigener Schritt im Verlauf
        let before = self.s.revision();
        self.exec("table.sizes", json!({"id": h.id, (if flat { "heights" } else { "widths" }): sizes}));
        if self.s.revision() != before {
            self.s.undo.pop();
            self.s.rec_merged();
        }
    }

    /// Radierer: die Linie zwischen zwei Zellen verschwindet, die Zellen werden eine; eine Linie
    /// am Rand der Tabelle wird unsichtbar.
    fn erase_line(&mut self, h: &TableHit, from: Pos2, to: Pos2) {
        let g = &h.grid;
        let steps: Vec<Pos2> = (0..=20).map(|i| from + (to - from) * (i as f32 / 20.0)).collect();
        let Some((flat, i, across)) = steps.iter().find_map(|p| border_at(h, *p)) else { return };
        let count = if flat { g.rows() } else { g.cols() };
        if i == 0 || i == count {
            let (k, which) = match (flat, i == 0) {
                (true, true) => (0, "top"),
                (true, false) => (count - 1, "bottom"),
                (false, true) => (0, "left"),
                (false, false) => (count - 1, "right"),
            };
            let (row, col) = if flat { (k, across) } else { (across, k) };
            self.exec("table.border", json!({"id": h.id, "row": row, "col": col, "which": which, "line": "none"}));
        } else {
            let (one, two) = if flat { ((i - 1, across), (i, across)) } else { ((across, i - 1), (across, i)) };
            let a = g.fmt.grow((one.0, one.1, two.0, two.1));
            self.exec("table.merge", json!({"id": h.id, "row": a.0, "col": a.1, "rows": a.2 - a.0 + 1, "cols": a.3 - a.1 + 1}));
        }
        self.s.sel = h.id;
        self.deselected = None;
    }
}

/// Linie genau waagrecht oder senkrecht, je nachdem, was näher liegt.
fn straight(a: Pos2, b: Pos2) -> [Pos2; 2] {
    let d = b - a;
    if d.x.abs() >= d.y.abs() {
        [a, pos2(b.x, a.y)]
    } else {
        [a, pos2(a.x, b.y)]
    }
}
