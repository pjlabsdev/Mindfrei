//! Business-Designs: Linien und Punkte; Hintergründe in `office/backdrop`.

use super::*;

mod backdrop;

/// Führt das Design seine Linien rechtwinklig?
pub(super) fn angular(o: Office) -> bool {
    matches!(o, Office::Report | Office::OrgChart | Office::Ticker | Office::Skyline | Office::Ledger | Office::Marble | Office::Swiss)
}

/// Halbe Breite des Zeichens am Linienende vor einem Text (0 = keines).
pub(super) fn mark(o: Office, w: f32) -> f32 {
    match o {
        Office::Dashboard | Office::Trade => w * 1.7,
        Office::Milestones => w * 1.9,
        Office::Ticker | Office::Marble => w * 2.0,
        Office::Swiss => w * 1.4,
        _ => 0.0,
    }
}

fn diamond(pen: &mut dyn Pen, c: Pos2, r: f32, col: Color32) {
    pen.polygon(&[c - vec2(0.0, r), c + vec2(r, 0.0), c + vec2(0.0, r), c - vec2(r, 0.0)], col);
}

/// Dreieck nach oben (steigt) oder unten (fällt).
fn trend(pen: &mut dyn Pen, c: Pos2, r: f32, up: bool, col: Color32) {
    let s = if up { -1.0 } else { 1.0 };
    pen.polygon(&[c + vec2(0.0, r * s), c + vec2(r, -r * 0.7 * s), c + vec2(-r, -r * 0.7 * s)], col);
}

/// Rechteck am oberen Rand, `h` hoch.
fn top_strip(r: Rect, h: f32) -> Rect {
    Rect::from_min_max(r.min, pos2(r.right(), r.top() + h))
}

fn bottom_strip(r: Rect, h: f32) -> Rect {
    Rect::from_min_max(pos2(r.left(), r.bottom() - h), r.max)
}

impl Scene<'_> {
    /// Akzent Nr. `k` des Farbschemas selbst, unabhängig von der Farbfolge der Äste.
    pub(super) fn hue(&self, k: usize) -> Color32 {
        design_in(self.map, self.theme.dark).and_then(|(d, pal)| mindfrei_core::edraw::P::t(3 + (k % 10) as u8, 0, 0).toned(d.edges[0].col.tone()).resolve(pal, None, 1)).unwrap_or(self.theme.text)
    }

    pub(super) fn office_edge(&self, pen: &mut dyn Pen, o: Office, pts: &[Pos2], w: f32, col: Color32, small: bool) {
        let (Some(&a), Some(&b)) = (pts.first(), pts.last()) else { return };
        let z = self.z;
        let bg = self.theme.background;
        match o {
            Office::Report | Office::Ledger | Office::Folders | Office::Skyline => pen.polyline(pts, w, col, false),
            Office::Dashboard => {
                pen.polyline(pts, w, col, false);
                if small {
                    pen.circle(b, w * 1.7, bg, Some((w, col)));
                }
            }
            Office::OrgChart => {
                pen.polyline(pts, w, col, false);
                // Verteiler an den Knicken
                for p in pts.iter().skip(1).take(pts.len().saturating_sub(2)) {
                    pen.rect(Rect::from_center_size(*p, vec2(w, w) * 2.4), 0.0, col, None);
                }
            }
            Office::Milestones => {
                pen.polyline(pts, w, col, false);
                if small {
                    diamond(pen, b, w * 1.9, col);
                    diamond(pen, b, w * 0.8, bg);
                }
            }
            Office::Ticker => {
                pen.polyline(pts, w * 3.0, col.gamma_multiply(0.14), false);
                pen.polyline(pts, w, col, false);
                if small {
                    trend(pen, b, w * 2.0, b.y <= a.y + 0.5, col);
                }
            }
            Office::Marble => {
                pen.polyline(pts, w, col, false);
                pen.polyline(pts, w * 0.3, mix(col, Color32::WHITE, 0.5), false);
                if small {
                    diamond(pen, b, w * 2.0, col);
                }
            }
            Office::Pinstripe if !small => {
                // Krawattenband mit schrägen Streifen
                let at = along(pts, 3.0 * z);
                pen.polyline(&pts.iter().map(|p| *p + vec2(0.0, 1.6) * z).collect::<Vec<_>>(), w, Color32::from_black_alpha(70), false);
                pen.polyline(pts, w, col, false);
                let h = w * 0.5;
                for (p, d) in at.iter().skip(2).step_by(4) {
                    let (n, t) = (normal(*d) * h, *d * h * 0.7);
                    pen.polyline(&[*p + n + t, *p - n - t], w * 0.24, mix(col, Color32::WHITE, 0.62), false);
                }
            }
            Office::Pinstripe => pen.polyline(pts, w, col, false),
            Office::Trade => {
                dashed_polyline(pen, pts, w, col, Some((7.0 * z, 4.0 * z)));
                if small {
                    pen.circle(b, w * 1.7, bg, Some((w, col)));
                }
            }
            Office::Swiss => {
                pen.polyline(pts, w, col, false);
                if small {
                    pen.circle(b, w * 1.4, self.hue(0), None);
                }
            }
        }
    }

    pub(super) fn office_node(&self, pen: &mut dyn Pen, o: Office, p: &Plate) {
        let z = self.z;
        let r = p.r;
        if p.is_text() {
            if let Some(f) = p.fill {
                pen.rect(r, 3.0 * z, f, None);
            } else if let (Office::Ledger, Some((w, c))) = (o, p.stroke) {
                pen.polyline(&[r.left_bottom(), r.right_bottom()], w, c, false);
            }
            return;
        }
        let root = p.depth == 0;
        let small = p.depth >= 2;
        let shade = |pen: &mut dyn Pen, d: f32, a: u8| p.area(pen, &p.moved(vec2(0.0, d) * z, 0.0), Color32::from_black_alpha(a));
        let tint = p.stroke.map(|s| s.1);
        let main = self.hue(0);
        match o {
            Office::Report => {
                p.fill(pen);
                // Farbbalken an der Seite zur Mitte hin
                let k = if root { 6.0 } else { 4.5 } * z;
                let bar = |left: bool| if left { Rect::from_min_max(r.min, pos2(r.left() + k, r.bottom())) } else { Rect::from_min_max(pos2(r.right() - k, r.top()), r.max) };
                if root {
                    let n = 5;
                    let s = r.width() / n as f32;
                    for i in 0..n {
                        let x = r.left() + i as f32 * s;
                        pen.rect(Rect::from_min_max(pos2(x, r.bottom() - 4.0 * z), pos2(x + s, r.bottom())), 0.0, self.hue(1 + i), None);
                    }
                } else if let Some(c) = tint {
                    pen.rect(bar(!p.left), 0.0, c, None);
                }
            }
            Office::Dashboard => {
                for (d, a) in [(5.0, 10), (3.0, 14), (1.2, 18)] {
                    shade(pen, d, a);
                }
                p.fill(pen);
                if root {
                    // kleine Balken wie in einem Diagramm, über dem unteren Rand
                    let n = 6;
                    for i in 0..n {
                        let x = r.center().x + (i as f32 - (n - 1) as f32 / 2.0) * 7.0 * z;
                        let h = [2.0, 3.6, 2.8, 4.8, 4.0, 6.0][i] * z;
                        pen.rect(Rect::from_min_max(pos2(x - 2.0 * z, r.bottom() - 2.0 * z - h), pos2(x + 2.0 * z, r.bottom() - 2.0 * z)), 0.5 * z, self.hue(1 + i), None);
                    }
                } else if let Some(c) = tint {
                    p.outline(pen, z, mix(self.theme.background, Color32::BLACK, 0.1));
                    // Fortschrittsbalken
                    let q = bottom_strip(r.shrink2(vec2(p.radius.max(5.0 * z), 0.0)), 3.0 * z).translate(vec2(0.0, -1.5 * z));
                    pen.rect(q, 1.5 * z, mix(p.fill.unwrap_or(self.theme.background), c, 0.22), None);
                    let share = 0.45 + 0.45 * Seed((r.width() / z) as u32).f(1);
                    pen.rect(Rect::from_min_size(q.min, vec2(q.width() * share, q.height())), 1.5 * z, c, None);
                }
            }
            Office::OrgChart => {
                if !small {
                    shade(pen, 2.0, 24);
                }
                p.fill(pen);
                if root {
                    pen.rect(r.shrink(3.5 * z), 2.0 * z, Color32::TRANSPARENT, Some((z, Color32::from_white_alpha(110))));
                } else if let (Some(c), false) = (tint, small) {
                    pen.rect(top_strip(r, 5.0 * z), p.radius, c, None);
                    pen.rect(Rect::from_min_max(pos2(r.left(), r.top() + 2.5 * z), pos2(r.right(), r.top() + 5.0 * z)), 0.0, c, None);
                }
                p.stroke(pen);
            }
            Office::Skyline => self.tower(pen, p),
            Office::Folders => self.folder(pen, p),
            Office::Milestones => {
                if root {
                    p.fill(pen);
                    // Fahne des Ziels auf dem Dach
                    let q = r.right_top() - vec2(14.0 * z, 0.0);
                    let c = self.hue(2);
                    pen.polyline(&[q, q - vec2(0.0, 17.0 * z)], 1.6 * z, p.fill.unwrap_or(self.theme.text), false);
                    pen.polygon(&[q - vec2(0.0, 17.0 * z), q + vec2(12.0, -13.0) * z, q - vec2(0.0, 9.0 * z)], c);
                    return;
                }
                let Some(f) = p.fill else { return p.outline(pen, z, self.theme.text) };
                // Pfeilband, zeigt von der Mitte weg
                let s = if p.left { -1.0 } else { 1.0 };
                let k = r.height() * 0.3;
                let (x0, x1) = if p.left { (r.right(), r.left()) } else { (r.left(), r.right()) };
                let y = r.center().y;
                let tail = pos2(x0 + s * k * 0.7, y);
                // zwei Hälften: beide sind konvex genug für jede Ausgabe
                pen.polygon(&[pos2(x0, r.top()), pos2(x1, r.top()), pos2(x1 + s * k, y), tail], f);
                pen.polygon(&[tail, pos2(x1 + s * k, y), pos2(x1, r.bottom()), pos2(x0, r.bottom())], mix(f, Color32::BLACK, 0.07));
                pen.polyline(&[pos2(x1 + s * 4.0 * z, r.top()), pos2(x1 + s * (k + 4.0 * z), y), pos2(x1 + s * 4.0 * z, r.bottom())], 1.8 * z, f.gamma_multiply(0.45), false);
            }
            Office::Ticker => {
                p.fill(pen);
                p.stroke(pen);
                let Some(c) = tint else { return };
                if root {
                    // Laufband: Pfeile auf und ab entlang der Kanten
                    let n = ((r.width() / (13.0 * z)) as usize).clamp(3, 40);
                    for i in 0..n {
                        let x = r.left() + r.width() * (i as f32 + 0.5) / n as f32;
                        let up = !matches!(i % 5, 1 | 4);
                        trend(pen, pos2(x, r.bottom() + 6.0 * z), 2.6 * z, up, self.hue(if up { 1 } else { 2 }));
                    }
                } else {
                    pen.rect(top_strip(r, 2.6 * z), 0.0, c, None);
                    let x = if p.left { r.right() - 5.5 * z } else { r.left() + 5.5 * z };
                    trend(pen, pos2(x, r.center().y), 2.6 * z, c != self.hue(2), c);
                }
            }
            Office::Ledger => {
                p.fill(pen);
                let line = tint.unwrap_or(main);
                // Summe: ein Strich oben, zwei unten
                let (x0, x1) = (r.left(), r.right());
                if root {
                    let c = self.theme.background.gamma_multiply(0.75);
                    for y in [r.top() + 4.0 * z, r.bottom() - 6.0 * z, r.bottom() - 3.5 * z] {
                        pen.polyline(&[pos2(x0 + 5.0 * z, y), pos2(x1 - 5.0 * z, y)], 0.9 * z, c, false);
                    }
                    return;
                }
                pen.polyline(&[pos2(x0, r.top()), pos2(x1, r.top())], z, line, false);
                for d in [0.0, 3.0] {
                    pen.polyline(&[pos2(x0, r.bottom() + d * z), pos2(x1, r.bottom() + d * z)], 1.2 * z, line, false);
                }
            }
            Office::Marble => {
                shade(pen, 2.6, 40);
                p.fill(pen);
                let Some((w, c)) = p.stroke else { return };
                p.outline(pen, w, c);
                let q = r.shrink(if root { 5.0 } else { 3.4 } * z);
                pen.rect(q, 0.0, Color32::TRANSPARENT, Some((w * 0.5, c.gamma_multiply(0.75))));
                // polierter Stein: heller Schnitt in der linken oberen Ecke
                let k = r.height() * 0.3;
                pen.polygon(&[r.min, r.min + vec2(k, 0.0), r.min + vec2(0.0, k)], c);
                pen.polygon(&[r.max, r.max - vec2(k, 0.0), r.max - vec2(0.0, k)], c);
            }
            Office::Pinstripe => {
                shade(pen, 2.4, 70);
                p.fill(pen);
                if root {
                    // Manschette: Naht und zwei Knöpfe
                    let c = self.theme.background.gamma_multiply(0.55);
                    dashed_polyline(pen, &[r.left_bottom() + vec2(4.0, -4.0) * z, r.right_bottom() + vec2(-4.0, -4.0) * z], 0.9 * z, c, Some((3.0 * z, 2.2 * z)));
                    dashed_polyline(pen, &[r.left_top() + vec2(4.0, 4.0) * z, r.right_top() + vec2(-4.0, 4.0) * z], 0.9 * z, c, Some((3.0 * z, 2.2 * z)));
                    return;
                }
                p.stroke(pen);
                // Einstecktuch: schmaler Streifen mit hellem Saum an der äußeren oberen Ecke
                let x = if p.left { r.left() + 6.0 * z } else { r.right() - 24.0 * z };
                let cloth = Rect::from_min_max(pos2(x, r.top() - 4.0 * z), pos2(x + 18.0 * z, r.top()));
                pen.rect(cloth, 0.0, self.pocket(p), None);
                pen.rect(top_strip(cloth, 1.2 * z), 0.0, Color32::from_rgb(0xf3, 0xf1, 0xec), None);
            }
            Office::Trade => self.container(pen, p),
            Office::Swiss => {
                p.fill(pen);
                if root {
                    return;
                }
                let ink = tint.unwrap_or(self.theme.text);
                pen.rect(top_strip(r, 3.6 * z), 0.0, ink, None);
                let x = if p.left { r.right() - 9.0 * z } else { r.left() };
                pen.rect(Rect::from_min_size(pos2(x, r.top()), vec2(9.0, 3.6) * z), 0.0, main, None);
            }
        }
    }

    /// Farbe des Einstecktuchs: wechselt nach der Lage, damit nicht alle gleich sind.
    fn pocket(&self, p: &Plate) -> Color32 {
        self.hue(1 + (Seed((p.r.width() / self.z) as u32).f(3) * 4.0) as usize)
    }

    /// Büroturm: Fensterreihen am Rand, auf der Mitte ein gestuftes Dach mit Antenne.
    fn tower(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let r = p.r;
        let f = p.fill.unwrap_or(self.theme.text);
        if p.depth == 0 {
            let c = r.center().x;
            for (w, h) in [(0.62, 7.0), (0.34, 13.0)] {
                pen.rect(Rect::from_min_max(pos2(c - r.width() * w / 2.0, r.top() - h * z), pos2(c + r.width() * w / 2.0, r.top() + 1.0)), 0.0, f, None);
            }
            pen.polyline(&[pos2(c, r.top() - 12.0 * z), pos2(c, r.top() - 25.0 * z)], 1.6 * z, f, false);
            pen.circle(pos2(c, r.top() - 25.0 * z), 2.0 * z, self.hue(2), None);
        }
        p.fill(pen);
        // Licht in den Fenstern, oben und unten eine Reihe
        let step = 7.0 * z;
        let n = (((r.width() - 8.0 * z) / step) as usize).clamp(1, 80);
        for row in 0..2 {
            let y = if row == 0 { r.top() + 3.6 * z } else { r.bottom() - 3.6 * z };
            for i in 0..n {
                let x = r.center().x + (i as f32 - (n - 1) as f32 / 2.0) * step;
                let lit = Seed::at(i as i32, row * 7 + n as i32).f(2) < 0.4;
                let c = if lit { Color32::from_rgb(0xff, 0xdc, 0x8a) } else { mix(f, Color32::WHITE, 0.24) };
                pen.rect(Rect::from_center_size(pos2(x, y), vec2(4.0, 2.4) * z), 0.0, c, None);
            }
        }
    }

    /// Aktenmappe mit Reiter und herausragendem Blatt; tiefere Ebenen sind Karteikarten.
    fn folder(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let r = p.r;
        let Some(f) = p.fill else { return p.outline(pen, z, self.theme.text) };
        if p.depth >= 2 {
            p.area(pen, &p.moved(vec2(0.8, 1.6) * z, 0.0), Color32::from_black_alpha(32));
            p.fill(pen);
            pen.polyline(&[r.left_bottom() + vec2(4.0, -3.0) * z, r.right_bottom() + vec2(-4.0, -3.0) * z], 0.8 * z, Color32::from_rgb(0xd9, 0x6a, 0x5a).gamma_multiply(0.7), false);
            return;
        }
        let back = mix(f, Color32::BLACK, 0.16);
        let h = if p.depth == 0 { 9.0 } else { 6.5 } * z;
        let w = (r.width() * 0.42).max(24.0 * z);
        p.area(pen, &p.moved(vec2(1.5, 3.0) * z, 0.0), Color32::from_black_alpha(38));
        // Reiter auf der Rückseite, davor das Blatt, davor die Mappe
        pen.polygon(&[pos2(r.left(), r.top() + 4.0 * z), pos2(r.left(), r.top() - h + 1.5 * z), pos2(r.left() + 1.5 * z, r.top() - h), pos2(r.left() + w - 6.0 * z, r.top() - h), pos2(r.left() + w, r.top() + 4.0 * z)], back);
        pen.rect(Rect::from_min_max(pos2(r.left() + 4.0 * z, r.top() - h * 0.42), pos2(r.right() - 4.0 * z, r.top() + 4.0 * z)), 0.0, Color32::from_rgb(0xff, 0xfe, 0xfa), Some((0.6 * z, Color32::from_black_alpha(40))));
        p.fill(pen);
        pen.polyline(&[r.left_top() + vec2(p.radius, 0.8 * z), r.right_top() + vec2(-p.radius, 0.8 * z)], 1.2 * z, mix(f, Color32::WHITE, 0.45), false);
    }

    /// Seecontainer: Wellblech, Eckbeschläge und Türstangen.
    fn container(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let r = p.r;
        let Some(f) = p.fill else { return p.outline(pen, z, self.theme.text) };
        p.area(pen, &p.moved(vec2(0.0, 2.6) * z, 0.0), Color32::from_black_alpha(40));
        p.fill(pen);
        let (light, dark) = (mix(f, Color32::WHITE, 0.09), mix(f, Color32::BLACK, 0.2));
        let step = 7.0 * z;
        let n = (((r.width() - 6.0 * z) / step) as usize).clamp(1, 120);
        for i in 0..n {
            let x = r.center().x + (i as f32 - (n - 1) as f32 / 2.0) * step;
            pen.rect(Rect::from_center_size(pos2(x, r.center().y), vec2(3.0 * z, r.height() - 8.0 * z)), 0.0, light, None);
        }
        for q in [top_strip(r, 3.0 * z), bottom_strip(r, 3.0 * z)] {
            pen.rect(q, 0.0, dark, None);
        }
        let k = vec2(5.0, 5.0) * z;
        for q in [r.min, pos2(r.right() - k.x, r.top()), pos2(r.left(), r.bottom() - k.y), r.max - k] {
            pen.rect(Rect::from_min_size(q, k), 0.0, mix(f, Color32::BLACK, 0.42), None);
        }
    }
}
