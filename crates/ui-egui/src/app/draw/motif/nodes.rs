//! Punkte der eigenen Designs.

use super::*;

impl Scene<'_> {
    /// Fläche und Rand eines Punkts nach der Bildidee; der Text folgt danach.
    pub(in super::super) fn motif_node(&self, pen: &mut dyn Pen, m: Motif, p: &Plate) {
        self.motif_plate(pen, m, p);
        self.small_badge(pen, m, p);
    }

    fn motif_plate(&self, pen: &mut dyn Pen, m: Motif, p: &Plate) {
        if let Motif::Office(o) = m {
            return self.office_node(pen, o, p);
        }
        if let Motif::Plan(o) = m {
            return self.plan_node(pen, o, p);
        }
        if let (Motif::Food(o), false) = (m, p.is_text()) {
            return self.food_node(pen, o, p);
        }
        if let (Motif::Animals(o), false) = (m, p.is_text()) {
            return self.animal_node(pen, o, p);
        }
        if let (Motif::Snack(o), false) = (m, p.is_text()) {
            return self.snack_node(pen, o, p);
        }
        if let (Motif::Idea(o), false) = (m, p.is_text()) {
            return self.idea_node(pen, o, p);
        }
        if let (Motif::School(o), false) = (m, p.is_text()) {
            return self.school_node(pen, o, p);
        }
        if let (Motif::World(o), false) = (m, p.is_text()) {
            return self.world_node(pen, o, p);
        }
        if let (Motif::Season(o), false) = (m, p.is_text()) {
            return self.season_node(pen, o, p);
        }
        if p.is_text() {
            return self.motif_text(pen, m, p);
        }
        let z = self.z;
        let root = p.depth == 0;
        match m {
            Motif::Metro => {
                p.fill(pen);
                p.stroke(pen);
                if let (true, Some((w, c))) = (root, p.stroke) {
                    // Umsteigebahnhof: zweiter Ring
                    closed(pen, &p.moved(vec2(0.0, 0.0), 4.5 * z), w * 0.35, c);
                }
            }
            Motif::Stars => self.star_node(pen, p),
            Motif::Drafting => {
                p.fill(pen);
                let Some((w, c)) = p.stroke else { return };
                let over = if root { 11.0 } else { 7.0 } * z;
                // Kanten laufen über die Ecken hinaus
                let r = p.r;
                for (a, b) in [(r.left_top(), r.right_top()), (r.left_bottom(), r.right_bottom())] {
                    pen.polyline(&[a - vec2(over, 0.0), b + vec2(over, 0.0)], w, c, false);
                }
                for (a, b) in [(r.left_top(), r.left_bottom()), (r.right_top(), r.right_bottom())] {
                    pen.polyline(&[a - vec2(0.0, over), b + vec2(0.0, over)], w, c, false);
                }
                if root {
                    pen.rect(r.shrink(4.0 * z), 0.0, Color32::TRANSPARENT, Some((w * 0.4, c.gamma_multiply(0.7))));
                }
            }
            Motif::Circuit => self.chip(pen, p),
            Motif::Herbarium => {
                p.fill(pen);
                p.stroke(pen);
                let Some(f) = p.fill else { return };
                let vein = mix(f, Color32::WHITE, 0.2);
                if root {
                    // Kranz aus Blättern um die Mitte
                    let c = p.r.center();
                    let (rx, ry) = (p.r.width() / 2.0, p.r.height() / 2.0);
                    for k in 0..26 {
                        let t = k as f32 / 26.0 * std::f32::consts::TAU;
                        let q = c + vec2(t.cos() * rx, t.sin() * ry) * 1.03;
                        let out = vec2(t.cos() / rx, t.sin() / ry).normalized();
                        let d = (out + normal(out) * 0.8).normalized();
                        leaf(pen, q, q + d * 15.0 * z, 4.0 * z, if k % 2 == 0 { f } else { mix(f, self.accent(0), 0.6) });
                    }
                } else {
                    let y = p.r.bottom() - p.r.height() * 0.13;
                    pen.polyline(&[pos2(p.r.left() + p.r.width() * 0.16, y), pos2(p.r.right() - p.r.width() * 0.2, y)], z, vein, false);
                }
            }
            Motif::Riso => {
                // Farbe und Umriss passen absichtlich nicht genau aufeinander
                let off = vec2(3.4, 3.8) * z;
                if let Some(f) = p.fill {
                    p.area(pen, &p.moved(off, 0.0), Color32::from_rgb(0x2a, 0x3a, 0x8c).gamma_multiply(if root { 0.9 } else { 0.28 }));
                    p.area(pen, &p.moved(vec2(0.0, 0.0), 0.0), f);
                }
                if let Some((w, c)) = p.stroke {
                    closed(pen, &p.moved(vec2(-1.8, -1.8) * z, 0.0), w, c);
                }
            }
            Motif::Kintsugi => {
                p.fill(pen);
                if let Some((w, c)) = p.stroke {
                    // Risse an den Enden, der Text bleibt frei
                    let r = p.r;
                    let k = r.height();
                    let vein = |pen: &mut dyn Pen, a: Pos2, b: Pos2, s: u32| {
                        pen.polyline(&backdrop::crack(a, b, s, 0.16), w * 0.62, c, false);
                    };
                    let q = r.left_bottom() + vec2(k * 0.3, -k * 0.36);
                    vein(pen, pos2(r.left() + k * 0.42, r.bottom()), q, 11);
                    vein(pen, q, pos2(r.left(), r.top() + k * 0.44), 23);
                    let q = r.right_top() + vec2(-k * 0.3, k * 0.34);
                    vein(pen, pos2(r.right() - k * 0.55, r.top()), q, 37);
                    vein(pen, q, pos2(r.right(), r.top() + k * 0.52), 41);
                    p.outline(pen, w * 2.4, c.gamma_multiply(0.14));
                    p.outline(pen, w, c);
                }
            }
            Motif::Folded => self.folded_node(pen, p),
            Motif::Neon => {
                p.fill(pen);
                if let Some((w, c)) = p.stroke {
                    let mut ring = p.ring.clone();
                    ring.extend(p.ring.iter().take(2).copied());
                    lines::glow(pen, &ring, w, c);
                }
            }
            Motif::Contours => {
                if root {
                    p.fill(pen);
                    p.stroke(pen);
                    closed(pen, &p.moved(vec2(0.0, 0.0), 4.0 * z), 2.0 * z, p.fill.unwrap_or(self.theme.text));
                    return;
                }
                // Wegweiser: Spitze zeigt von der Mitte weg
                let tip = 9.0 * z;
                let r = p.r;
                let mut sign = vec![r.left_top(), r.right_top(), r.right_center() + vec2(tip, 0.0), r.right_bottom(), r.left_bottom()];
                if p.left {
                    sign = vec![r.right_top(), r.right_bottom(), r.left_bottom(), r.left_center() - vec2(tip, 0.0), r.left_top()];
                }
                pen.polygon(&sign.iter().map(|q| *q + vec2(1.5, 2.5) * z).collect::<Vec<_>>(), Color32::from_black_alpha(36));
                if let Some(f) = p.fill {
                    pen.polygon(&sign, f);
                }
                if let Some((w, c)) = p.stroke {
                    closed(pen, &sign, w, c);
                }
            }
            Motif::Stitched => {
                let Some(f) = p.fill else { return };
                p.area(pen, &p.moved(vec2(1.0, 2.6) * z, 0.0), Color32::from_black_alpha(42));
                p.fill(pen);
                let mut seam = p.moved(vec2(0.0, 0.0), -4.0 * z);
                seam.extend(seam.first().copied());
                lines::stitches(pen, &seam, if root { 2.0 } else { 1.6 } * z, mix(f, Color32::WHITE, 0.68), z);
            }
            Motif::Glass => self.glass_node(pen, p),
            Motif::DeepSea => {
                if let Some((w, c)) = p.stroke {
                    p.outline(pen, w * 4.0, c.gamma_multiply(0.13));
                }
                p.fill(pen);
                p.stroke(pen);
                // Glanzlicht einer Blase
                let r = p.r;
                let k = if root { r.height() * 0.4 } else { r.height() / 2.0 - 4.0 * z };
                let c = if root { r.center() } else { pos2(r.left() + r.height() / 2.0, r.center().y) };
                let arc: Vec<Pos2> = (0..=10).map(|j| (188.0 + 6.5 * j as f32).to_radians()).map(|t| c + vec2(t.cos(), t.sin()) * k).collect();
                pen.polyline(&arc, 2.0 * z, Color32::from_white_alpha(150), false);
            }
            Motif::Pinboard => self.note(pen, p),
            Motif::Pixel => self.pixel_node(pen, p),
            // oben erledigt
            Motif::Office(_) | Motif::Plan(_) | Motif::Food(_) | Motif::Animals(_) | Motif::Snack(_) | Motif::Season(_) | Motif::Idea(_) | Motif::World(_) | Motif::School(_) => {}
        }
    }

    /// Punkte ohne Fläche: unterstrichen, markiert oder nur Text.
    fn motif_text(&self, pen: &mut dyn Pen, m: Motif, p: &Plate) {
        let z = self.z;
        if let Some(f) = p.fill {
            pen.rect(p.r, 3.0 * z, f, None);
            return;
        }
        let Some((w, c)) = p.stroke else { return };
        let (a, b) = (p.r.left_bottom(), p.r.right_bottom());
        match m {
            Motif::Drafting => {
                pen.polyline(&[a, b], w, c, false);
                for q in [a, b] {
                    pen.polyline(&[q + vec2(-3.0, 3.0) * z, q + vec2(3.0, -3.0) * z], w, c, false);
                }
            }
            // Textmarker unter dem Wort
            Motif::Riso => {
                let band = Rect::from_min_max(pos2(a.x + 3.0 * z, a.y - p.r.height() * 0.42), pos2(b.x - 2.0 * z, b.y - 2.0 * z));
                let s = 3.0 * z;
                pen.polygon(&[band.left_top() + vec2(s, 0.0), band.right_top() + vec2(s, 0.0), band.right_bottom(), band.left_bottom()], c.gamma_multiply(0.42));
            }
            _ => {}
        }
    }

    /// Mond in der Mitte, sonst Sterne mit Schein.
    fn star_node(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        if p.depth > 0 {
            p.fill(pen);
            p.stroke(pen);
            if let Some(c) = p.color() {
                // Stern auf dem Rand, der Mitte zugewandt
                let q = if p.left { p.r.right_center() } else { p.r.left_center() };
                pen.circle(q, 9.0 * z, c.gamma_multiply(0.2), None);
                sparkle(pen, q, 11.0 * z, mix(c, Color32::WHITE, 0.45));
            }
            return;
        }
        let Some(f) = p.fill else { return p.stroke(pen) };
        let c = p.r.center();
        let r = p.r.width().min(p.r.height()) / 2.0;
        for (k, a) in [(1.34, 0.06), (1.2, 0.1), (1.08, 0.2)] {
            pen.circle(c, r * k, f.gamma_multiply(a), None);
        }
        p.fill(pen);
        // Krater am Rand, der Text bleibt frei
        for (x, y, k) in [(-0.45, -0.62, 0.13), (0.1, -0.78, 0.07), (0.5, 0.62, 0.15), (-0.2, 0.72, 0.09), (0.62, -0.52, 0.08)] {
            pen.circle(c + vec2(x, y) * r, r * k, mix(f, Color32::from_rgb(0x8a, 0x6d, 0x4a), 0.24), None);
        }
    }

    /// Chip mit Beinchen und Kerbe.
    fn chip(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let r = p.r;
        let metal = self.accent(0);
        let (l, w, gap) = if p.depth == 0 { (8.0 * z, 4.0 * z, 11.0 * z) } else { (5.0 * z, 3.0 * z, 9.0 * z) };
        let n = ((r.width() - gap) / gap).floor().clamp(2.0, 60.0) as usize;
        for k in 0..n {
            let x = r.center().x + (k as f32 - (n - 1) as f32 / 2.0) * gap;
            for y in [r.top() - l / 2.0, r.bottom() + l / 2.0] {
                pen.rect(Rect::from_center_size(pos2(x, y), vec2(w, l + 1.0)), 0.6 * z, mix(metal, Color32::from_gray(0xc0), 0.35), None);
            }
        }
        p.fill(pen);
        p.stroke(pen);
        pen.circle(r.left_top() + vec2(6.5, 6.5) * z, 1.7 * z, metal, None);
        if p.depth == 0 {
            pen.rect(r.shrink(4.5 * z), 2.0 * z, Color32::TRANSPARENT, Some((0.8 * z, Color32::from_white_alpha(40))));
        }
    }

    /// Umgeschlagene Ecken bzw. Facetten.
    fn folded_node(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let Some(f) = p.fill else { return p.outline(pen, 1.4 * z, self.theme.text) };
        p.area(pen, &p.moved(vec2(2.0, 4.0) * z, 0.0), Color32::from_black_alpha(34));
        p.fill(pen);
        let r = p.r;
        let (light, dark) = (mix(f, Color32::WHITE, 0.26), mix(f, Color32::BLACK, 0.22));
        if p.depth == 0 {
            // jede Kante des Sechsecks wirft einen Falz nach innen
            let c = r.center();
            let inner = |q: Pos2| c + (q - c) * vec2(0.86, 0.74);
            let n = p.ring.len();
            for k in 0..n {
                let (a, b) = (p.ring[k], p.ring[(k + 1) % n]);
                let m = a.lerp(b, 0.5) - c;
                let lit = (-m.y / r.height() - 0.5 * m.x / r.width()).clamp(-0.6, 0.6) / 0.6;
                let tone = if lit > 0.0 { mix(f, light, lit) } else { mix(f, dark, -lit) };
                pen.polygon(&[a, b, inner(b), inner(a)], tone);
            }
            return;
        }
        let k = r.height() * 0.42;
        // Ecke rechts unten umgeschlagen, links oben ein Lichtfalz
        let e = if p.left { r.left_bottom() } else { r.right_bottom() };
        let s = if p.left { 1.0 } else { -1.0 };
        pen.polygon(&[e, e + vec2(s * k, 0.0), e - vec2(0.0, k)], self.theme.background);
        pen.polygon(&[e + vec2(s * k, 0.0), e + vec2(s * k, -k), e - vec2(0.0, k)], dark);
        let t = if p.left { r.right_top() } else { r.left_top() };
        pen.polygon(&[t, t - vec2(s * k * 0.6, 0.0), t + vec2(0.0, r.height())], light);
    }

    /// Facetten in leicht verschiedenen Tönen, gefasst in Blei.
    fn glass_node(&self, pen: &mut dyn Pen, p: &Plate) {
        let (w, lead) = p.stroke.unwrap_or((2.0 * self.z, self.theme.text));
        let r = p.r;
        if let Some(f) = p.fill {
            p.fill(pen);
            // Scheiben: schräge Schnitte über die ganze Höhe
            let k = r.height() * 0.35;
            // das Achteck der Mitte hat breite schräge Ecken
            let inset = p.radius.max(if p.depth == 0 { r.height() * 0.32 } else { 0.0 }) + w * 0.5;
            let cut = |t: f32, up: bool| {
                let x = r.left() + inset + k + (r.width() - 2.0 * (inset + k)).max(0.0) * t;
                let d = if up { k } else { -k };
                (pos2(x + d, r.top()), pos2(x - d, r.bottom()))
            };
            let cuts = [cut(0.0, true), cut(0.36, false), cut(0.68, true), cut(1.0, false)];
            for (i, v) in cuts.windows(2).enumerate() {
                let tone = [mix(f, Color32::WHITE, 0.13), mix(f, Color32::BLACK, 0.1), mix(f, Color32::WHITE, 0.07)][i];
                pen.polygon(&[v[0].0, v[1].0, v[1].1, v[0].1], tone);
            }
            for (a, b) in cuts {
                pen.polyline(&[a, b], w * 0.3, mix(f, lead, 0.55), false);
            }
        }
        p.outline(pen, w, lead);
        p.outline(pen, w * 0.2, mix(lead, Color32::WHITE, 0.35));
    }

    /// Zettel mit Schatten, Eselsohr und Nadel.
    fn note(&self, pen: &mut dyn Pen, p: &Plate) {
        let z = self.z;
        let r = p.r;
        let small = p.depth >= 2;
        let lift = if small { 1.8 } else { 3.6 } * z;
        pen.polygon(&[r.left_top() + vec2(lift, lift), r.right_top() + vec2(lift, lift), r.right_bottom() + vec2(lift * 0.6, lift * 1.5), r.left_bottom() + vec2(lift, lift * 0.9)], Color32::from_black_alpha(44));
        p.fill(pen);
        let Some(f) = p.fill else { return p.outline(pen, z, self.theme.text) };
        if small {
            return;
        }
        // Klebestreifen oben etwas dunkler
        pen.rect(Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * 0.16)), 0.0, mix(f, Color32::BLACK, 0.06), None);
        let k = r.height() * 0.24;
        let e = r.right_bottom();
        pen.polygon(&[e - vec2(k, 0.0), e - vec2(k * 0.9, k * 0.9), e - vec2(0.0, k)], mix(f, Color32::BLACK, 0.16));
        // Nadel
        let q = pos2(r.center().x, r.top() + 1.0 * z);
        let pin = Color32::from_rgb(0xd0, 0x30, 0x2b);
        let s = if p.depth == 0 { 6.0 } else { 4.6 } * z;
        pen.circle(q + vec2(s * 0.5, s * 0.7), s, Color32::from_black_alpha(56), None);
        pen.circle(q, s, pin, None);
        pen.circle(q, s * 0.6, mix(pin, Color32::WHITE, 0.18), None);
        pen.circle(q - vec2(s, s) * 0.32, s * 0.24, Color32::from_white_alpha(210), None);
    }

    /// Stufige Ecken, harte Kanten.
    fn pixel_node(&self, pen: &mut dyn Pen, p: &Plate) {
        let (w, ink) = p.stroke.unwrap_or((2.0 * self.z, self.theme.text));
        let r = p.r;
        // Kreuz aus zwei Rechtecken: die Ecken fehlen um eine Pixelbreite
        let cross = |pen: &mut dyn Pen, r: Rect, k: f32, c: Color32| {
            pen.rect(r.shrink2(vec2(k, 0.0)), 0.0, c, None);
            pen.rect(r.shrink2(vec2(0.0, k)), 0.0, c, None);
        };
        cross(pen, r.translate(vec2(w, w)), w, ink.gamma_multiply(0.3));
        cross(pen, r, w, ink);
        let f = p.fill.unwrap_or(self.theme.background);
        let q = r.shrink(w);
        pen.rect(q, 0.0, f, None);
        if p.depth < 2 && p.fill.is_some() {
            // Licht oben, Schatten unten
            pen.rect(Rect::from_min_max(q.min, pos2(q.right(), q.top() + w * 0.8)), 0.0, mix(f, Color32::WHITE, 0.45), None);
            pen.rect(Rect::from_min_max(pos2(q.left(), q.bottom() - w * 0.8), q.max), 0.0, mix(f, Color32::BLACK, 0.2), None);
        }
    }
}
