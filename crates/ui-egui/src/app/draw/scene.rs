//! Die Szene: Hintergrund, Rahmen, Reihenfolge des Zeichnens und Griffe zum Biegen.

use super::*;

// ---------- Szene ----------

/// Welche Punkte eine Szene zeichnet, während sich die Anordnung bewegt.
#[derive(Clone, Copy, Default)]
pub enum Part<'a> {
    #[default]
    All,
    /// alles außer diesen
    Without(&'a HashSet<NodeId>),
    /// nur diese mit ihren Linien, ohne Hintergrund
    Just(&'a HashSet<NodeId>),
}

impl Part<'_> {
    pub fn has(&self, id: NodeId) -> bool {
        match self {
            Part::All => true,
            Part::Without(s) => !s.contains(&id),
            Part::Just(s) => s.contains(&id),
        }
    }
    /// Beziehungen gehören zu den kommenden oder gehenden Punkten, sobald ein Ende dazugehört.
    pub fn has_arrow(&self, from: NodeId, to: NodeId) -> bool {
        match self {
            Part::Just(_) => self.has(from) || self.has(to),
            _ => self.has(from) && self.has(to),
        }
    }
}

/// Was die Szene weglässt; ohne Angabe nichts.
#[derive(Clone, Copy, Default)]
pub struct Show<'a> {
    pub part: Part<'a>,
    /// Rahmen um diesen Punkt zeichnet die Arbeitsfläche selbst (er gleitet zur neuen Auswahl)
    pub no_ring: Option<NodeId>,
    /// Hintergrund (Bild, Verlauf, Muster) ist schon gezeichnet, siehe `Scene::ground`
    pub no_ground: bool,
    /// Folie, auf der die Map steht: Das Wasserzeichen richtet sich nach ihr statt nach den Blättern
    pub slide: Option<Rect>,
    /// Blätter der Ausgabe: Das Wasserzeichen steht auf jedem, auch wenn die Arbeitsfläche keines zeigt
    pub paper: Option<&'a crate::page::Sheets>,
    /// so stehen nachverfolgte Änderungen da; ohne Angabe sind sie nicht zu sehen
    pub markup: Option<mindfrei_core::track::Markup>,
    /// Punkte, die der Filter zurücktreten lässt, und wie deutlich sie bleiben
    pub dim: Option<&'a std::collections::HashMap<NodeId, f32>>,
}

impl Show<'_> {
    /// So deutlich steht der Punkt da (1 = voll)
    pub(super) fn seen(&self, id: NodeId) -> f32 {
        self.dim.and_then(|d| d.get(&id)).copied().unwrap_or(1.0)
    }
}

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub map: &'a Map,
    pub layout: &'a Layout,
    pub theme: &'a Theme,
    /// Umbrochene Zeilen des angezeigten Texts
    pub lines: &'a dyn Fn(NodeId) -> std::rc::Rc<Vec<String>>,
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
    pub show: Show<'a>,
}

impl Scene<'_> {
    pub fn s(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.z
    }
    pub fn r(&self, r: &layout::Rect) -> Rect {
        Rect::from_min_size(self.s(r.x, r.y), vec2(r.w, r.h) * self.z)
    }
    pub(super) fn line_color(&self, id: NodeId) -> Color32 {
        if let Some((d, pal)) = design_of(self.map) {
            // ohne Linie bleibt ohne Linie, auch wenn die Linien grau sein sollen
            let paint = d.edge(self.map.depth(id)).col;
            let own = branch_raw(self.map, id).is_some();
            return match design_paint(self.map, id, paint) {
                Some(_) if !self.map.style.colored_lines => self.grey_line(),
                // eigene Astfarbe: auch in einem Design mit einfarbigen Linien
                Some(c) if own && !paint.is_accent() => branch_raw(self.map, id).and_then(parse_hex).unwrap_or(c),
                // eingeschalteter Regenbogen in einem Design mit einfarbigen Linien
                Some(_) if self.map.style.rainbow && !d.rainbow && !paint.is_accent() => d.rainbow_hue(pal, branch_index(self.map, id)),
                c => c.unwrap_or(Color32::TRANSPARENT),
            };
        }
        if self.map.style.colored_lines { branch_color(self.map, self.theme, id) } else { self.grey_line() }
    }

    /// Farbe aller Äste, wenn „Farbige Linien“ aus ist.
    fn grey_line(&self) -> Color32 {
        mix(self.theme.muted, self.theme.background, 0.35)
    }

    pub fn draw(&self, pen: &mut dyn Pen) {
        if self.ui && !matches!(self.show.part, Part::Just(_)) {
            ICON_HITS.with(|h| h.borrow_mut().clear());
            TABLE_HITS.with(|h| h.borrow_mut().clear());
            super::text_hits::clear();
        }
        self.by_hand(pen, &|pen| {
            if self.show.dim.is_some() {
                self.draw_all(&mut super::fade::FadePen { inner: pen, ground: self.theme.background, seen: 1.0 });
            } else {
                self.draw_all(pen);
            }
        });
    }

    /// Nur Hintergrundbild, Verlauf und Muster auf der Fläche `area`, von der `seen` zu sehen ist.
    /// Für alles, was zwischen Hintergrund und Map liegt: Raster, Rahmen, Schriftkopf.
    pub fn ground(&self, pen: &mut dyn Pen, area: Rect, seen: Rect) {
        self.by_hand(pen, &|pen| self.backdrop(pen, Some((area, seen))));
    }

    /// Zeichnet mit dem Stift, im handgezeichneten Stil mit wackligen Linien.
    fn by_hand(&self, pen: &mut dyn Pen, draw: &dyn Fn(&mut dyn Pen)) {
        if self.map.style.hand_drawn {
            let fill = self.map.style.sketch_fill.as_deref().filter(|f| *f != "solid");
            let ink = (fill.is_some() && !self.theme.dark).then_some(self.theme.text);
            let mut sk = SketchPen { inner: pen, fill, bg: self.theme.background, ink };
            draw(&mut sk);
        } else {
            draw(pen);
        }
    }

    /// Hintergrundbild und -muster der Map auf `on` (Fläche und der sichtbare Teil davon), sonst
    /// um die Map herum.
    pub fn backdrop(&self, pen: &mut dyn Pen, on: Option<(Rect, Rect)>) {
        let z = self.z;
        let area = on.map(|o| o.0).or(self.clip).unwrap_or_else(|| self.r(&self.layout.bounds).expand(60.0 * z));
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
                let area = on.map(|o| o.0).or(self.clip).or_else(|| pen.canvas()).unwrap_or(area);
                self.motif_backdrop(pen, m, area);
            }
            return;
        }
        // Muster nur dort, wo sie zu sehen sind
        let area = on.map_or(area, |o| o.1);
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
        #[cfg(not(target_arch = "wasm32"))]
        crate::app::pdf_tags::page(self.map);
        if !matches!(self.show.part, Part::Just(_)) {
            if !self.show.no_ground {
                self.backdrop(pen, None);
            }
            self.watermark(pen);
        }
        self.panels(pen);
        self.boundaries(pen);
        // Beziehungen im Hintergrund: Äste, Themen und Text liegen darüber
        self.arrows(pen, true);
        self.edges(pen);
        self.summaries(pen);
        let part = self.show.part;
        for p in self.layout.placed.iter().filter(|p| part.has(p.id)) {
            if let Some(c) = self.clip {
                // Sprechblasen ragen nach oben hinaus
                let extra = if self.map.nodes[p.id].callout.is_some() { 160.0 * self.z } else { 20.0 };
                if !c.expand(extra).intersects(self.r(&p.rect)) {
                    continue;
                }
            }
            pen.fade(self.show.seen(p.id));
            self.node(pen, p);
        }
        for p in self.layout.placed.iter().filter(|p| part.has(p.id)) {
            if self.map.nodes[p.id].callout.is_some() {
                #[cfg(not(target_arch = "wasm32"))]
                pen.raw(&crate::app::pdf_tags::node(self.map, p.id, self.callout_rect(p).unwrap_or(Rect::NOTHING), true));
                pen.fade(self.show.seen(p.id));
                self.callout(pen, p);
                #[cfg(not(target_arch = "wasm32"))]
                pen.raw(&crate::app::pdf_tags::end());
            }
        }
        self.arrows(pen, false);
        pen.fade(1.0);
        if self.ui {
            self.bend_handles(pen);
        }
    }

    /// Umrandungen: Flächen aus der Anordnung (dort von allem Fremden freigehalten).
    pub(super) fn boundaries(&self, pen: &mut dyn Pen) {
        for f in self.layout.frames.iter().filter(|f| self.show.part.has(f.id)) {
            pen.fade(self.show.seen(f.id));
            let Some(own) = self.map.nodes[f.id].boundary.as_deref().map(parse_hex) else { continue };
            let r = self.r(&f.rect);
            // Umrandung nach dem Design (Füllung, Farbe, Strich wie in EdrawMind)
            let des = design_of(self.map).map(|(d, _)| d.boundary);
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
