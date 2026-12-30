//! Linienhilfen, Strichelung und Skizzenstil.

use super::*;

/// Linienzug einer Beziehung in ihrer Form: gerade, gewinkelt oder wie geführt.
pub fn arrow_points(path: &[[Pos2; 4]], look: &mindfrei_core::look::ArrowLook, z: f32) -> Vec<Pos2> {
    let (Some(f), Some(l)) = (path.first(), path.last()) else { return Vec::new() };
    let (first, end) = (f[0], l[3]);
    match look.shape {
        mindfrei_core::look::LineShape::Straight => vec![first, end],
        mindfrei_core::look::LineShape::Elbow => round_corners(&elbow_corners(path), 8.0 * z),
        // mehrteilig als ein Linienzug, damit die Strichelung durchläuft
        mindfrei_core::look::LineShape::Curve => path.iter().enumerate().flat_map(|(k, c)| bezier_points(*c, 24).into_iter().skip(usize::from(k > 0))).collect(),
    }
}

/// Ecken einer gewinkelten Beziehung: Anfang, Knicke und Ende.
pub fn elbow_corners(path: &[[Pos2; 4]]) -> Vec<Pos2> {
    path.first().map(|c| c[0]).into_iter().chain(path.iter().map(|c| c[3])).collect()
}

/// Versatz des senkrechten Mittelstücks gegenüber der Mitte zwischen den Enden, falls es eines gibt.
pub fn elbow_offset(corners: &[Pos2]) -> Option<f32> {
    let [a, p, q, b] = corners else { return None };
    ((p.x - q.x).abs() < 0.5).then_some(p.x - (a.x + b.x) / 2.0)
}

/// Lage eines Punkts als Anteil der Länge eines Linienzugs (0 = Anfang, 1 = Ende).
pub fn polyline_fraction(pts: &[Pos2], p: Pos2) -> f32 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if total <= 0.0 {
        return 0.5;
    }
    let (mut best, mut best_d, mut run) = (0.5, f32::INFINITY, 0.0);
    for w in pts.windows(2) {
        let ab = w[1] - w[0];
        let len = ab.length();
        let t = if len > 0.0 { ((p - w[0]).dot(ab) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
        let d = p.distance(w[0] + ab * t);
        if d < best_d {
            (best, best_d) = ((run + t * len) / total, d);
        }
        run += len;
    }
    best
}

/// Punkt bei einem Anteil `t` der Länge eines Linienzugs.
pub fn polyline_at(pts: &[Pos2], t: f32) -> Pos2 {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = total * t.clamp(0.0, 1.0);
    for w in pts.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left && d > 0.0 {
            return w[0] + (w[1] - w[0]) * (left / d);
        }
        left -= d;
    }
    pts.last().copied().unwrap_or(Pos2::ZERO)
}

/// Abstand eines Punkts zu einer Strecke.
pub(super) fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((p - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Umriss eines abgerundeten Rechtecks als geschlossener Linienzug.
pub(super) fn round_rect_points(r: Rect, radius: f32) -> Vec<Pos2> {
    let rad = radius.min(r.width() / 2.0).min(r.height() / 2.0).max(0.0);
    let mut out = Vec::with_capacity(40);
    let corners = [(r.right() - rad, r.top() + rad, -90.0f32), (r.right() - rad, r.bottom() - rad, 0.0), (r.left() + rad, r.bottom() - rad, 90.0), (r.left() + rad, r.top() + rad, 180.0)];
    for (cx, cy, a0) in corners {
        for k in 0..=8 {
            let a = (a0 + 90.0 * k as f32 / 8.0).to_radians();
            out.push(pos2(cx + rad * a.cos(), cy + rad * a.sin()));
        }
    }
    if let Some(&f) = out.first() {
        out.push(f);
    }
    out
}

/// Linienzug gestrichelt bzw. gepunktet (Strich, Lücke in Bildpunkten).
pub fn dashed_polyline(pen: &mut dyn Pen, pts: &[Pos2], w: f32, c: Color32, pattern: Option<(f32, f32)>) {
    let Some((on, off)) = pattern else {
        pen.polyline(pts, w, c, false);
        return;
    };
    let mut drawing = true;
    let mut left = on;
    let mut seg: Vec<Pos2> = pts.first().copied().into_iter().collect();
    for win in pts.windows(2) {
        let (mut a, b) = (win[0], win[1]);
        let mut len = a.distance(b);
        while len > 1e-3 {
            let step = left.min(len);
            let p = a + (b - a).normalized() * step;
            if drawing {
                seg.push(p);
            }
            left -= step;
            len -= step;
            a = p;
            if left <= 1e-3 {
                if drawing && seg.len() > 1 {
                    pen.polyline(&seg, w, c, false);
                }
                drawing = !drawing;
                left = if drawing { on } else { off };
                seg = vec![a];
            }
        }
    }
    if drawing && seg.len() > 1 {
        pen.polyline(&seg, w, c, false);
    }
}

/// Pfeilspitze am Ende einer Linie von `a` nach `b`.
pub(super) fn arrow_head(pen: &mut dyn Pen, a: Pos2, b: Pos2, size: f32, c: Color32) {
    if a.distance(b) < 0.01 {
        return;
    }
    let dir = (b - a).normalized();
    let side = vec2(-dir.y, dir.x);
    pen.polygon(&[b, b - dir * size + side * size * 0.5, b - dir * size - side * size * 0.5], c);
}

/// Handgezeichneter Stil: Linien leicht zittrig und doppelt, Rahmen als freie Linien.
pub(super) struct SketchPen<'a> {
    pub(super) inner: &'a mut dyn Pen,
    /// Füllung: hachure | crosshatch | zigzag | dots; None = voll
    pub(super) fill: Option<&'a str>,
    /// Hintergrund: so gefüllte Flächen (Beschriftungen) bleiben voll
    pub(super) bg: Color32,
    /// dunkle Schrift für helle, schraffierte Flächen (weiße Schrift wäre unlesbar)
    pub(super) ink: Option<Color32>,
}

/// Schraffurlinien in einem Umriss: Strecken unter `angle` Grad im Abstand `gap` (gerade/ungerade-Regel).
pub fn hachure(poly: &[Pos2], angle: f32, gap: f32) -> Vec<(Pos2, Pos2)> {
    if poly.len() < 3 || gap <= 0.5 {
        return Vec::new();
    }
    let (sn, cs) = angle.to_radians().sin_cos();
    // in ein Koordinatensystem drehen, in dem die Schraffur waagrecht liegt
    let rot = |p: Pos2| pos2(p.x * cs + p.y * sn, -p.x * sn + p.y * cs);
    let back = |p: Pos2| pos2(p.x * cs - p.y * sn, p.x * sn + p.y * cs);
    let pts: Vec<Pos2> = poly.iter().map(|&p| rot(p)).collect();
    let (y0, y1) = pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.y), b.max(p.y)));
    let mut out = Vec::new();
    let mut y = y0 + gap / 2.0;
    let mut guard = 0;
    while y < y1 && guard < 2000 {
        let mut xs: Vec<f32> = Vec::new();
        for k in 0..pts.len() {
            let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
            }
        }
        xs.sort_by(f32::total_cmp);
        for &[x0, x1] in xs.as_chunks::<2>().0 {
            if x1 - x0 > 1.0 {
                out.push((back(pos2(x0, y)), back(pos2(x1, y))));
            }
        }
        y += gap;
        guard += 1;
    }
    out
}

/// Liegt `p` im Umriss (gerade/ungerade-Regel)?
pub(super) fn inside(poly: &[Pos2], p: Pos2) -> bool {
    let mut c = false;
    for k in 0..poly.len() {
        let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

/// Sanfte Verschiebung, die nur vom Ort abhängt: aneinanderstoßende Stücke passen zusammen,
/// und das Bild bleibt von Bild zu Bild gleich.
pub(super) fn wobble(p: Pos2, pass: usize, amp: f32) -> Pos2 {
    let ph = pass as f32 * 1.7;
    let dx = (p.y * 0.045 + p.x * 0.012 + ph).sin() * 0.7 + (p.x * 0.11 - p.y * 0.031 + ph * 2.3).sin() * 0.3;
    let dy = (p.x * 0.047 - p.y * 0.015 + ph).cos() * 0.7 + (p.y * 0.12 + p.x * 0.027 + ph * 1.9).cos() * 0.3;
    p + vec2(dx, dy) * amp
}

impl SketchPen<'_> {
    pub(super) fn sketch(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        // unterteilen, damit lange Strecken leicht wellig werden
        let mut fine = Vec::with_capacity(pts.len() * 4);
        for win in pts.windows(2) {
            let n = ((win[0].distance(win[1]) / 12.0).ceil() as usize).clamp(1, 80);
            for k in 0..n {
                fine.push(win[0] + (win[1] - win[0]) * (k as f32 / n as f32));
            }
        }
        if let Some(&l) = pts.last() {
            fine.push(l);
        }
        let amp = (w * 0.45).clamp(0.8, 2.2);
        for pass in 0..2 {
            let moved: Vec<Pos2> = fine.iter().map(|p| wobble(*p, pass, amp)).collect();
            self.inner.polyline(&moved, if pass == 0 { w } else { (w * 0.55).max(0.6) }, if pass == 0 { c } else { c.gamma_multiply(0.7) }, dashed);
        }
    }
}

impl SketchPen<'_> {
    /// Helle Schrift wird bei schraffierten Flächen dunkel (sie stünde sonst auf hellem Grund).
    pub(super) fn ink_for(&self, c: Color32) -> Color32 {
        let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
        match self.ink {
            Some(ink) if l > 200.0 => ink,
            _ => c,
        }
    }

    /// Soll diese Fläche schraffiert statt voll gefüllt werden?
    pub(super) fn hatched(&self, fill: Color32, size: egui::Vec2) -> Option<&str> {
        let f = self.fill.filter(|f| *f != "solid")?;
        (fill.a() > 40 && fill != self.bg && size.x > 10.0 && size.y > 8.0 && size.x * size.y < 400_000.0).then_some(f)
    }

    /// Umriss leicht getönt und darüber Schraffur, Zickzack oder Punkte in der Füllfarbe.
    pub(super) fn fill_sketch(&mut self, poly: &[Pos2], fill: Color32, style: &str) {
        self.inner.fill_shape(poly, fill.gamma_multiply(0.16));
        let (lo, hi) = poly.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let gap = ((hi - lo).min_elem() / 5.0).clamp(4.0, 8.0);
        let col = fill;
        match style {
            "dots" => {
                let mut y = lo.y + gap / 2.0;
                let mut row = 0;
                while y < hi.y {
                    let mut x = lo.x + gap / 2.0 + if row % 2 == 0 { 0.0 } else { gap / 2.0 };
                    while x < hi.x {
                        if inside(poly, pos2(x, y)) {
                            self.inner.circle(wobble(pos2(x, y), 3, 0.6), 1.2, col, None);
                        }
                        x += gap;
                    }
                    y += gap * 0.87;
                    row += 1;
                }
            }
            "zigzag" => {
                let lines = hachure(poly, -41.0, gap);
                let mut path: Vec<Pos2> = Vec::with_capacity(lines.len() * 2);
                for (k, (a, b)) in lines.into_iter().enumerate() {
                    if k % 2 == 0 {
                        path.extend([a, b]);
                    } else {
                        path.extend([b, a]);
                    }
                }
                let moved: Vec<Pos2> = path.iter().map(|p| wobble(*p, 2, 0.8)).collect();
                self.inner.polyline(&moved, 1.0, col, false);
            }
            _ => {
                let mut lines = hachure(poly, -41.0, gap);
                if style == "crosshatch" {
                    lines.extend(hachure(poly, 49.0, gap));
                }
                for (a, b) in lines {
                    self.inner.polyline(&[wobble(a, 1, 0.8), wobble(b, 2, 0.8)], 1.0, col, false);
                }
            }
        }
    }
}

impl Pen for SketchPen<'_> {
    fn canvas(&self) -> Option<Rect> {
        self.inner.canvas()
    }
    fn bezier(&mut self, p: [Pos2; 4], w: f32, c: Color32, dashed: bool) {
        let pts = bezier_points(p, 20);
        self.sketch(&pts, w, c, dashed);
    }
    fn polyline(&mut self, pts: &[Pos2], w: f32, c: Color32, dashed: bool) {
        self.sketch(pts, w, c, dashed);
    }
    fn rect(&mut self, r: Rect, radius: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        match self.hatched(fill, r.size()).map(String::from) {
            Some(style) => self.fill_sketch(&round_rect_points(r, radius), fill, &style),
            None => self.inner.rect(r, radius, fill, None),
        }
        if let Some((w, c)) = stroke {
            let pts = round_rect_points(r, radius);
            self.sketch(&pts, w, c, false);
        }
    }
    fn circle(&mut self, c: Pos2, r: f32, fill: Color32, stroke: Option<(f32, Color32)>) {
        let ring: Vec<Pos2> = (0..=24).map(|k| k as f32 / 24.0 * std::f32::consts::TAU).map(|a| c + vec2(a.cos(), a.sin()) * r).collect();
        match self.hatched(fill, vec2(2.0 * r, 2.0 * r)).map(String::from) {
            Some(style) => self.fill_sketch(&ring, fill, &style),
            None => self.inner.circle(c, r, fill, None),
        }
        if let Some((w, col)) = stroke {
            self.sketch(&ring, w, col, false);
        }
    }
    fn fill_shape(&mut self, pts: &[Pos2], fill: Color32) {
        let (lo, hi) = pts.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        match self.hatched(fill, hi - lo).map(String::from) {
            Some(style) => self.fill_sketch(pts, fill, &style),
            None => self.inner.fill_shape(pts, fill),
        }
    }
    fn polygon(&mut self, pts: &[Pos2], fill: Color32) {
        let (lo, hi) = pts.iter().fold((pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        // Dreiecke (Pfeilspitzen, Fächer nichtkonvexer Formen) bleiben voll
        match self.hatched(fill, hi - lo).filter(|_| pts.len() > 3).map(String::from) {
            Some(style) => self.fill_sketch(pts, fill, &style),
            None => self.inner.polygon(pts, fill),
        }
    }
    fn text(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let c = self.ink_for(c);
        self.inner.text(p, anchor, s, size, bold, c);
    }
    fn text_italic(&mut self, p: Pos2, anchor: Align2, s: &str, size: f32, bold: bool, c: Color32) {
        let c = self.ink_for(c);
        self.inner.text_italic(p, anchor, s, size, bold, c);
    }
    fn text_turned(&mut self, center: Pos2, s: &str, size: f32, style: (bool, bool), c: Color32, deg: f32) {
        let c = self.ink_for(c);
        self.inner.text_turned(center, s, size, style, c, deg);
    }
    fn image(&mut self, r: Rect, key: &str) {
        self.inner.image(r, key);
    }
    fn alt_begin(&mut self, alt: &str) {
        self.inner.alt_begin(alt);
    }
    fn alt_end(&mut self) {
        self.inner.alt_end();
    }
    fn raw(&mut self, svg: &str) {
        self.inner.raw(svg);
    }
}
