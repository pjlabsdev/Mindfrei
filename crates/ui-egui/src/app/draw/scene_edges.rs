//! Äste, Griffe, Klammern und Zusammenfassungen.

use super::*;

impl Scene<'_> {
    pub(super) fn edges(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let style = self.map.style.line;
        let kind = self.layout.kind;
        // Achse der Fischgräte (Kopf rechts bzw. links)
        if matches!(kind, LayoutKind::Fishbone | LayoutKind::FishboneLeft) {
            if let Some(rp) = self.layout.get(self.layout.root) {
                let y = rp.rect.center().1;
                let spines = self.layout.placed.iter().filter(|p| p.dir == Dir::Spine);
                if kind == LayoutKind::Fishbone {
                    let min_x = spines.map(|p| p.rect.x).fold(rp.rect.x, f32::min);
                    pen.polyline(&[self.s(min_x - 30.0, y), self.s(rp.rect.x, y)], 4.0 * z.sqrt(), self.theme.root_fill, false);
                    pen.polygon(&[self.s(rp.rect.x + 2.0, y), self.s(rp.rect.x - 12.0, y - 7.0), self.s(rp.rect.x - 12.0, y + 7.0)], self.theme.root_fill);
                } else {
                    let max_x = spines.map(|p| p.rect.right()).fold(rp.rect.right(), f32::max);
                    pen.polyline(&[self.s(rp.rect.right(), y), self.s(max_x + 30.0, y)], 4.0 * z.sqrt(), self.theme.root_fill, false);
                    let r = rp.rect.right();
                    pen.polygon(&[self.s(r - 2.0, y), self.s(r + 12.0, y - 7.0), self.s(r + 12.0, y + 7.0)], self.theme.root_fill);
                }
            }
        }
        // Achsen der Anordnung (Zeitachse in Zeilen, senkrechte Zeitachse, Zeilen)
        for (i, axis) in self.layout.axes.iter().enumerate() {
            let pts: Vec<Pos2> = axis.iter().map(|&(x, y)| self.s(x, y)).collect();
            if kind.plain_axes() {
                // Gitter und Ringe: feine Linien ohne Pfeil
                pen.polyline(&pts, 1.2 * z.sqrt(), self.theme.root_fill.gamma_multiply(0.45), false);
                continue;
            }
            let main = !matches!(kind, LayoutKind::Rows);
            let col = if main { self.theme.root_fill } else { self.line_color(self.map.nodes[self.layout.root].children.get(i).copied().unwrap_or(self.layout.root)) };
            pen.polyline(&pts, if main { 3.0 } else { 2.0 } * z.sqrt(), col, false);
            if main && kind != LayoutKind::Rows {
                if let [.., a, b] = pts.as_slice() {
                    // Pfeilspitze am Ende der Achse
                    let d = (*b - *a).normalized() * 11.0 * z;
                    let n = egui::vec2(-d.y, d.x) * 0.6;
                    pen.polygon(&[*b + d * 0.3, *b - d + n, *b - d - n], col);
                }
            }
        }
        let brackets = kind.brackets();
        if brackets {
            self.brackets(pen);
        }
        for p in &self.layout.placed {
            let Some(par) = self.map.nodes[p.id].parent else { continue };
            let Some(pp) = self.layout.get(par) else { continue };
            // außerhalb des sichtbaren Bereichs: nicht zeichnen (die Linie liegt in der Hülle
            // beider Punkte und ihres Wegs; Gräten und Zeitachsen reichen weiter und bleiben)
            if let (Some(clip), false) = (self.clip, p.dir == Dir::Spine) {
                let mut b = crate::layout::union(p.rect, pp.rect);
                let pts = self.layout.path(p.id).into_iter().flatten().flatten().chain(self.layout.link(p.id).into_iter().flatten());
                for &(x, y) in pts {
                    b = crate::layout::union(b, crate::layout::Rect { x, y, w: 0.0, h: 0.0 });
                }
                if !clip.expand(20.0).intersects(self.r(&b)) {
                    continue;
                }
            }
            let col = self.line_color(p.id);
            let lp = crate::more::kv(self.map.nodes[p.id].prop(crate::model::P_LINE));
            let dashed = dashed_prop(&lp);
            let des = design_of(self.map).map(|(d, _)| d.edge(p.depth));
            let w = crate::more::kv_get(&lp, "width").and_then(|v| v.parse::<f32>().ok()).or(des.map(|e| e.w.max(0.5))).unwrap_or(match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            }) * z.sqrt();
            let style = des.map_or(style, mindfrei_core::edraw::line_style);
            let arrow = crate::more::kv_get(&lp, "arrow") == Some("true");
            let head = |pen: &mut dyn Pen, from: Pos2, to: Pos2| {
                if arrow && (to - from).length() > 0.5 {
                    let d = (to - from).normalized() * (7.0 + w) * z.sqrt();
                    let nrm = egui::vec2(-d.y, d.x) * 0.55;
                    pen.polygon(&[to, to - d + nrm, to - d - nrm], col);
                }
            };
            if let Some(pts) = self.layout.link(p.id) {
                let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.s(x, y)).collect();
                pen.polyline(&pts, w.min(3.0 * z.sqrt()), col, dashed);
                if let [.., a, b] = pts.as_slice() {
                    head(pen, *a, *b);
                }
                continue;
            }
            if brackets && matches!(p.dir, Dir::Right | Dir::Left) {
                continue;
            }
            if p.dir == Dir::Spine {
                match kind {
                    LayoutKind::Fishbone | LayoutKind::FishboneLeft => {
                        // Gräte schräg von der Achse zum Hauptast
                        let y = pp.rect.center().1;
                        let below = p.rect.center().1 > y;
                        let ex = if kind == LayoutKind::Fishbone { p.rect.right() - 10.0 } else { p.rect.x + 10.0 };
                        let end = if below { (ex, p.rect.y) } else { (ex, p.rect.bottom()) };
                        let start = (if kind == LayoutKind::Fishbone { end.0 + 34.0 } else { end.0 - 34.0 }, y);
                        pen.polyline(&[self.s(start.0, start.1), self.s(end.0, end.1)], w, col, false);
                    }
                    LayoutKind::Timeline | LayoutKind::TimelineBelow => {
                        // Zeitachse: waagrechte Linie; Pfeil am Ende
                        let a = (pp.rect.right(), pp.rect.center().1);
                        let b = (p.rect.x, p.rect.center().1);
                        let prev = self.layout.placed.iter().filter(|q| q.dir == Dir::Spine && q.rect.x < p.rect.x).map(|q| q.rect.right()).fold(a.0, f32::max);
                        pen.polyline(&[self.s(prev, a.1), self.s(b.0, b.1)], 3.0 * z.sqrt(), self.theme.root_fill, false);
                    }
                    LayoutKind::TimelineLeft => {
                        // Zeitachse nach links: Linie vom nächsten Punkt rechts davon
                        let a = (pp.rect.x, pp.rect.center().1);
                        let next = self.layout.placed.iter().filter(|q| q.dir == Dir::Spine && q.rect.x > p.rect.x).map(|q| q.rect.x).fold(a.0, f32::min);
                        pen.polyline(&[self.s(next, a.1), self.s(p.rect.right(), p.rect.center().1)], 3.0 * z.sqrt(), self.theme.root_fill, false);
                    }
                    // sonst trägt eine Achse den Punkt
                    _ => {}
                }
                continue;
            }
            let bent = self.map.nodes[p.id].bend.is_some();
            let path: Option<Vec<[Pos2; 4]>> = self.layout.path(p.id).map(|v| v.iter().map(|c| c.map(|(x, y)| self.s(x, y))).collect());
            let curve = self.layout.curve(p.id);
            let Some((a, b)) = edge_points(pp, p, self.map.style.shape) else { continue };
            let (a, b) = (self.s(a.0, a.1), self.s(b.0, b.1));
            let curve = curve.map(|c| c.map(|(x, y)| self.s(x, y)));
            match p.dir {
                Dir::List | Dir::ListUp => {
                    pen.polyline(&[a, pos2(a.x, b.y), b], w.min(2.0 * z.sqrt()), col, dashed);
                    head(pen, pos2(a.x, b.y), b);
                }
                _ => {
                    let vertical = matches!(p.dir, Dir::Down | Dir::Up);
                    let curve = curve.unwrap_or_else(|| {
                        if vertical {
                            let my = (a.y + b.y) / 2.0;
                            [a, pos2(a.x, my), pos2(b.x, my), b]
                        } else {
                            let mx = (a.x + b.x) / 2.0;
                            [a, pos2(mx, a.y), pos2(mx, b.y), b]
                        }
                    });
                    // Linienführung der Designvorlage (wie EdrawMind), solange kein Umweg nötig ist
                    if let Some(e) = des.filter(|e| !e.taper && !bent && path.as_ref().is_none_or(|v| v.len() < 2)) {
                        use mindfrei_core::edraw::Conn;
                        let pts: Option<Vec<Pos2>> = match mindfrei_core::edraw::conn(e) {
                            Conn::Straight => Some(vec![a, b]),
                            Conn::Angled => Some(if vertical {
                                vec![a, pos2(b.x, a.y + (b.y - a.y) * 0.7), b]
                            } else {
                                vec![a, pos2(a.x + (b.x - a.x) * 0.7, b.y), b]
                            }),
                            Conn::Round => Some(round_elbow(a, b, vertical, 24.0 * z)),
                            Conn::Elbow | Conn::Curve => None,
                        };
                        if let Some(pts) = pts {
                            pen.polyline(&pts, w, col, dashed);
                            head(pen, pts[pts.len() - 2], b);
                            continue;
                        }
                    }
                    match style {
                        // von Hand gebogene Äste sind immer Kurven
                        // Gerade bzw. Winkel, solange kein Umweg nötig ist
                        LineStyle::Straight if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            pen.polyline(&[a, b], w, col, dashed);
                            head(pen, a, b);
                        }
                        LineStyle::Elbow if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            // Knick dort, wo die ausweichende Kurve wendet
                            let pts = if vertical {
                                let my = (curve[1].y + curve[2].y) / 2.0;
                                vec![a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = (curve[1].x + curve[2].x) / 2.0;
                                let mx = if (mx - (a.x + b.x) / 2.0).abs() < 0.5 { a.x + (b.x - a.x) * 0.4 } else { mx };
                                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            pen.polyline(&pts, w, col, dashed);
                            head(pen, pts[2], b);
                        }
                        LineStyle::RoundElbow if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            let pts = if vertical {
                                let my = (a.y + b.y) / 2.0;
                                vec![a, pos2(a.x, my), pos2(b.x, my), b]
                            } else {
                                let mx = a.x + (b.x - a.x) * 0.4;
                                vec![a, pos2(mx, a.y), pos2(mx, b.y), b]
                            };
                            let pts = round_corners(&pts, 10.0 * z);
                            pen.polyline(&pts, w, col, dashed);
                            if let Some(&q) = pts.get(pts.len().saturating_sub(2)) {
                                head(pen, q, b);
                            }
                        }
                        LineStyle::Arc if !bent && path.as_ref().is_none_or(|v| v.len() < 2) => {
                            let k = if vertical { pos2(b.x, a.y) } else { pos2(a.x, b.y) };
                            let c = [a, a + (k - a) * 0.85, b + (k - b) * 0.85, b];
                            pen.bezier(c, w, col, dashed);
                            head(pen, c[2], b);
                        }
                        _ => {
                            let path = path.filter(|v| v.len() > 1).unwrap_or_else(|| vec![curve]);
                            if let Some(last) = path.last() {
                                head(pen, last[2], last[3]);
                            }
                            if style == LineStyle::Taper && p.depth <= 2 && !dashed {
                                let sample: Vec<Pos2> = path.iter().enumerate().flat_map(|(k, c)| bezier_points(*c, 18).into_iter().skip(usize::from(k > 0))).collect();
                                for k in 0..sample.len() - 1 {
                                    let f = 1.0 - k as f32 / sample.len() as f32;
                                    // Designs von EdrawMind beginnen deutlich breiter
                                    let grow = if des.is_some() { 3.2 } else { 1.6 };
                                    pen.polyline(&[sample[k], sample[k + 1]], (w * (0.45 + grow * f)).max(1.0), col, false);
                                }
                            } else {
                                for c in path {
                                    pen.bezier(c, w, col, dashed);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Ziehpunkte zum Biegen: an der Linie des ausgewählten Punkts bzw. der ausgewählten Beziehung.
    pub fn handle_curve(&self) -> Option<(BendTarget, [Pos2; 4])> {
        if let Some(i) = self.sel_arrow {
            return self.arrow_curve(i).map(|c| (BendTarget::Arrow(i), c));
        }
        let id = self.selected?;
        if !self.multi.is_empty() {
            return None;
        }
        let p = self.layout.get(id)?;
        if !matches!(p.dir, Dir::Right | Dir::Left | Dir::Down | Dir::Up) || (self.layout.kind.brackets() && matches!(p.dir, Dir::Right | Dir::Left)) {
            return None;
        }
        let c = self.layout.curve(id)?;
        Some((BendTarget::Node(id), c.map(|(x, y)| self.s(x, y))))
    }

    /// Linienzug der ausgewählten Beziehung auf dem Bildschirm.
    pub fn sel_arrow_points(&self) -> Option<Vec<Pos2>> {
        let i = self.sel_arrow?;
        let path = self.arrow_path(i)?;
        Some(arrow_points(&path, &mindfrei_core::look::ArrowLook::of(self.map.arrows.get(i)?), self.z))
    }

    /// Griffe der ausgewählten Beziehung (Bildschirm): Anfang und Ende zum Umhängen, Beschriftung
    /// zum Verschieben entlang der Linie, bei gewinkelter Form das Mittelstück.
    pub fn arrow_parts(&self) -> Vec<(ArrowPart, Pos2)> {
        let (Some(i), Some(pts)) = (self.sel_arrow, self.sel_arrow_points()) else { return Vec::new() };
        let (Some(&first), Some(&end)) = (pts.first(), pts.last()) else { return Vec::new() };
        let lk = mindfrei_core::look::ArrowLook::of(&self.map.arrows[i]);
        let mut out = vec![(ArrowPart::From, first), (ArrowPart::To, end)];
        if !self.map.arrows[i].label.is_empty() {
            out.push((ArrowPart::Label, polyline_at(&pts, lk.label_at)));
        }
        if lk.shape == mindfrei_core::look::LineShape::Elbow && pts.len() == 4 {
            out.push((ArrowPart::Mid, pos2(pts[1].x, (pts[1].y + pts[2].y) / 2.0)));
        }
        out
    }

    pub(super) fn bend_handles(&self, pen: &mut dyn Pen) {
        for (part, p) in self.arrow_parts() {
            let col = self.theme.select;
            match part {
                ArrowPart::From | ArrowPart::To => pen.rect(Rect::from_center_size(p, vec2(9.0, 9.0)), 1.5, self.theme.background, Some((1.8, col))),
                ArrowPart::Label => pen.circle(p + vec2(0.0, -14.0 * self.z), 3.5, col, None),
                ArrowPart::Mid => pen.rect(Rect::from_center_size(p, vec2(7.0, 14.0)), 3.0, self.theme.background, Some((1.8, col))),
            }
        }
        if self.sel_arrow.is_some_and(|i| self.map.arrows.get(i).is_some_and(|a| mindfrei_core::look::ArrowLook::of(a).shape != mindfrei_core::look::LineShape::Curve)) {
            return;
        }
        let Some((_, c)) = self.handle_curve() else { return };
        let col = self.theme.select;
        for (end, h) in [(c[0], c[1]), (c[3], c[2])] {
            pen.polyline(&[end, h], 1.0, col.gamma_multiply(0.6), true);
            pen.circle(h, 5.0, self.theme.background, Some((1.8, col)));
        }
    }

    /// Klammerdiagramm: eine geschweifte Klammer je Elternpunkt und Seite statt einzelner Linien.
    pub(super) fn brackets(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for pp in &self.layout.placed {
            let n = &self.map.nodes[pp.id];
            if n.folded {
                continue;
            }
            for side in [Dir::Right, Dir::Left] {
                let kids: Vec<&Placed> = n.children.iter().filter_map(|&c| self.layout.get(c)).filter(|c| c.dir == side && self.layout.link(c.id).is_none()).collect();
                let Some(first) = kids.first() else { continue };
                let col = self.line_color(first.id);
                let w = if pp.depth == 0 { 2.6 } else { 1.6 } * z.sqrt();
                let k = if side == Dir::Right { 1.0 } else { -1.0 };
                let px = if side == Dir::Right { pp.rect.right() } else { pp.rect.x };
                let near = |c: &Placed| if side == Dir::Right { c.rect.x } else { c.rect.right() };
                let cx = kids.iter().map(|c| near(c)).fold(if side == Dir::Right { f32::MAX } else { f32::MIN }, |a, b| if side == Dir::Right { a.min(b) } else { a.max(b) });
                let at = px + (cx - px) * 0.45;
                let py = pp.rect.center().1;
                let y0 = kids.iter().map(|c| c.rect.center().1).fold(f32::MAX, f32::min);
                let y1 = kids.iter().map(|c| c.rect.center().1).fold(f32::MIN, f32::max);
                if y1 - y0 < 16.0 {
                    let c = kids[0];
                    pen.polyline(&[self.s(px, py), self.s(near(c), c.rect.center().1)], w, col, false);
                    continue;
                }
                let mid = py.clamp(y0 + 8.0, y1 - 8.0);
                let r = 6.0 * k;
                let pts = [
                    self.s(at + r, y0),
                    self.s(at, y0 + 6.0),
                    self.s(at, mid - 6.0),
                    self.s(at - r, mid),
                    self.s(at, mid + 6.0),
                    self.s(at, y1 - 6.0),
                    self.s(at + r, y1),
                ];
                pen.polyline(&pts, w, col, false);
                pen.polyline(&[self.s(px, py), self.s(at - r, mid)], w, col, false);
            }
        }
    }

    pub(super) fn summaries(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for sm in &self.layout.summaries {
            let des = design_of(self.map).map(|(d, _)| d);
            let col = des.and_then(|d| design_paint(self.map, sm.id, d.sum_line.line)).unwrap_or_else(|| self.line_color(sm.id));
            let (s0, s1) = sm.span;
            let mid = (s0 + s1) / 2.0;
            let w = des.map_or(1.6, |d| d.sum_line.lw.clamp(1.0, 4.0)) * z.sqrt();
            let horizontal = matches!(sm.dir, Dir::Right | Dir::Left);
            let k = if matches!(sm.dir, Dir::Left | Dir::Up) { -1.0 } else { 1.0 };
            let at = sm.at;
            let pts: Vec<Pos2> = if horizontal {
                vec![
                    self.s(at, s0),
                    self.s(at + 6.0 * k, s0 + 4.0),
                    self.s(at + 6.0 * k, mid - 6.0),
                    self.s(at + 12.0 * k, mid),
                    self.s(at + 6.0 * k, mid + 6.0),
                    self.s(at + 6.0 * k, s1 - 4.0),
                    self.s(at, s1),
                ]
            } else {
                vec![
                    self.s(s0, at),
                    self.s(s0 + 4.0, at + 6.0 * k),
                    self.s(mid - 6.0, at + 6.0 * k),
                    self.s(mid, at + 12.0 * k),
                    self.s(mid + 6.0, at + 6.0 * k),
                    self.s(s1 - 4.0, at + 6.0 * k),
                    self.s(s1, at),
                ]
            };
            pen.polyline(&pts, w, col, false);
            let r = self.r(&sm.label);
            // Thema der Zusammenfassung nach dem Design
            let tcol = match des {
                Some(d) => {
                    let lk = d.sum_topic;
                    let fill = design_paint(self.map, sm.id, lk.fill);
                    let line = design_paint(self.map, sm.id, lk.line).filter(|_| lk.lw > 0.0);
                    let radius = match lk.shape {
                        11 => r.height() / 2.0,
                        2 | 5 | 6 => 0.0,
                        _ => (lk.round * z).min(r.height() / 2.0),
                    };
                    match lk.shape {
                        5 => {
                            if let Some(f) = fill {
                                pen.rect(r, 2.0 * z, f, None);
                            }
                            if let Some(c) = line.or(fill) {
                                pen.polyline(&[r.left_bottom(), r.right_bottom()], lk.lw.max(1.0) * z.sqrt(), c, false);
                            }
                        }
                        6 => {
                            if let Some(f) = fill {
                                pen.rect(r, radius, f, None);
                            }
                        }
                        _ => pen.rect(r, radius, fill.unwrap_or(Color32::TRANSPARENT), line.map(|c| (lk.lw.min(3.0) * z.sqrt(), c))),
                    }
                    design_paint(self.map, sm.id, lk.text).map(|c| c.to_opaque()).unwrap_or_else(|| fill.map_or(self.theme.text, on))
                }
                None => {
                    pen.rect(r, 6.0 * z, self.theme.background, Some((1.4 * z.sqrt(), col)));
                    self.theme.text
                }
            };
            let text = self.map.nodes[sm.id].summary.clone().unwrap_or_default();
            let mut y = r.top() + 5.0 * z;
            for l in text.lines() {
                pen.text(pos2(r.center().x, y), Align2::CENTER_TOP, l, 13.0 * z, true, tcol);
                y += 18.0 * z;
            }
        }
    }

    pub(super) fn node(&self, pen: &mut dyn Pen, p: &Placed) {
        with_node_font(self.map, p.id, || self.node_inner(pen, p))
    }
}
