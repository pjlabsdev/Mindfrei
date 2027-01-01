//! Designformen, Wasserzeichen, Legenden und Beziehungspfeile.

use super::*;
use mindfrei_core::textfmt;

/// Umriss eines runden Rechtecks ohne doppelten Endpunkt.
pub(super) fn ring_of(r: Rect, radius: f32) -> Vec<Pos2> {
    if radius < 0.5 {
        return vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    }
    let mut v = rounded_ring(r, radius);
    v.pop();
    v
}

impl Scene<'_> {
    /// Punkt nach der Designvorlage zeichnen (Form, Füllung, Rand je Ebene wie in EdrawMind);
    /// gibt die Textfarbe zurück. None = die Map hat kein solches Design.
    pub(super) fn design_node(&self, pen: &mut dyn Pen, p: &Placed, r: Rect, bg: Option<Color32>, no_fill: bool) -> Option<Color32> {
        let (d, _) = design_of(self.map)?;
        let map = self.map;
        let z = self.z;
        let lk = d.level(p.depth, p.dir == Dir::Free);
        let paint = |x| design_paint(map, p.id, x);
        let fill = if no_fill { None } else { bg.or_else(|| paint(lk.fill)) };
        let fill2 = if bg.is_some() || no_fill { None } else { paint(lk.fill2) };
        // Handzeichnung: helle Grundfläche, darauf Kritzelstriche in der Füllfarbe
        let fill_text = fill;
        let scribble = if lk.hand && bg.is_none() && !matches!(lk.shape, 5 | 6) { fill } else { None };
        let fill = match scribble {
            Some(f) => Some(mix(f, self.theme.background, 0.35)),
            None => fill,
        };
        let line = paint(lk.line).filter(|_| lk.lw > 0.0);
        let lw = lk.lw * z.sqrt();
        let stroke = line.map(|c| (lw, c));
        let radius = super::node_shape::level_radius(lk.shape, lk.round, r, p.depth, z);
        let kind = design_kind(lk.shape);
        let outline: Option<Vec<Pos2>> = kind.and_then(|k| shape_outline(k, r));
        if let Some(m) = self.motif() {
            let plate = super::motif::Plate { r, ring: outline.unwrap_or_else(|| ring_of(r, radius)), convex: kind.is_none_or(convex), radius, fill, stroke, shape: lk.shape, depth: p.depth, left: p.dir == Dir::Left, pick: mindfrei_core::edraw::things::pick(map, p.id) };
            self.motif_node(pen, m, &plate);
            let own = paint(lk.text).map(|c| c.to_opaque()).unwrap_or(self.theme.text);
            // andere Farbschemata und eigene Füllungen: Schrift, die sich nicht abhebt, wechselt
            return Some(match fill {
                Some(f) if bg.is_some() || !super::motif::readable(f, own) => on(f),
                None if !super::motif::readable(self.theme.background, own) => self.theme.text,
                _ => own,
            });
        }
        if lk.shadow && fill.is_some() {
            let sh = Color32::from_black_alpha(if self.theme.dark { 90 } else { 34 });
            match &outline {
                Some(pts) => pen.fill_shape(&pts.iter().map(|q| *q + vec2(0.0, 2.0 * z)).collect::<Vec<_>>(), sh),
                None => pen.rect(r.translate(vec2(0.0, 2.0 * z)).expand(1.0 * z), radius, sh, None),
            }
        }
        match (&outline, lk.shape) {
            (Some(pts), _) => {
                if let Some(f) = fill {
                    if kind.is_some_and(convex) {
                        pen.polygon(pts, f);
                    } else {
                        pen.fill_shape(pts, f);
                    }
                }
                if let Some((w, c)) = stroke {
                    let mut ring = pts.clone();
                    ring.push(pts[0]);
                    pen.polyline(&ring, w, c, false);
                }
            }
            (None, 5) => {
                if let Some(f) = fill {
                    pen.rect(r, 3.0 * z, f, None);
                }
                if let Some((w, c)) = stroke {
                    pen.polyline(&[r.left_bottom(), r.right_bottom()], w, c, false);
                }
            }
            (None, 6) => {
                if let Some(f) = fill {
                    pen.rect(r, radius, f, None);
                }
            }
            _ => match (fill, fill2) {
                (Some(a), Some(b)) => {
                    // Verlauf von links nach rechts (wie die Vorlagen von EdrawMind)
                    pen.rect(r, radius, b, None);
                    pen.rect(Rect::from_min_max(r.min, pos2(r.center().x + radius, r.max.y)), radius, a, None);
                    let (x0, x1) = (r.left() + radius, r.right() - radius);
                    let steps = 24;
                    for k in 0..steps {
                        let f0 = k as f32 / steps as f32;
                        let f1 = (k + 1) as f32 / steps as f32;
                        let band = Rect::from_min_max(pos2(x0 + (x1 - x0) * f0, r.top()), pos2(x0 + (x1 - x0) * f1 + 0.6, r.bottom()));
                        pen.rect(band, 0.0, mix(a, b, (f0 + f1) / 2.0), None);
                    }
                    if let Some(s) = stroke {
                        pen.rect(r, radius, Color32::TRANSPARENT, Some(s));
                    }
                }
                _ => pen.rect(r, radius, fill.unwrap_or(Color32::TRANSPARENT), stroke),
            },
        }
        if let Some(f) = scribble {
            // Zickzack von links nach rechts, innerhalb der Form
            // schräge Striche hin und her wie mit dem Filzstift, innerhalb der Form
            let q = r.shrink2(vec2(r.height() * 0.22, r.height() * 0.16));
            let step = (q.height() / 4.0).max(2.0 * z);
            let slant = q.height() * 0.45;
            let n = (((q.width() - slant) / step) as usize).max(2);
            let pts: Vec<Pos2> = (0..=n).map(|k| {
                let x = q.left() + (q.width() - slant) * k as f32 / n as f32;
                if k % 2 == 0 { pos2(x, q.bottom()) } else { pos2(x + slant, q.top()) }
            }).collect();
            pen.polyline(&pts, step * 0.8, f, false);
        }
        let plain = if map.nodes[p.id].link.is_some() { self.theme.link } else { self.theme.text };
        // Farben, die das Design nicht vorsieht: Schrift, die sich nicht abhebt, wechselt
        let lost = |ground: Color32| rainbow_switched(map) && paint(lk.text).is_some_and(|c| !super::motif::readable(ground, c));
        Some(match fill_text {
            Some(f) if bg.is_some() || lost(f) => on(f),
            None if lost(self.theme.background) => plain,
            f => paint(lk.text).map(|c| c.to_opaque()).unwrap_or_else(|| f.map_or(plain, on)),
        })
    }
}

/// Abstand der Zeilen in der Beschriftung einer Beziehung, in Schriftgrößen.
const ARROW_LINE: f32 = 1.3;

impl Scene<'_> {
    /// Lage der Sprechblase: auf der linken Seite nach links, sonst nach rechts oben.
    /// Sprechblase: Platz aus der Anordnung (dort freigehalten), in Bildschirmkoordinaten.
    pub fn callout_rect(&self, p: &Placed) -> Option<Rect> {
        self.map.nodes[p.id].callout.as_ref()?;
        p.callout.as_ref().map(|c| self.r(c))
    }

    /// Alles, was gezeichnet wird (Punkte, Beziehungsbögen mit Beschriftung, Sprechblasen), in Bildschirmkoordinaten.
    pub fn extent(&self) -> Rect {
        let mut b = Rect::NOTHING;
        for p in &self.layout.placed {
            b = b.union(self.motif_reach(self.r(&p.rect), p.id, if p.id == self.map.root { 0 } else { p.depth }));
            if let Some(c) = self.callout_rect(p) {
                b = b.union(c);
            }
        }
        for sb in &self.layout.summaries {
            b = b.union(self.r(&sb.label));
        }
        // Äste, die um Punkte herum geführt werden, können über die Punkte hinausragen
        for c in self.layout.curves.iter().flatten().filter(|p| p.len() > 1).flat_map(|p| p.iter()) {
            for q in bezier_points(c.map(|(x, y)| self.s(x, y)), 12) {
                b = b.union(Rect::from_center_size(q, vec2(6.0, 6.0) * self.z));
            }
        }
        for p in &self.layout.panels {
            b = b.union(self.r(&p.rect));
        }
        // Achsen (Rand für Strichstärke, Pfeilspitze und Schwanzflosse)
        let rim = if self.layout.kind.fishbone() { 44.0 } else { 24.0 };
        for &(x, y) in self.layout.axes.iter().flatten() {
            b = b.union(Rect::from_center_size(self.s(x, y), vec2(rim, rim) * self.z));
        }
        for &(x, y) in self.layout.links.iter().flat_map(|l| &l.1) {
            b = b.union(Rect::from_center_size(self.s(x, y), vec2(6.0, 6.0) * self.z));
        }
        for f in &self.layout.frames {
            if f.outline.is_empty() {
                b = b.union(self.r(&f.rect).expand(2.0 * self.z));
            }
            for &(x, y) in &f.outline {
                b = b.union(Rect::from_center_size(self.s(x, y), vec2(4.0, 4.0) * self.z));
            }
        }
        for i in 0..self.map.arrows.len() {
            if let Some(path) = self.arrow_path(i) {
                let lk = mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]);
                let pts = arrow_points(&path, &lk, self.z);
                for &q in &pts {
                    b = b.union(Rect::from_center_size(q, vec2(12.0, 12.0) * self.z));
                }
                // Beschriftung an ihrer Stelle auf dem Weg
                if let Some(r) = self.arrow_label(i, &pts) {
                    b = b.union(r.expand(2.0 * self.z));
                }
            }
        }
        b
    }

    /// Eine Zeile einer Beschriftung mit fett, kursiv und unterstrichen; `size` in Weltmaß.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn label_text(&self, pen: &mut dyn Pen, at: Pos2, anchor: Align2, s: &str, size: f32, f: textfmt::TextFmt, col: Color32) {
        let fs = size * self.z;
        if f.italic {
            pen.text_italic(at, anchor, s, fs, f.bold, col);
        } else {
            pen.text(at, anchor, s, fs, f.bold, col);
        }
        if f.underline {
            let r = anchor.anchor_size(at, vec2((self.text_w)(s, size, f.bold) * self.z, fs * 1.2));
            let y = r.top() + fs * 1.12;
            pen.polyline(&[pos2(r.left(), y), pos2(r.right(), y)], (fs / 14.0).max(0.8), col, false);
        }
    }

    pub(super) fn callout(&self, pen: &mut dyn Pen, p: &Placed) {
        let z = self.z;
        let Some(text) = self.map.nodes[p.id].callout.as_deref() else { return };
        let r = self.r(&p.rect);
        let des = design_of(self.map).map(|(d, _)| d.callout);
        let col = des.and_then(|l| design_paint(self.map, p.id, l.line).or_else(|| design_paint(self.map, p.id, l.fill))).unwrap_or_else(|| branch_color(self.map, self.theme, p.id));
        let Some(b) = self.callout_rect(p) else { return };
        // Callout nach dem Design: Füllung, Rand und Schrift wie in EdrawMind
        let fill = des.and_then(|l| design_paint(self.map, p.id, l.fill)).unwrap_or_else(|| mix(self.theme.background, col, 0.14));
        let tcol = des.and_then(|l| design_paint(self.map, p.id, l.text)).map(|c| c.to_opaque()).unwrap_or(if des.is_some() { on(fill) } else { self.theme.text });
        // Spitze von der Kante der Blase, die dem Punkt zugewandt ist, zum Punkt
        let near_x = |x: f32| x.min(b.right() - 24.0 * z).max(b.left() + 10.0 * z);
        if b.bottom() <= r.top() || b.top() >= r.bottom() {
            let above = b.bottom() <= r.top();
            let edge = if above { b.bottom() - 1.0 } else { b.top() + 1.0 };
            let tip_y = if above { r.top() } else { r.bottom() };
            let tip_x = r.center().x.clamp(b.left() - 40.0 * z, b.right() + 40.0 * z);
            let bx = near_x(tip_x - 7.0 * z);
            pen.polygon(&[pos2(bx, edge), pos2(bx + 14.0 * z, edge), pos2(tip_x, tip_y)], col);
        } else {
            let left = b.right() <= r.left();
            let edge = if left { b.right() - 1.0 } else { b.left() + 1.0 };
            let tip_x = if left { r.left() } else { r.right() };
            let cy = b.center().y;
            pen.polygon(&[pos2(edge, cy - 7.0 * z), pos2(edge, cy + 7.0 * z), pos2(tip_x, r.center().y)], col);
        }
        pen.rect(b, 8.0 * z, fill, Some((1.4 * z.sqrt(), col)));
        let f = textfmt::callout(&self.map.nodes[p.id]);
        let size = f.pt(textfmt::CALLOUT_PT);
        let mut y = b.top() + 6.0 * z;
        for l in textfmt::label_lines(text) {
            self.label_text(pen, pos2(b.left() + 10.0 * z, y), Align2::LEFT_TOP, &l, size, f, tcol);
            y += crate::layout::CALLOUT_LINE * z * size / textfmt::CALLOUT_PT;
        }
    }

    /// Punkte einer Beziehung (Bildschirm), für Zeichnen und Treffertest.
    pub fn arrow_curve(&self, i: usize) -> Option<[Pos2; 4]> {
        crate::route::arrow_curve(self.layout, self.map, i).map(|c| c.map(|(x, y)| self.s(x, y)))
    }

    /// Weg einer Beziehung auf dem Bildschirm (eine oder mehrere Kurven).
    pub fn arrow_path(&self, i: usize) -> Option<Vec<[Pos2; 4]>> {
        crate::route::arrow_path(self.layout, i).map(|v| v.iter().map(|c| c.map(|(x, y)| self.s(x, y))).collect())
    }

    /// Beziehungen einer Ebene: `back` = die im Hintergrund, unter Ästen und Themen.
    pub(super) fn arrows(&self, pen: &mut dyn Pen, back: bool) {
        let z = self.z;
        for (i, a) in self.map.arrows.iter().enumerate() {
            let lk = mindfrei_core::look::ArrowLook::of(a);
            // eingeklappte Enden: die Linie gilt dem sichtbaren Oberthema
            let Some((from, to)) = mindfrei_core::route::arrow_ends(self.layout, self.map, a) else { continue };
            if lk.back != back || !self.show.part.has_arrow(from, to) {
                continue;
            }
            let Some(path) = self.arrow_path(i) else { continue };
            pen.fade(self.show.seen(from).min(self.show.seen(to)));
            // ohne eigene Farbe: Farbe der Beziehung aus dem Design
            let rel = design_of(self.map).map(|(d, _)| d.relation);
            let col = a.color.as_deref().and_then(parse_hex).or_else(|| rel.and_then(|r| design_paint(self.map, self.map.root, r.line))).unwrap_or(mix(self.theme.muted, self.theme.text, 0.3));
            let sel = self.sel_arrow == Some(i);
            let w = if sel { lk.width + 0.9 } else { lk.width } * z.sqrt();
            let col = if sel { self.theme.select } else { col };
            let pts = arrow_points(&path, &lk, z);
            let (Some(&first), Some(&end)) = (pts.first(), pts.last()) else { continue };
            // ganz außerhalb, auch mit Spitzen und Beschriftung: nicht erst in Striche zerlegen
            let label = self.arrow_label(i, &pts);
            let reach = (30.0 + 4.0 * lk.width) * z.max(1.0);
            if self.clip.is_some_and(|c| !c.expand(reach).intersects(Rect::from_points(&pts)) && label.is_none_or(|l| !c.intersects(l))) {
                continue;
            }
            for piece in self.hops(i, &lk, &pts) {
                match lk.dash {
                    mindfrei_core::look::Dash::Dash => pen.polyline(&piece, w, col, true),
                    d => dashed_polyline(pen, &piece, w, col, d.pattern(w)),
                }
            }
            let s = (6.0 + 2.0 * lk.width) * z.sqrt();
            let n = pts.len();
            if lk.end && n >= 2 {
                // Richtung aus einem Stück Abstand, damit kurze Endstücke der Kurve nicht kippen
                let back = pts.iter().rev().find(|q| q.distance(end) > s * 0.8).copied().unwrap_or(pts[n - 2]);
                arrow_head(pen, back, end, s, col);
            }
            if lk.start && n >= 2 {
                let fwd = pts.iter().find(|q| q.distance(first) > s * 0.8).copied().unwrap_or(pts[1]);
                arrow_head(pen, fwd, first, s, col);
            }
            if let Some(r) = label {
                let size = lk.text.pt(textfmt::ARROW_PT);
                pen.rect(r, 5.0 * z, self.theme.background, Some((1.0, col)));
                let lines = textfmt::label_lines(&a.label);
                let top = r.center().y - (lines.len() - 1) as f32 * ARROW_LINE * size * z / 2.0;
                for (i, l) in lines.iter().enumerate() {
                    let at = pos2(r.center().x, top + i as f32 * ARROW_LINE * size * z);
                    self.label_text(pen, at, Align2::CENTER_CENTER, l, size, lk.text, self.theme.text);
                }
            }
        }
    }

    /// Linienzug der Beziehung `i`, mit Liniensprung in Stücken. Springen beide an einer Kreuzung,
    /// springt die spätere.
    fn hops(&self, i: usize, lk: &mindfrei_core::look::ArrowLook, pts: &[Pos2]) -> Vec<Vec<Pos2>> {
        use mindfrei_core::look::{ArrowLook, Jump};
        if lk.jump == Jump::None {
            return vec![pts.to_vec()];
        }
        let around = Rect::from_points(pts);
        let others: Vec<Vec<Pos2>> = self.map.arrows.iter().enumerate()
            .filter(|&(j, a)| j != i && (j < i || ArrowLook::of(a).jump == Jump::None))
            .filter_map(|(j, a)| Some(arrow_points(&self.arrow_path(j)?, &ArrowLook::of(a), self.z)))
            .filter(|o| Rect::from_points(o).intersects(around))
            .collect();
        jumps::hop(pts, &others, 6.0 * self.z, lk.jump)
    }

    /// Kasten der Beschriftung einer Beziehung auf ihrem Linienzug `pts`.
    pub(super) fn arrow_label(&self, i: usize, pts: &[Pos2]) -> Option<Rect> {
        let a = self.map.arrows.get(i).filter(|a| !a.label.is_empty())?;
        let lk = mindfrei_core::look::ArrowLook::of(a);
        let size = lk.text.pt(textfmt::ARROW_PT);
        let lines = textfmt::label_lines(&a.label);
        let w = lines.iter().map(|l| (self.text_w)(l, size, lk.text.bold)).fold(0.0, f32::max) + 12.0;
        let size = vec2(w, size + (lines.len() - 1) as f32 * ARROW_LINE * size + 8.0) * self.z;
        Some(Rect::from_center_size(self.label_center(i, pts, size), size))
    }

    /// Welche Beziehung liegt unter dem Zeiger?
    pub fn hit_arrow(&self, pos: Pos2) -> Option<usize> {
        (0..self.map.arrows.len()).find(|&i| self.over_arrow(i, pos))
    }

    /// Liegt der Zeiger auf der Linie der Beziehung `i`?
    pub fn over_arrow(&self, i: usize, pos: Pos2) -> bool {
        self.arrow_path(i).is_some_and(|v| {
            let look = mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]);
            // eine Kurve bleibt in der Hülle ihrer Ziehpunkte
            if look.shape == mindfrei_core::look::LineShape::Curve && !Rect::from_points(v.as_flattened()).expand(7.0).contains(pos) {
                return false;
            }
            let pts = arrow_points(&v, &look, self.z);
            pts.windows(2).any(|w| dist_to_segment(pos, w[0], w[1]) < 7.0)
        })
    }
}
