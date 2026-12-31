//! Maus in der Tabelle: Einfügemarke setzen, markieren, Linien ziehen, Zeilen und Spalten
//! einfügen.

use super::cells::cell_field;
use super::*;
use mindfrei_core::table::{Edge, HEIGHT_RANGE, WIDTH_RANGE};

/// Was unter dem Zeiger liegt.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Zone {
    /// Spaltenlinie rechts der Spalte `i - 1`, Zeilenlinie unter der Zeile `i - 1`
    ColLine(usize),
    RowLine(usize),
    /// schmaler Streifen links in der Zelle: markiert die ganze Zelle
    Edge(usize, usize),
    Cell(usize, usize),
}

/// Streifen über und neben der Tabelle zum Markieren von Spalten und Zeilen
const STRIP: f32 = 11.0;
/// Abstand der ⊕-Knöpfe vom Rand der Tabelle
const PLUS: f32 = 13.0;

fn index(lines: &[f32], v: f32) -> usize {
    lines[1..].iter().position(|x| v < *x).unwrap_or(lines.len().saturating_sub(2))
}

/// Zelle unter einer Stelle (am Rand die nächstgelegene), verbundene als ihre erste.
pub(super) fn cell_at(h: &TableHit, p: Pos2) -> (usize, usize) {
    let v = (p - h.origin) / h.z;
    h.grid.fmt.anchor(index(&h.grid.ys, v.y), index(&h.grid.xs, v.x))
}

fn zone(h: &TableHit, p: Pos2) -> Zone {
    let v = (p - h.origin) / h.z;
    let near = 3.5 / h.z;
    let g = &h.grid;
    let (r, c) = (index(&g.ys, v.y), index(&g.xs, v.x));
    if let Some(i) = (1..=g.cols()).find(|i| (g.xs[*i] - v.x).abs() <= near) {
        // nicht mitten durch eine verbundene Zelle
        if i == g.cols() || g.fmt.anchor(r, i - 1) != g.fmt.anchor(r, i) {
            return Zone::ColLine(i);
        }
    }
    if let Some(i) = (1..=g.rows()).find(|i| (g.ys[*i] - v.y).abs() <= near) {
        if i == g.rows() || g.fmt.anchor(i - 1, c) != g.fmt.anchor(i, c) {
            return Zone::RowLine(i);
        }
    }
    let (r, c) = g.fmt.anchor(r, c);
    if (v.x - g.xs[c]) * h.z < (g.fmt.padding().0 * h.z).clamp(3.0, 9.0) {
        Zone::Edge(r, c)
    } else {
        Zone::Cell(r, c)
    }
}

/// Griff links oben: Klick markiert die ganze Tabelle, Ziehen bewegt den Punkt.
pub(super) fn handle_rect(h: &TableHit) -> Rect {
    Rect::from_center_size(h.origin - vec2(9.0, 9.0), vec2(15.0, 15.0))
}

impl Mindfrei {
    /// Tabellen auf der Arbeitsfläche: Markierung zeichnen und Maus verarbeiten.
    pub(in crate::app) fn table_layer(&mut self, ui: &mut egui::Ui, painter: &egui::Painter, area: Rect, t: &Theme) {
        self.check_cursor();
        let hits = draw::table_hits();
        if self.tbl.gridlines {
            hits.iter().for_each(|h| missing_lines(painter, h));
        }
        let active = self.table_topic();
        if let Some(h) = hits.iter().find(|h| Some(h.id) == active) {
            self.paint_marks(painter, h, t);
        }
        let space = ui.input(|i| i.key_down(Key::Space)) && !self.writing_focus(ui.ctx());
        let busy = space || self.link_from.is_some() || self.painter_from.is_some() || self.link_pick.is_some() || self.drag_node.is_some() || self.marquee.is_some() || self.drag_bend.is_some() || self.drag_part.is_some();
        if self.tbl.tool != DrawTool::Off {
            self.tool_layer(ui, painter, area, &hits, t);
        } else if !busy {
            for h in &hits {
                self.table_zones(ui, h, active == Some(h.id), painter, area, t);
            }
        }
        self.table_drag(ui, &hits, painter, t);
        self.follow_cell(ui.ctx(), &hits, area);
        let cur = self.tbl.cur.as_ref().filter(|c| c.edit.is_some()).map(|c| c.id);
        if let Some(h) = hits.iter().find(|h| Some(h.id) == cur) {
            self.cell_editor(ui, h, area, t);
        }
        draw::set_open_cell(self.tbl.cur.as_ref().filter(|c| c.edit.is_some()).map(|c| (c.id, c.anchor.0, c.anchor.1)));
    }

    /// Wechselt die Einfügemarke in eine Zelle außerhalb des Fensters oder wächst die Zelle beim
    /// Schreiben hinaus, rückt die Map nach.
    fn follow_cell(&mut self, ctx: &egui::Context, hits: &[TableHit], area: Rect) {
        let found = self.tbl.cur.as_ref().and_then(|c| Some((hits.iter().find(|h| h.id == c.id)?, c.head)));
        let Some((h, (r, c))) = found.filter(|_| self.tbl.drag.is_none() && !ctx.input(|i| i.pointer.any_down())) else { return };
        let cell = h.grid.cell_rect(h.origin, h.z, r, c);
        let key = Some((h.id, r, c, (cell.width() / h.z) as i32));
        if self.tbl.seen == key {
            return;
        }
        self.tbl.seen = key;
        let inner = area.shrink(24.0);
        // zu große Zellen: der Anfang muss sichtbar sein
        let shift = |lo: f32, hi: f32, a: f32, b: f32| if lo < a || hi - lo > b - a { a - lo } else if hi > b { b - hi } else { 0.0 };
        let v = vec2(shift(cell.left(), cell.right(), inner.left(), inner.right()), shift(cell.top(), cell.bottom(), inner.top(), inner.bottom()));
        if v != Vec2::ZERO {
            self.pan += v;
            ctx.request_repaint();
        }
    }

    /// Griff der ausgewählten Tabelle: Klick markiert sie ganz, Ziehen bewegt den Punkt.
    pub(in crate::app) fn table_handle(&self) -> Option<(NodeId, Rect)> {
        let id = self.table_topic()?;
        draw::table_hits().iter().find(|h| h.id == id).map(|h| (h.id, handle_rect(h)))
    }

    fn writing_focus(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|m| m.has_focus(cell_field()))
    }

    /// Markierte Zellen tönen, Griff und Ecke der ausgewählten Tabelle zeigen.
    fn paint_marks(&self, painter: &egui::Painter, h: &TableHit, t: &Theme) {
        if let Some((_, a)) = self.cell_range().filter(|_| self.tbl.cur.as_ref().is_some_and(|c| c.edit.is_none())) {
            let r = h.grid.area_rect(h.origin, h.z, a);
            painter.rect_filled(r, 0.0, t.select.gamma_multiply(0.22));
            painter.rect_stroke(r, 0.0, Stroke::new(1.0, t.select.gamma_multiply(0.8)), StrokeKind::Inside);
        }
        let k = ribbon::Tok::of(t);
        let r = handle_rect(h);
        painter.rect(r, 2.0, k.menu_bg, Stroke::new(1.0, k.border), StrokeKind::Inside);
        icons::paint(painter, r.shrink(2.0), icons::Icon::MoveAll, k.text, k.accent);
        let c = Rect::from_center_size(h.rect().right_bottom() + vec2(5.0, 5.0), vec2(7.0, 7.0));
        painter.rect(c, 1.0, k.menu_bg, Stroke::new(1.0, k.dim), StrokeKind::Inside);
    }

    fn table_zones(&mut self, ui: &mut egui::Ui, h: &TableHit, active: bool, painter: &egui::Painter, area: Rect, t: &Theme) {
        let body = h.rect().expand2(vec2(3.0, 3.0)).intersect(area);
        if !body.is_positive() {
            return;
        }
        let id = egui::Id::unique(("pj_table", h.id));
        let resp = ui.interact(body, id, Sense::click_and_drag()).means(|| crate::i18n::trf("Punkt {}", &[&h.id]));
        let (primary, shift, cmd, dbl) = ui.input(|i| (i.pointer.primary_pressed(), i.modifiers.shift, i.modifiers.command, i.pointer.button_double_clicked(egui::PointerButton::Primary)));
        let pos = resp.interact_pointer_pos().or(resp.hover_pos());
        if let Some(z) = resp.hover_pos().map(|p| zone(h, p)) {
            ui.ctx().set_cursor_icon(match z {
                Zone::ColLine(_) => egui::CursorIcon::ResizeColumn,
                Zone::RowLine(_) => egui::CursorIcon::ResizeRow,
                Zone::Edge(..) => egui::CursorIcon::Cell,
                Zone::Cell(..) => egui::CursorIcon::Text,
            });
        }
        // mittlere Taste verschiebt wie überall die Ansicht
        if resp.dragged_by(egui::PointerButton::Middle) {
            self.pan += resp.drag_delta();
        }
        let pressed = primary && resp.is_pointer_button_down_on();
        if let Some(p) = pos.filter(|_| pressed || resp.clicked() || resp.secondary_clicked()) {
            let z = zone(h, p);
            if resp.secondary_clicked() {
                self.right_press(h.id, z);
            } else if pressed && cmd {
                self.commit_edit();
                self.leave_table();
                self.select_click(h.id, true, false);
                self.show_pane_soon(ui.ctx());
            } else if pressed {
                self.press(h, z, p, shift);
                self.show_pane_soon(ui.ctx());
            }
            if resp.clicked() && dbl {
                match z {
                    // Doppelklick auf eine Linie: optimale Breite bzw. Höhe
                    Zone::ColLine(i) => {
                        self.exec("table.width", json!({"id": h.id, "col": i - 1, "width": null}));
                    }
                    Zone::RowLine(i) => {
                        self.exec("table.height", json!({"id": h.id, "row": i - 1, "height": null}));
                    }
                    Zone::Edge(r, _) => self.select_cells(h.id, (r, 0), (r, h.grid.cols() - 1)),
                    Zone::Cell(..) => self.explain_locked(h.id),
                }
            }
        }
        self.table_context(&resp);
        if active {
            self.outer_zones(ui, h, painter, area, t);
        }
    }

    fn press(&mut self, h: &TableHit, z: Zone, p: Pos2, shift: bool) {
        self.commit_edit();
        if self.tb_tools {
            self.close_title_block();
        }
        match z {
            Zone::ColLine(i) => self.tbl.drag = Some(Drag::ColLine(i, p)),
            Zone::RowLine(i) => self.tbl.drag = Some(Drag::RowLine(i, p)),
            Zone::Edge(r, c) | Zone::Cell(r, c) if shift && self.cell_cursor().is_some_and(|x| x.id == h.id) => {
                let anchor = self.tbl.cur.as_ref().map_or((r, c), |x| x.anchor);
                self.select_cells(h.id, anchor, (r, c));
            }
            Zone::Edge(r, c) => {
                self.select_cells(h.id, (r, c), (r, c));
                self.tbl.drag = Some(Drag::Cells(p));
            }
            Zone::Cell(r, c) => {
                self.enter_cell(h.id, (r, c), Caret::Points(p, p));
                self.tbl.drag = Some(Drag::Cells(p));
            }
        }
        if matches!(z, Zone::ColLine(_) | Zone::RowLine(_)) && self.s.sel != h.id {
            self.leave_table();
            self.s.sel = h.id;
            self.deselected = None;
        }
    }

    /// Rechtsklick außerhalb der Markierung setzt die Einfügemarke um, in ihr bleibt sie stehen.
    fn right_press(&mut self, id: NodeId, z: Zone) {
        let (r, c) = match z {
            Zone::Edge(r, c) | Zone::Cell(r, c) => (r, c),
            Zone::ColLine(i) => (0, i - 1),
            Zone::RowLine(i) => (i - 1, 0),
        };
        let inside = self.cell_range().is_some_and(|(x, a)| x == id && (a.0..=a.2).contains(&r) && (a.1..=a.3).contains(&c));
        if !inside {
            self.commit_edit();
            self.enter_cell(id, (r, c), Caret::End);
        }
    }

    /// Bereiche um die Tabelle: Spalten- und Zeilenmarkierung, ⊕-Knöpfe, Griff und Ecke.
    fn outer_zones(&mut self, ui: &mut egui::Ui, h: &TableHit, painter: &egui::Painter, area: Rect, t: &Theme) {
        let b = h.rect();
        let k = ribbon::Tok::of(t);
        let id = egui::Id::unique(("pj_table_out", h.id));
        let top = Rect::from_min_max(pos2(b.left() + 4.0, b.top() - STRIP), pos2(b.right() + 6.0, b.top() - 3.5));
        let left = Rect::from_min_max(pos2(b.left() - STRIP, b.top() + 4.0), pos2(b.left() - 3.5, b.bottom() + 6.0));
        for (col, rect) in [(true, top), (false, left)] {
            let rect = rect.intersect(area);
            if !rect.is_positive() {
                continue;
            }
            let resp = ui.interact(rect, id.with(col), Sense::CLICK | Sense::DRAG);
            let lines = if col { &h.grid.xs } else { &h.grid.ys };
            let at = |p: Pos2| if col { (p.x - b.left()) / h.z } else { (p.y - b.top()) / h.z };
            let place = |i: usize| if col { pos2(b.left() + lines[i] * h.z, b.top() - PLUS) } else { pos2(b.left() - PLUS, b.top() + lines[i] * h.z) };
            // ⊕ erscheint, wenn der Zeiger im Streifen nahe einer Linie steht
            let plus_id = id.with(("plus", col));
            let shown: Option<usize> = ui.data(|d| d.get_temp(plus_id));
            let near = |p: Pos2| (0..lines.len()).find(|i| (lines[*i] - at(p)).abs() * h.z <= 6.0);
            let mut now = resp.hover_pos().and_then(near);
            if let Some(i) = shown.filter(|i| *i < lines.len()) {
                let r = Rect::from_center_size(place(i), vec2(16.0, 16.0));
                let plus = ui.interact(r, plus_id, Sense::click());
                let tip = if col { "Spalte hier einfügen" } else { "Zeile hier einfügen" };
                if plus.hovered() {
                    now = Some(i);
                    let line = if col { [place(i) + vec2(0.0, 7.0), pos2(place(i).x, b.bottom())] } else { [place(i) + vec2(7.0, 0.0), pos2(b.right(), place(i).y)] };
                    painter.line_segment(line, Stroke::new(1.5, k.accent));
                }
                if now.is_some() {
                    painter.circle(place(i), 6.5, if plus.hovered() { k.accent } else { k.menu_bg }, Stroke::new(1.2, k.accent));
                    let c = if plus.hovered() { k.on_accent } else { k.accent };
                    for d in [vec2(3.2, 0.0), vec2(0.0, 3.2)] {
                        painter.line_segment([place(i) - d, place(i) + d], Stroke::new(1.4, c));
                    }
                }
                if plus.tip_icon(crate::i18n::tr(tip)).clicked() {
                    let key = if col { "col" } else { "row" };
                    let (n, after) = if i == 0 { (0, false) } else { (i - 1, true) };
                    self.exec("table.insert", json!({"id": h.id, key: n, "after": after}));
                }
            }
            ui.data_mut(|d| match now {
                Some(i) => {
                    d.insert_temp(plus_id, i);
                }
                None => d.remove::<usize>(plus_id),
            });
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed())) {
                let i = index(lines, at(p));
                let (last_r, last_c) = (h.grid.rows() - 1, h.grid.cols() - 1);
                let (a, z) = if col { ((0, i), (last_r, i)) } else { ((i, 0), (i, last_c)) };
                self.commit_edit();
                let from = self.tbl.cur.as_ref().filter(|c| c.id == h.id && ui.input(|x| x.modifiers.shift)).map(|c| if col { (0, c.anchor.1) } else { (c.anchor.0, 0) });
                self.select_cells(h.id, from.unwrap_or(a), z);
                self.tbl.drag = Some(if col { Drag::Cols } else { Drag::Rows });
            }
        }
        let corner = Rect::from_center_size(b.right_bottom() + vec2(5.0, 5.0), vec2(13.0, 13.0));
        let resp = ui.interact(corner, id.with("corner"), Sense::DRAG);
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe);
        }
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.drag_started()) {
            self.commit_edit();
            self.tbl.drag = Some(Drag::Corner(p));
        }
    }

    /// Laufendes Ziehen; Maße gelten erst beim Loslassen (bis dahin eine gestrichelte Linie).
    fn table_drag(&mut self, ui: &egui::Ui, hits: &[TableHit], painter: &egui::Painter, t: &Theme) {
        let Some(drag) = self.tbl.drag.clone() else { return };
        let (down, now, shift, esc) = ui.input(|i| (i.pointer.primary_down(), i.pointer.latest_pos(), i.modifiers.shift, i.key_pressed(Key::Escape)));
        let Some((h, p)) = hits.iter().find(|h| h.id == self.s.sel).zip(now) else {
            self.tbl.drag = None;
            return;
        };
        if !down || esc {
            self.tbl.drag = None;
        }
        let b = h.rect();
        let dash = |a: Pos2, z: Pos2| {
            painter.add(egui::Shape::dashed_line(&[a, z], Stroke::new(1.2, t.select), 4.0, 3.0));
        };
        let g = &h.grid;
        let commit = !down && !esc;
        match drag {
            Drag::Cells(from) => {
                let at = cell_at(h, p);
                let first = cell_at(h, from);
                let writing = self.tbl.cur.as_ref().is_some_and(|c| c.edit.is_some());
                let head = self.tbl.cur.as_ref().map(|c| c.head);
                if at == first && writing && b.contains(p) {
                    if let Some(e) = self.tbl.cur.as_mut().and_then(|c| c.edit.as_mut()) {
                        if down && from.distance(p) > 3.0 {
                            e.caret = Caret::Points(from, p);
                        }
                    }
                } else if (at != first || !writing) && head != Some(at) {
                    self.select_cells(h.id, first, at);
                }
            }
            Drag::Cols | Drag::Rows => {
                if let Some(c) = &mut self.tbl.cur {
                    let at = cell_at(h, p);
                    c.head = if matches!(drag, Drag::Cols) { (g.rows() - 1, at.1) } else { (at.0, g.cols() - 1) };
                }
            }
            Drag::ColLine(i, from) => {
                let d = (p.x - from.x) / h.z;
                let own = g.xs[i] - g.xs[i - 1];
                let w = (own + d).clamp(WIDTH_RANGE.0, WIDTH_RANGE.1);
                let x = b.left() + (g.xs[i - 1] + w) * h.z;
                if (p.x - from.x).abs() > 2.0 {
                    dash(pos2(x, b.top() - 30.0), pos2(x, b.bottom() + 30.0));
                    if commit {
                        let mut widths: Vec<Option<f32>> = (0..g.cols()).map(|c| g.fmt.width(c)).collect();
                        widths[i - 1] = Some(w);
                        // innen wandert die Linie: die Spalte daneben gleicht aus (mit Umschalt nicht)
                        if i < g.cols() && !shift {
                            let next = g.xs[i + 1] - g.xs[i];
                            let room = (next - (w - own)).max(WIDTH_RANGE.0);
                            widths[i - 1] = Some(own + next - room);
                            widths[i] = Some(room);
                        }
                        self.exec("table.sizes", json!({"id": h.id, "widths": widths}));
                    }
                }
            }
            Drag::RowLine(i, from) => {
                let v = (g.ys[i] - g.ys[i - 1] + (p.y - from.y) / h.z).clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1);
                let y = b.top() + (g.ys[i - 1] + v) * h.z;
                if (p.y - from.y).abs() > 2.0 {
                    dash(pos2(b.left() - 30.0, y), pos2(b.right() + 30.0, y));
                    if commit {
                        self.exec("table.height", json!({"id": h.id, "row": i - 1, "height": v}));
                    }
                }
            }
            Drag::Corner(from) => {
                let size = (b.size() + (p - from)).max(vec2(20.0, 12.0));
                painter.add(egui::Shape::dashed_line(&[b.left_top(), pos2(b.left() + size.x, b.top()), b.left_top() + size, pos2(b.left(), b.top() + size.y), b.left_top()], Stroke::new(1.2, t.select), 4.0, 3.0));
                if commit && (p - from).length() > 2.0 {
                    let (fx, fy) = (size.x / b.width(), size.y / b.height());
                    let parts = |l: &[f32], f: f32, r: (f32, f32)| -> Vec<f32> { l.windows(2).map(|w| ((w[1] - w[0]) * f).clamp(r.0, r.1)).collect() };
                    self.exec("table.sizes", json!({"id": h.id, "widths": parts(&g.xs, fx, WIDTH_RANGE), "heights": parts(&g.ys, fy, HEIGHT_RANGE)}));
                }
            }
        }
        ui.ctx().request_repaint();
    }
}

/// Zellen ohne Rahmenlinie zart gestrichelt andeuten (Gitternetzlinien anzeigen).
fn missing_lines(painter: &egui::Painter, h: &TableHit) {
    let g = &h.grid;
    let (rows, cols) = (g.rows(), g.cols());
    let s = Stroke::new(0.8, h.text.gamma_multiply(0.35));
    let at = |x: usize, y: usize| h.origin + vec2(g.xs[x], g.ys[y]) * h.z;
    let dash = |a: Pos2, b: Pos2| {
        painter.add(egui::Shape::dashed_line(&[a, b], s, 2.5, 2.5));
    };
    for i in 0..=rows {
        for c in 0..cols {
            let inside = i > 0 && i < rows && g.fmt.anchor(i - 1, c) == g.fmt.anchor(i, c);
            if !inside && g.fmt.edge_h(i, c, rows, cols) == Edge::None {
                dash(at(c, i), at(c + 1, i));
            }
        }
    }
    for i in 0..=cols {
        for r in 0..rows {
            let inside = i > 0 && i < cols && g.fmt.anchor(r, i - 1) == g.fmt.anchor(r, i);
            if !inside && g.fmt.edge_v(r, i, rows, cols) == Edge::None {
                dash(at(i, r), at(i, r + 1));
            }
        }
    }
}
