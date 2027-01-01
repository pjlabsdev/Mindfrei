//! Äste, Klammern und Zusammenfassungen.

use super::*;
use crate::app::views::contrast;
use mindfrei_core::textfmt;

/// Geschweifte Klammer von `a` bis `b` mit der Spitze bei `mid`: Punkte (Lage entlang der
/// Klammer, Ausschlag −1 an den Enden bis 1 an der Spitze). `r` ist die Länge der Rundungen.
pub(crate) fn brace(a: f32, b: f32, mid: f32, r: f32) -> impl Iterator<Item = (f32, f32)> {
    let r = r.min((mid - a).max(0.0) / 2.0).min((b - mid).max(0.0) / 2.0);
    // Viertelbögen: an den Enden und an der Spitze quer zur Klammer, dazwischen entlang
    let bow = move |from: f32, dir: f32, base: f32| {
        (0..=6).map(move |i| {
            let t = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
            (from + dir * r * (1.0 - t.cos()), base * (1.0 - t.sin()))
        })
    };
    let back = move |to: f32, dir: f32, base: f32| {
        (0..=6).rev().map(move |i| {
            let t = i as f32 / 6.0 * std::f32::consts::FRAC_PI_2;
            (to + dir * r * (1.0 - t.cos()), base * (1.0 - t.sin()))
        })
    };
    bow(a, 1.0, -1.0).chain(back(mid, -1.0, 1.0)).chain(bow(mid, 1.0, 1.0)).chain(back(b, -1.0, -1.0))
}

/// Stärke einer geführten Linie: gemeinsamer Stamm und das eigene Stück zum Punkt
#[derive(Clone, Copy)]
struct Width {
    trunk: f32,
    own: f32,
}

impl Scene<'_> {
    pub(super) fn edges(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let style = self.map.style.line;
        let kind = self.layout.kind;
        // Zeilen: eine Achse je Hauptast mit sichtbaren Unterpunkten
        let shown = |id: &NodeId| self.layout.get(*id).is_some() && self.map.nodes[*id].children.iter().any(|&c| self.layout.get(c).is_some());
        let lines: Vec<NodeId> = if kind == LayoutKind::Rows { self.map.nodes[self.layout.root].children.iter().copied().filter(|c| self.map.nodes[*c].free.is_none()).filter(shown).collect() } else { Vec::new() };
        // Achsen der Anordnung (Zeitachsen, Zeilen, Rückgrat der Fischgräte)
        pen.fade(1.0);
        for (i, axis) in self.layout.axes.iter().enumerate().filter(|_| !matches!(self.show.part, Part::Just(_))) {
            let pts: Vec<Pos2> = axis.iter().map(|&(x, y)| self.s(x, y)).collect();
            if kind.fishbone() {
                self.fish_spine(pen, &pts);
                continue;
            }
            let main = !matches!(kind, LayoutKind::Rows);
            let col = if main { self.trunk() } else { self.line_color(lines.get(i).copied().unwrap_or(self.layout.root)) };
            // Kehren der Zeitachse in Zeilen laufen im Bogen
            pen.polyline(&round_corners(&pts, 22.0 * z), if main { 3.0 } else { 2.0 } * z.sqrt(), col, false);
            if main {
                if let [.., a, b] = pts.as_slice() {
                    // Pfeilspitze am Ende der Achse
                    let d = (*b - *a).normalized() * 11.0 * z;
                    let n = egui::vec2(-d.y, d.x) * 0.6;
                    pen.polygon(&[*b + d * 0.3, *b - d + n, *b - d - n], col);
                }
            }
        }
        pen.fade(1.0);
        let brackets = kind.brackets();
        if brackets {
            self.brackets(pen);
        }
        for p in self.layout.placed.iter().filter(|p| self.show.part.has(p.id)) {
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
            pen.fade(self.show.seen(p.id));
            let col = self.line_color(p.id);
            let lp = crate::more::kv(self.map.nodes[p.id].prop(crate::model::P_LINE));
            let dashed = dashed_prop(&lp);
            let mut dash_pen = super::node_effects::dash_pen(&mut *pen, &lp);
            let pen: &mut dyn Pen = &mut dash_pen;
            let des = design_of(self.map).map(|(d, _)| d.edge(p.depth));
            let own_w = crate::more::kv_get(&lp, "width").and_then(|v| v.parse::<f32>().ok()).map(|w| w * z.sqrt());
            let usual = des.map(|e| e.w.max(0.5)).unwrap_or(match p.depth {
                1 => 4.0,
                2 => 2.2,
                _ => 1.4,
            }) * z.sqrt();
            let w = own_w.unwrap_or(usual);
            // geführte Linien sind schmaler; der gemeinsame Stamm bleibt es auch bei eigener Stärke
            let thin = |most: f32| Width { trunk: usual.min(most * z.sqrt()), own: own_w.unwrap_or(usual.min(most * z.sqrt())) };
            // geführte Linien (Listen, Stämme) sehen in jedem Design gleich aus
            let own = if des.is_some() { LineStyle::Curve } else { style };
            let style = des.map_or(style, mindfrei_core::edraw::line_style);
            let arrow = crate::more::kv_get(&lp, "arrow") == Some("true");
            let head = |pen: &mut dyn Pen, from: Pos2, to: Pos2| {
                if arrow && (to - from).length() > 0.5 {
                    let d = (to - from).normalized() * (7.0 + w) * z.sqrt();
                    let nrm = egui::vec2(-d.y, d.x) * 0.55;
                    pen.polygon(&[to, to - d + nrm, to - d - nrm], col);
                }
            };
            // eigene Designs zeichnen ihre Linien selbst (gestrichelte bleiben einfache Linien)
            let motif = self.motif().filter(|_| !dashed);
            if let Some(pts) = self.layout.link(p.id) {
                let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.s(x, y)).collect();
                if let Some(m) = motif {
                    self.motif_line(pen, m, &pts, w, col, p);
                    if let [.., a, b] = pts.as_slice() {
                        head(pen, *a, *b);
                    }
                    continue;
                }
                self.stem(pen, p, &pts, own, if kind.fishbone() { 6.0 } else { 12.0 }, thin(3.0), col, dashed);
                if let [.., a, b] = pts.as_slice() {
                    head(pen, *a, *b);
                }
                continue;
            }
            if brackets && matches!(p.dir, Dir::Right | Dir::Left) {
                continue;
            }
            if p.dir == Dir::Spine {
                // trägt eine Achse, eine Zelle oder ein Ringabschnitt
                continue;
            }
            let bent = self.map.nodes[p.id].bend.is_some();
            let path: Option<Vec<[Pos2; 4]>> = self.layout.path(p.id).map(|v| v.iter().map(|c| c.map(|(x, y)| self.s(x, y))).collect());
            let curve = self.layout.curve(p.id);
            let Some((a, b)) = edge_points(pp, p, &self.map.style) else { continue };
            let (a, b) = (self.s(a.0, a.1), self.s(b.0, b.1));
            let curve = curve.map(|c| c.map(|(x, y)| self.s(x, y)));
            match p.dir {
                Dir::List | Dir::ListUp if motif.is_some() => {
                    if let Some(m) = motif {
                        self.motif_line(pen, m, &[a, pos2(a.x, b.y), b], w, col, p);
                    }
                    head(pen, pos2(a.x, b.y), b);
                }
                Dir::List | Dir::ListUp => {
                    self.stem(pen, p, &[a, pos2(a.x, b.y), b], own, 7.0, thin(2.0), col, dashed);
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
                    if let Some(m) = motif {
                        let detour = bent || path.as_ref().is_some_and(|v| v.len() > 1);
                        let path = path.filter(|v| v.len() > 1).unwrap_or_else(|| vec![curve]);
                        let pts = self.motif_points(m, a, b, &path, vertical, detour);
                        self.motif_line(pen, m, &pts, w, col, p);
                        if let [.., a, b] = pts.as_slice() {
                            head(pen, *a, *b);
                        }
                        continue;
                    }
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

    /// Farbe für Stamm, Achse und Rückgrat: die der Mitte. Hebt sie sich kaum vom Grund ab
    /// (dunkle Mitte auf dunklem Design), die Schriftfarbe.
    fn trunk(&self) -> Color32 {
        let t = self.theme;
        if contrast(t.root_fill, t.background) < 1.8 { t.text } else { t.root_fill }
    }

    /// Winkel mit runden Ecken vom Elternpunkt zu `p`. Den Stamm teilen sich alle Hauptäste:
    /// er trägt die Farbe der Mitte, erst das letzte Stück die des Asts.
    /// Die Linienform der Map zeigt sich in den Ecken, siehe `stems.rs`.
    #[allow(clippy::too_many_arguments)]
    fn stem(&self, pen: &mut dyn Pen, p: &Placed, pts: &[Pos2], style: LineStyle, radius: f32, w: Width, col: Color32, dashed: bool) {
        let (round, last) = super::stems::corners(pts, style, radius * self.z);
        let shared = self.map.nodes[p.id].parent == Some(self.layout.root) && pts.len() > 2 && !self.layout.kind.fishbone();
        if style == LineStyle::Taper && !dashed && pts.len() > 2 {
            let from = if shared { (w.trunk, self.trunk()) } else { (w.own, col) };
            super::stems::tapered(pen, &round, last, from, (w.own, col), 16.0 * self.z);
            return;
        }
        if !shared || dashed {
            pen.polyline(&round, w.own, col, dashed);
            return;
        }
        pen.polyline(&round, w.trunk, self.trunk(), false);
        pen.polyline(&round[last..], w.own, col, false);
    }

    /// Rückgrat der Fischgräte: wird zum Kopf hin kräftiger, mit Spitze am Kopf und Flosse am Schwanz.
    fn fish_spine(&self, pen: &mut dyn Pen, pts: &[Pos2]) {
        let (Some(&tail), Some(&head)) = (pts.first(), pts.last()) else { return };
        if (head - tail).length() < 1.0 {
            return;
        }
        let z = self.z;
        let col = self.trunk();
        let d = (head - tail).normalized();
        let n = egui::vec2(-d.y, d.x);
        let neck = head - d * 14.0 * z;
        pen.polygon(&[tail + n * 1.2 * z, neck + n * 3.0 * z, neck - n * 3.0 * z, tail - n * 1.2 * z], col);
        pen.polygon(&[head + d * 2.0 * z, neck + n * 9.0 * z, neck - n * 9.0 * z], col);
        for s in [1.0, -1.0] {
            // zwei Lappen der Schwanzflosse
            pen.polygon(&[tail + d * 16.0 * z, tail - d * 16.0 * z + n * s * 20.0 * z, tail - d * 6.0 * z], col);
        }
    }

    /// Klammerdiagramm: eine geschweifte Klammer je Elternpunkt und Seite statt einzelner Linien.
    pub(super) fn brackets(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for pp in self.layout.placed.iter().filter(|p| self.show.part.has(p.id)) {
            let n = &self.map.nodes[pp.id];
            if n.folded {
                continue;
            }
            for side in [Dir::Right, Dir::Left] {
                let kids: Vec<&Placed> = n.children.iter().filter_map(|&c| self.layout.get(c)).filter(|c| c.dir == side && self.layout.link(c.id).is_none()).collect();
                let Some(first) = kids.first() else { continue };
                pen.fade(kids.iter().map(|c| self.show.seen(c.id)).fold(0.0, f32::max));
                // die Klammer der Mitte gehört allen Hauptästen
                let col = if pp.depth == 0 && kids.len() > 1 { self.trunk() } else { self.line_color(first.id) };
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
                let r = 8.0 * k;
                pen.polyline(&brace(y0, y1, mid, 8.0).map(|(y, x)| self.s(at - x * r, y)).collect::<Vec<_>>(), w, col, false);
                pen.polyline(&[self.s(px, py), self.s(at - r, mid)], w, col, false);
            }
        }
    }

    pub(super) fn summaries(&self, pen: &mut dyn Pen) {
        let z = self.z;
        for sm in self.layout.summaries.iter().filter(|s| self.show.part.has(s.id)) {
            pen.fade(self.show.seen(sm.id));
            let des = design_of(self.map).map(|(d, _)| d);
            let col = des.and_then(|d| design_paint(self.map, sm.id, d.sum_line.line)).unwrap_or_else(|| self.line_color(sm.id));
            let (s0, s1) = sm.span;
            let mid = (s0 + s1) / 2.0;
            let w = des.map_or(1.6, |d| d.sum_line.lw.clamp(1.0, 4.0)) * z.sqrt();
            let horizontal = matches!(sm.dir, Dir::Right | Dir::Left);
            let k = if matches!(sm.dir, Dir::Left | Dir::Up) { -1.0 } else { 1.0 };
            let at = sm.at;
            let pts: Vec<Pos2> = brace(s0, s1, mid, 6.0)
                .map(|(along, out)| (along, at + (6.0 + 6.0 * out) * k))
                .map(|(along, out)| if horizontal { self.s(out, along) } else { self.s(along, out) })
                .collect();
            pen.polyline(&pts, w, col, false);
            let r = self.r(&sm.label);
            // Thema der Zusammenfassung nach dem Design
            let tcol = match des {
                Some(d) => {
                    let lk = d.sum_topic;
                    let fill = design_paint(self.map, sm.id, lk.fill);
                    let line = design_paint(self.map, sm.id, lk.line).filter(|_| lk.lw > 0.0);
                    let radius = match lk.shape {
                        11 => super::node_shape::capsule_radius(r, 2, z),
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
            let f = textfmt::summary(&self.map.nodes[sm.id]);
            let size = f.pt(textfmt::SUMMARY_PT);
            let mut y = r.top() + 5.0 * z;
            for l in textfmt::label_lines(&text) {
                self.label_text(pen, pos2(r.center().x, y), Align2::CENTER_TOP, &l, size, f, tcol);
                y += crate::layout::SUMMARY_LINE * z * size / textfmt::SUMMARY_PT;
            }
        }
    }

    pub(super) fn node(&self, pen: &mut dyn Pen, p: &Placed) {
        #[cfg(not(target_arch = "wasm32"))]
        pen.raw(&crate::app::pdf_tags::node(self.map, p.id, self.r(&p.rect), false));
        with_node_font(self.map, p.id, || self.node_inner(pen, p));
        #[cfg(not(target_arch = "wasm32"))]
        pen.raw(&crate::app::pdf_tags::end());
    }
}
