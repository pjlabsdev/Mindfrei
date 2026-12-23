//! Die Szene: Hintergrund, Rahmen, Reihenfolge des Zeichnens und Griffe zum Biegen.

use super::*;

// ---------- Szene ----------

pub struct Scene<'a> {
    pub map: &'a Map,
    pub layout: &'a Layout,
    pub theme: &'a Theme,
    /// Umbrochene Zeilen des angezeigten Texts
    pub lines: &'a dyn Fn(NodeId) -> Vec<String>,
    pub text_w: &'a dyn Fn(&str, f32, bool) -> f32,
    pub z: f32,
    pub origin: Pos2,
    pub selected: Option<NodeId>,
    /// weitere markierte Punkte (Mehrfachauswahl)
    pub multi: &'a HashSet<NodeId>,
    pub images: &'a dyn Images,
    /// nur Punkte in diesem Bereich zeichnen (Bildschirm)
    pub clip: Option<Rect>,
    pub hits: &'a HashSet<NodeId>,
    pub sel_arrow: Option<usize>,
    pub hover: Option<Pos2>,
    /// Bedienelemente (Auswahl, Einklappknöpfe) zeichnen – nicht beim Export
    pub ui: bool,
}

impl Scene<'_> {
    pub fn s(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.z
    }
    pub fn r(&self, r: &layout::Rect) -> Rect {
        Rect::from_min_size(self.s(r.x, r.y), vec2(r.w, r.h) * self.z)
    }
    pub(super) fn line_color(&self, id: NodeId) -> Color32 {
        if let Some((d, _)) = design_in(self.map, self.theme.dark) {
            return design_paint(self.map, id, d.edge(self.map.depth(id)).col).unwrap_or(Color32::TRANSPARENT);
        }
        if self.map.style.colored_lines {
            branch_color(self.map, self.theme, id)
        } else {
            mix(self.theme.muted, self.theme.background, 0.35)
        }
    }

    pub fn draw(&self, pen: &mut dyn Pen) {
        if self.ui {
            ICON_HITS.with(|h| h.borrow_mut().clear());
            TABLE_HITS.with(|h| h.borrow_mut().clear());
        }
        if self.map.style.hand_drawn {
            let fill = self.map.style.sketch_fill.as_deref().filter(|f| *f != "solid");
            let ink = (fill.is_some() && !self.theme.dark).then_some(self.theme.text);
            let mut sk = SketchPen { inner: pen, fill, bg: self.theme.background, ink };
            self.draw_all(&mut sk);
        } else {
            self.draw_all(pen);
        }
    }

    /// Hintergrundbild und -muster der Map.
    pub(super) fn backdrop(&self, pen: &mut dyn Pen) {
        let z = self.z;
        let area = self.clip.unwrap_or_else(|| self.r(&self.layout.bounds).expand(60.0 * z));
        if let Some(key) = self.map.nodes[self.map.root].prop(crate::model::P_BG_IMAGE) {
            // Bild deckt die Fläche, Seitenverhältnis bleibt
            if let Some((iw, ih)) = self.images.size(key).filter(|s| s.0 > 0.0 && s.1 > 0.0) {
                let s = (area.width() / iw).max(area.height() / ih);
                pen.image(Rect::from_center_size(area.center(), vec2(iw, ih) * s), key);
            }
        }
        if let Some(to) = self.map.style.gradient.as_deref().and_then(parse_hex) {
            // Verlauf von oben (Hintergrund) nach unten (gewählte Farbe), in Bändern
            let from = self.map.style.background.as_deref().and_then(parse_hex).unwrap_or(self.theme.background);
            let to = mindfrei_core::edraw::mode::end_color(to, self.theme.dark);
            let n = 48;
            for k in 0..n {
                let t = k as f32 / (n - 1) as f32;
                let y0 = area.top() + area.height() * k as f32 / n as f32;
                let band = Rect::from_min_max(pos2(area.left(), y0), pos2(area.right(), y0 + area.height() / n as f32 + 1.0));
                pen.rect(band, 0.0, mix(from, to, t), None);
            }
        }
        let Some(tex) = self.map.style.texture.as_deref() else { return };
        if tex == "design" {
            // Hintergrund des Designs; ohne Hintergrund („Keine Farbe“) und auf einem Bild bleibt er weg
            let free = self.map.nodes[self.map.root].prop(crate::model::P_BG_IMAGE).is_none() && !crate::theme::is_no_color(self.map.style.background.as_deref());
            if let Some(m) = self.motif().filter(|_| free) {
                let area = self.clip.or_else(|| pen.canvas()).unwrap_or(area);
                self.motif_ground(pen, m, area);
            }
            return;
        }
        let c = self.theme.text.gamma_multiply(if self.theme.dark { 0.10 } else { 0.07 });
        let step = (18.0 * z).max(10.0);
        let max_lines = 1500.0;
        let (nx, ny) = (area.width() / step, area.height() / step);
        if nx > max_lines || ny > max_lines {
            return;
        }
        // am Weltursprung verankert, damit das Muster beim Verschieben mitwandert
        let o = self.s(0.0, 0.0);
        let first = |lo: f32, o: f32| o + ((lo - o) / step).floor() * step;
        let (x0, y0) = (first(area.left(), o.x), first(area.top(), o.y));
        match tex {
            "dots" | "paper" => {
                let mut y = y0;
                let mut k = 0usize;
                while y < area.bottom() {
                    let mut x = x0;
                    while x < area.right() {
                        if tex == "dots" {
                            pen.circle(pos2(x, y), 1.1 * z.sqrt(), c, None);
                        } else if nx * ny < 40000.0 {
                            let p = wobble(pos2(x, y), k, step * 0.5);
                            pen.circle(p, 0.7 * z.sqrt(), c, None);
                        }
                        x += step;
                        k += 1;
                    }
                    y += step;
                }
            }
            _ => {
                let w = 0.8 * z.sqrt();
                if matches!(tex, "lines" | "grid" | "linen") {
                    let sy = if tex == "linen" { step / 3.0 } else { step };
                    let mut y = first(area.top(), o.y);
                    while y < area.bottom() {
                        pen.polyline(&[pos2(area.left(), y), pos2(area.right(), y)], w, if tex == "linen" { c.gamma_multiply(0.5) } else { c }, false);
                        y += sy;
                    }
                }
                if matches!(tex, "grid" | "linen") {
                    let sx = if tex == "linen" { step / 3.0 } else { step };
                    let mut x = first(area.left(), o.x);
                    while x < area.right() {
                        pen.polyline(&[pos2(x, area.top()), pos2(x, area.bottom())], w, if tex == "linen" { c.gamma_multiply(0.5) } else { c }, false);
                        x += sx;
                    }
                }
                if tex == "diagonal" {
                    let mut x = x0 - area.height();
                    while x < area.right() {
                        pen.polyline(&[pos2(x, area.bottom()), pos2(x + area.height(), area.top())], w, c, false);
                        x += step;
                    }
                }
                if matches!(tex, "waves" | "herringbone" | "triangles" | "crosses") && nx * ny < 60000.0 {
                    let mut y = y0;
                    let mut row = 0usize;
                    while y < area.bottom() {
                        let mut x = x0 - step;
                        match tex {
                            // Wellenlinien quer über die Fläche
                            "waves" => {
                                let pts: Vec<Pos2> = (0..=((area.width() + 2.0 * step) / (step / 4.0)) as usize)
                                    .map(|k| {
                                        let px = x + k as f32 * step / 4.0;
                                        pos2(px, y + ((px - o.x) / step * std::f32::consts::PI).sin() * step * 0.18)
                                    })
                                    .collect();
                                pen.polyline(&pts, w, c, false);
                            }
                            _ => {
                                while x < area.right() + step {
                                    match tex {
                                        // Fischgrät: kurze Schrägstriche, Zeile für Zeile gespiegelt
                                        "herringbone" => {
                                            let d = if row.is_multiple_of(2) { step * 0.45 } else { -step * 0.45 };
                                            pen.polyline(&[pos2(x, y + step * 0.45), pos2(x + d.abs(), y + step * 0.45 - d)], w, c, false);
                                        }
                                        "triangles" => {
                                            let off = if row.is_multiple_of(2) { 0.0 } else { step / 2.0 };
                                            let (a, b, t) = (pos2(x + off, y + step * 0.8), pos2(x + off + step * 0.5, y + step * 0.8), pos2(x + off + step * 0.25, y + step * 0.35));
                                            pen.polyline(&[a, b, t, a], w, c, false);
                                        }
                                        _ => {
                                            let m = pos2(x + step / 2.0, y + step / 2.0);
                                            let r = step * 0.14;
                                            pen.polyline(&[m - vec2(r, 0.0), m + vec2(r, 0.0)], w, c, false);
                                            pen.polyline(&[m - vec2(0.0, r), m + vec2(0.0, r)], w, c, false);
                                        }
                                    }
                                    x += step;
                                }
                            }
                        }
                        y += step;
                        row += 1;
                    }
                }
            }
        }
    }

    pub(super) fn draw_all(&self, pen: &mut dyn Pen) {
        self.backdrop(pen);
        self.watermark(pen);
        self.boundaries(pen);
        self.edges(pen);
        self.summaries(pen);
        for p in &self.layout.placed {
            if let Some(c) = self.clip {
                // Sprechblasen ragen nach oben hinaus
                let extra = if self.map.nodes[p.id].callout.is_some() { 160.0 * self.z } else { 20.0 };
                if !c.expand(extra).intersects(self.r(&p.rect)) {
                    continue;
                }
            }
            self.node(pen, p);
        }
        for p in &self.layout.placed {
            if self.map.nodes[p.id].callout.is_some() {
                self.callout(pen, p);
            }
        }
        self.arrows(pen);
        if self.ui {
            self.bend_handles(pen);
        }
    }

    /// Umrandungen: Flächen aus der Anordnung (dort von allem Fremden freigehalten).
    pub(super) fn boundaries(&self, pen: &mut dyn Pen) {
        for f in &self.layout.frames {
            let Some(own) = self.map.nodes[f.id].boundary.as_deref().map(parse_hex) else { continue };
            let r = self.r(&f.rect);
            // Umrandung nach dem Design (Füllung, Farbe, Strich wie in EdrawMind)
            let des = design_in(self.map, self.theme.dark).map(|(d, _)| d.boundary);
            let line = own.or_else(|| des.and_then(|bx| design_paint(self.map, f.id, bx.line))).unwrap_or(self.theme.branches[1]);
            let (fill, width, radius, dash) = match des {
                // EdrawMind legt die Füllung der Umrandung durchscheinend über die Fläche
                Some(bx) => (
                    if own.is_some() { Some(line.gamma_multiply(0.16)) } else { design_paint(self.map, f.id, bx.fill).map(|c| c.gamma_multiply(0.3)) },
                    bx.lw.max(1.0),
                    bx.round.max(4.0) * self.z,
                    bx.dash,
                ),
                None => (Some(line.gamma_multiply(0.16)), 1.4, 12.0 * self.z, false),
            };
            let width = width * self.z.sqrt();
            if !f.outline.is_empty() {
                let pts: Vec<Pos2> = f.outline.iter().map(|&(x, y)| self.s(x, y)).collect();
                let mut ring = round_polygon(&pts, radius);
                if let Some(c) = fill {
                    pen.polygon(&ring, c);
                }
                ring.extend(ring.first().copied());
                pen.polyline(&ring, width, line, dash);
            } else if des.is_some() {
                if let Some(c) = fill {
                    pen.rect(r, radius, c, None);
                }
                pen.polyline(&rounded_ring(r, radius), width, line, dash);
            } else {
                pen.rect(r, radius, fill.unwrap_or(Color32::TRANSPARENT), Some((width, line)));
            }
        }
    }
}

impl Scene<'_> {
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
}
