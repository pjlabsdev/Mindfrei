//! Formeffekte eines Themas: Schatten und Leuchten, Transparenz von Füllung und Linie, „Keine Linie“.

use super::*;
use crate::model::{Node, P_BORDER, P_FILL};
use crate::more::{kv, kv_get};
use mindfrei_core::effects::{opacity, transparency, Glow, Shadow};

/// Stufen, aus denen ein weicher Rand besteht
const SOFT_STEPS: usize = 10;

/// Umriss des Themas: Vieleck einer eigenen Form oder Rechteck mit Rundung.
pub(super) struct Body {
    pub rect: Rect,
    pub corner: f32,
    pub outline: Option<Vec<Pos2>>,
}

impl Body {
    /// Fläche um `grow` vergrößert und um `off` verschoben füllen.
    fn fill(&self, pen: &mut dyn Pen, grow: f32, off: egui::Vec2, c: Color32) {
        let r = self.rect.expand(grow);
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        match &self.outline {
            Some(pts) => {
                let (from, to) = (self.rect, r);
                let scale = to.size() / from.size().max(vec2(1.0, 1.0));
                let moved: Vec<Pos2> = pts.iter().map(|p| to.center() + (*p - from.center()) * scale + off).collect();
                pen.fill_shape(&moved, c);
            }
            None => pen.rect(r.translate(off), (self.corner + grow).max(0.0), c, None),
        }
    }

    /// Weich auslaufende Fläche: übereinanderliegende Flächen, die zusammen `alpha` decken.
    fn soft(&self, pen: &mut dyn Pen, (from, to): (f32, f32), off: egui::Vec2, c: Color32, alpha: f32, steps: usize) {
        let each = 1.0 - (1.0 - alpha.min(0.99)).powf(1.0 / steps as f32);
        for i in 0..steps {
            let t = if steps == 1 { 0.0 } else { i as f32 / (steps - 1) as f32 };
            self.fill(pen, to + (from - to) * t, off, c.gamma_multiply(each));
        }
    }

    /// Leuchten und Schatten unter dem Thema; `branch`: Farbe des Asts, `hand`: handgezeichneter Stil.
    pub(super) fn effects(&self, pen: &mut dyn Pen, n: &Node, z: f32, t: &Theme, branch: Color32, hand: bool) {
        // Schraffuren übereinander ergäben keinen weichen Rand
        let steps = |soft: f32| if hand || soft <= 0.0 { 1 } else { SOFT_STEPS };
        if let Some(g) = Glow::of(n) {
            let c = g.color.as_deref().and_then(parse_hex).unwrap_or(branch);
            self.soft(pen, (0.0, g.size * z), egui::Vec2::ZERO, c, opacity(g.transparency), steps(g.size));
        }
        if let Some(s) = Shadow::of(n) {
            let c = parse_hex(&s.color).unwrap_or(Color32::BLACK);
            // auf dunklem Papier muss ein Schatten kräftiger sein, um aufzufallen
            let alpha = opacity(s.transparency) * if t.dark { 2.0 } else { 1.0 };
            let off = egui::Vec2::angled(s.angle.to_radians()) * s.distance * z;
            let half = s.blur * z / 2.0;
            self.soft(pen, (-half, half), off, c, alpha.min(1.0), steps(s.blur));
        }
    }

    /// Ohne Füllung bleiben Schatten und Leuchten außen, sonst läge der Text auf einem trüben Fleck.
    pub(super) fn clear(&self, pen: &mut dyn Pen, n: &Node, paper: Color32) {
        if Glow::of(n).is_some() || Shadow::of(n).is_some() {
            self.fill(pen, 0.0, egui::Vec2::ZERO, paper);
        }
    }
}

impl Body {
    /// Geschlossener Umriss als Vieleck, ohne doppelten Endpunkt.
    fn polygon(&self) -> Vec<Pos2> {
        self.outline.clone().unwrap_or_else(|| scene_nodes::ring_of(self.rect, self.corner))
    }

    /// Verlauf und Muster über der Füllung; `base` ist deren Farbe, wenn sie deckt.
    pub(super) fn pattern(&self, pen: &mut dyn Pen, n: &Node, z: f32, text: Color32, base: Option<Color32>) {
        let fill = kv(n.prop(P_FILL));
        if fill.is_empty() {
            return;
        }
        let shown = opacity(transparency(&fill));
        let to = kv_get(&fill, "to").and_then(parse_hex).unwrap_or(Color32::WHITE);
        match kv_get(&fill, "gradient") {
            Some(g @ ("vertical" | "horizontal")) => self.bands(pen, to.gamma_multiply(shown), base, g == "vertical"),
            Some("radial") => {
                for k in 0..10 {
                    let less = self.rect.height().min(self.rect.width()) / 2.0 * (k as f32 / 10.0);
                    self.fill(pen, -less, egui::Vec2::ZERO, to.gamma_multiply(0.1 * shown));
                }
            }
            _ => {}
        }
        let ink = text.gamma_multiply(0.22 * shown);
        let (w, step) = (0.8 * z.sqrt(), 7.0 * z);
        let angles: &[f32] = match kv_get(&fill, "pattern") {
            Some("stripes") => &[-45.0],
            Some("grid" | "cross") => &[0.0, 90.0],
            Some("dots") => return self.dots(pen, ink, z, step),
            _ => return,
        };
        let poly = self.polygon();
        for (a, b) in angles.iter().flat_map(|&a| hachure(&poly, a, step)) {
            pen.polyline(&[a, b], w, ink, false);
        }
    }

    fn dots(&self, pen: &mut dyn Pen, ink: Color32, z: f32, step: f32) {
        let poly = self.polygon();
        let r = self.rect;
        let mut y = r.top() + step / 2.0;
        while y < r.bottom() {
            let mut x = r.left() + step / 2.0;
            while x < r.right() {
                if inside(&poly, pos2(x, y)) {
                    pen.circle(pos2(x, y), 0.9 * z.sqrt(), ink, None);
                }
                x += step;
            }
            y += step;
        }
    }

    /// Verlauf aus schmalen Streifen, die nach unten (`down`) bzw. rechts immer kräftiger werden und
    /// sich an den Umriss halten. Über einer deckenden Füllung `base` reicht jeder unter den nächsten,
    /// sonst blieben in PDF und SVG feine Linien dazwischen.
    fn bands(&self, pen: &mut dyn Pen, to: Color32, base: Option<Color32>, down: bool) {
        const STEPS: usize = 32;
        const FINE: usize = 6;
        // Vieleck so drehen, dass der Verlauf immer nach unten läuft
        let turn = |p: Pos2| if down { p } else { pos2(p.y, p.x) };
        let poly: Vec<Pos2> = self.polygon().into_iter().map(turn).collect();
        let (lo, hi) = (turn(self.rect.min), turn(self.rect.max));
        // Schnitte des Umrisses in der Höhe `y`, je zwei schließen ein Stück Fläche ein
        let cuts = |y: f32| {
            let mut xs: Vec<f32> = (0..poly.len())
                .map(|i| (poly[i], poly[(i + 1) % poly.len()]))
                .filter(|(a, b)| (a.y <= y) != (b.y <= y))
                .map(|(a, b)| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y))
                .collect();
            xs.sort_by(f32::total_cmp);
            xs
        };
        let height = (hi.y - lo.y) / STEPS as f32;
        // Spitzen und Kerben: dort ändert sich die Zahl der Schnitte, also knapp davor und danach schneiden
        let n = poly.len();
        let turns: Vec<f32> = (0..n)
            .filter(|&i| (poly[(i + n - 1) % n].y > poly[i].y) != (poly[i].y > poly[(i + 1) % n].y))
            .map(|i| poly[i].y)
            .collect();
        for k in 1..STEPS {
            let share = k as f32 / STEPS as f32 * 0.9;
            let c = base.map_or(to.gamma_multiply(share), |b| mix(b, to, share));
            // je Streifen mehrere Höhen, damit er der Rundung folgt
            let top = lo.y + height * k as f32;
            let tall = if base.is_some() && k + 1 < STEPS { height * 1.5 } else { height };
            let (near, apart) = (height * 0.002, height * 0.05);
            let notches: Vec<f32> = turns.iter().copied().filter(|&y| y > top - near && y < top + tall + near).collect();
            // gezeichnete Höhe und Höhe des Schnitts; beide Seiten einer Kerbe enden an derselben Kante,
            // und dicht daneben liegt keine zweite Höhe: aus fast gleichen Ecken würden schwarze Punkte
            let mut ys: Vec<(f32, f32)> = (0..=FINE)
                .map(|i| top + tall * i as f32 / FINE as f32)
                .filter(|y| notches.iter().all(|n| (n - y).abs() > apart))
                .map(|y| (y, y.min(hi.y - near)))
                .collect();
            let edge = |y: f32| [top, top + tall].into_iter().find(|e| (e - y).abs() <= apart).unwrap_or(y);
            ys.extend(notches.iter().flat_map(|&y| [(edge(y), y - near), (edge(y), y + near)]));
            ys.sort_by(|a, b| a.1.total_cmp(&b.1));
            let rows: Vec<(f32, Vec<f32>)> = ys.into_iter().map(|(y, at)| (y, cuts(at))).collect();
            for part in rows.chunk_by(|a, b| a.1.len() == b.1.len()).filter(|p| p[p.len() - 1].0 - p[0].0 > apart) {
                for i in (0..part[0].1.len() / 2).map(|i| i * 2) {
                    let left = part.iter().map(|(y, xs)| turn(pos2(xs[i], *y)));
                    let right = part.iter().rev().map(|(y, xs)| turn(pos2(xs[i + 1], *y)));
                    pen.fill_shape(&left.chain(right).collect::<Vec<_>>(), c);
                }
            }
        }
    }

    /// Eigener Rahmen; `branch` ist die Farbe ohne eigene Angabe.
    pub(super) fn border(&self, pen: &mut dyn Pen, n: &Node, z: f32, branch: Color32) {
        let v = kv(n.prop(P_BORDER));
        if v.is_empty() || kv_get(&v, "none") == Some("true") {
            return;
        }
        let c = kv_get(&v, "color").and_then(parse_hex).unwrap_or(branch).gamma_multiply(opacity(transparency(&v)));
        let w = kv_get(&v, "width").and_then(|w| w.parse::<f32>().ok()).unwrap_or(1.6) * z.sqrt();
        let dashed = dashed_prop(&v);
        if w <= 0.0 || c.a() == 0 {
            return;
        }
        if dashed || self.outline.is_some() {
            let mut ring = self.polygon();
            ring.extend(ring.first().copied());
            dash_pen(pen, &v).polyline(&ring, w, c, dashed);
        } else {
            pen.rect(self.rect, self.corner, Color32::TRANSPARENT, Some((w, c)));
        }
    }
}

/// Was mit den Linien geschieht, die das Design um ein Thema zeichnet.
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Keep,
    /// ein eigener Rahmen ersetzt den Umriss
    NoOutline,
    Hide,
}

/// Transparenz und Linien eines Themas, soweit eingestellt.
#[derive(Clone, Copy)]
pub(super) struct Veil {
    fill: f32,
    lines: Lines,
}

impl Veil {
    pub(super) fn of(n: &Node) -> Veil {
        let border = kv(n.prop(P_BORDER));
        let lines = match () {
            _ if kv_get(&border, "none") == Some("true") => Lines::Hide,
            _ if border.is_empty() => Lines::Keep,
            _ => Lines::NoOutline,
        };
        let fill = opacity(transparency(&kv(n.prop(P_FILL))));
        Veil { fill, lines }
    }

    /// Nur noch einmal die Linien, wenn ein Verlauf die innere Hälfte des Umrisses überdeckt hat.
    pub(super) fn outline(self, pen: &mut dyn Pen, n: &Node, draw: impl FnOnce(&mut dyn Pen) -> Color32) {
        if kv_get(&kv(n.prop(P_FILL)), "gradient").is_some() && self.lines != Lines::Hide {
            draw(&mut VeilPen { pen, veil: Veil { fill: 0.0, ..self }, base: None });
        }
    }

    /// `draw` zeichnet Füllung und Umriss und liefert die Textfarbe; sie passt danach auch zu dem,
    /// was durch eine durchsichtige Füllung zu sehen ist. Dazu kommt die Farbe einer deckenden Füllung.
    pub(super) fn paint(self, pen: &mut dyn Pen, ground: Color32, draw: impl FnOnce(&mut dyn Pen) -> Color32) -> (Color32, Option<Color32>) {
        let mut veiled = VeilPen { pen, veil: self, base: None };
        let text = draw(&mut veiled);
        match veiled.base {
            Some(c) if self.fill < 1.0 => (on(mix(ground, c, self.fill)), None),
            base => (text, base),
        }
    }
}

struct VeilPen<'a> {
    pen: &'a mut dyn Pen,
    veil: Veil,
    /// erste deckende Fläche: die Füllung des Themas
    base: Option<Color32>,
}

impl VeilPen<'_> {
    fn fade(&mut self, c: Color32) -> Color32 {
        if c.is_opaque() && self.base.is_none() {
            self.base = Some(c);
        }
        c.gamma_multiply(self.veil.fill)
    }
    fn ring(&self, stroke: Option<(f32, Color32)>) -> Option<(f32, Color32)> {
        stroke.filter(|_| self.veil.lines == Lines::Keep)
    }
}

impl Pen for VeilPen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        if self.veil.lines != Lines::Hide {
            self.pen.bezier(p, w, c, dashed);
        }
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        let closed = pts.len() > 2 && pts.first() == pts.last();
        match self.veil.lines {
            Lines::Hide => {}
            Lines::NoOutline if closed => {}
            _ => self.pen.polyline(pts, w, c, dashed),
        }
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let (fill, stroke) = (self.fade(fill), self.ring(stroke));
        self.pen.rect(r, radius, fill, stroke);
    }
    fn circle(&mut self, p: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let (fill, stroke) = (self.fade(fill), self.ring(stroke));
        self.pen.circle(p, r, fill, stroke);
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        let fill = self.fade(fill);
        self.pen.polygon(pts, fill);
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        let fill = self.fade(fill);
        self.pen.fill_shape(pts, fill);
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.pen.text(p, anchor, s, size, bold, c);
    }
    fn canvas(&self) -> Option<Rect> {
        self.pen.canvas()
    }
}

/// Der Stift für eine Linie mit den Angaben `v`: bei „Gepunktet“ zeichnet er Punkte statt Striche.
pub(super) fn dash_pen<'a>(pen: &'a mut dyn Pen, v: &[(String, String)]) -> DashPen<'a> {
    DashPen { pen, dots: kv_get(v, "dash") == Some("dotted") }
}

pub(super) struct DashPen<'a> {
    pen: &'a mut dyn Pen,
    dots: bool,
}

impl Pen for DashPen<'_> {
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        if self.dots && dashed {
            self.polyline(&bezier_points(p, 32), w, c, true);
        } else {
            self.pen.bezier(p, w, c, dashed);
        }
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        if self.dots && dashed {
            dashed_polyline(self.pen, pts, w, c, Some((w.max(1.0), 1.8 * w.max(1.0) + 1.0)));
        } else {
            self.pen.polyline(pts, w, c, dashed);
        }
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        self.pen.rect(r, radius, fill, stroke);
    }
    fn circle(&mut self, p: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        self.pen.circle(p, r, fill, stroke);
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        self.pen.polygon(pts, fill);
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        self.pen.fill_shape(pts, fill);
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        self.pen.text(p, anchor, s, size, bold, c);
    }
    fn canvas(&self) -> Option<Rect> {
        self.pen.canvas()
    }
}
