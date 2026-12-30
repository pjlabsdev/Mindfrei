//! Papier und Bücher: Wochenplaner, Klassenbuch, korrigiertes Blatt und Heft.

use super::*;

impl Scene<'_> {
    /// Wochenplaner: Kopf mit Spirale, Reiter in den Farben der Fächer.
    pub(super) fn planner(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let page = wider(p.r, z, 10.0, 30.0, 10.0, 12.0);
        let n = ((page.height() / (24.0 * z)) as usize).clamp(3, 7);
        let step = (page.height() - 34.0 * z) / n as f32;
        for k in 0..n {
            let y = page.top() + 26.0 * z + step * k as f32;
            pen.rect(Rect::from_min_max(pos2(page.right() - 8.0 * z, y), pos2(page.right() + 13.0 * z, y + step - 3.0 * z)), 4.0 * z, self.hue(k + 1), None);
        }
        pen.rect(page.translate(vec2(0.0, 4.0 * z)), 8.0 * z, h(0xc9d3db), None);
        pen.rect(page.translate(vec2(0.0, 2.0 * z)), 8.0 * z, h(0xe6ecf0), None);
        pen.rect(page, 8.0 * z, f, Some((1.0 * z, h(0xc4d0d9))));
        let head = Rect::from_min_max(page.min, pos2(page.right(), page.top() + 22.0 * z));
        let blue = self.hue(0);
        pen.rect(head, 8.0 * z, blue, None);
        pen.rect(Rect::from_min_max(pos2(head.left(), head.center().y), head.max), 0.0, blue, None);
        let rings = ((head.width() / (17.0 * z)).round() as i32).clamp(4, 60);
        for k in 0..rings {
            let x = head.left() + head.width() * (k as f32 + 0.5) / rings as f32;
            pen.circle(pos2(x, head.top() + 9.0 * z), 3.0 * z, mix(blue, Color32::BLACK, 0.45), None);
            pen.polyline(&[pos2(x, head.top() + 9.0 * z), pos2(x, head.top() - 7.0 * z)], 3.0 * z, h(0x9aa9b4), false);
            pen.polyline(&[pos2(x - 0.6 * z, head.top() + 7.0 * z), pos2(x - 0.6 * z, head.top() - 6.0 * z)], 1.0 * z, h(0xe9eff3), false);
        }
    }

    /// Klassenbuch: Ledereinband mit Goldrahmen, Ecken, Buchrücken und Lesezeichen.
    pub(super) fn register(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let gold = h(0xd9ae55);
        let book = wider(p.r, z, 30.0, 14.0, 14.0, 14.0);
        // Lesezeichen
        let x = book.right() - 40.0 * z;
        pen.fill_shape(&[pos2(x, book.bottom()), pos2(x + 13.0 * z, book.bottom()), pos2(x + 13.0 * z, book.bottom() + 34.0 * z), pos2(x + 6.5 * z, book.bottom() + 26.0 * z), pos2(x, book.bottom() + 34.0 * z)], h(0xd8413f));
        pen.rect(wider(book, z, 0.0, 0.0, 5.0, 7.0), 7.0 * z, mix(f, Color32::BLACK, 0.4), None);
        let paper = wider(book, z, -8.0, -3.0, 2.0, 4.0);
        pen.rect(paper, 2.0 * z, h(0xf7ecd2), None);
        for k in 0..3 {
            let y = book.bottom() + (0.6 + 1.2 * k as f32) * z;
            pen.polyline(&[pos2(paper.left(), y), pos2(paper.right(), y)], 0.5 * z, h(0xc9b98f), false);
        }
        pen.rect(book, 7.0 * z, f, None);
        let spine = Rect::from_min_max(book.min, pos2(book.left() + 20.0 * z, book.bottom()));
        pen.rect(spine, 7.0 * z, mix(f, Color32::BLACK, 0.26), None);
        for t in [0.16, 0.24, 0.76, 0.84] {
            let y = spine.top() + spine.height() * t;
            pen.polyline(&[pos2(spine.left(), y), pos2(spine.right(), y)], 1.8 * z, gold, false);
        }
        let inner = Rect::from_min_max(pos2(spine.right() + 5.0 * z, book.top() + 6.0 * z), book.max - vec2(6.0, 6.0) * z);
        pen.rect(inner, 3.0 * z, Color32::TRANSPARENT, Some((1.4 * z, gold)));
        pen.rect(inner.shrink(3.4 * z), 2.0 * z, Color32::TRANSPARENT, Some((0.7 * z, gold)));
        // Metallecken außen
        for (c, y) in [(book.right_top(), 1.0), (book.right_bottom(), -1.0)] {
            pen.fill_shape(&[c, c + vec2(-17.0, 0.0) * z, c + vec2(0.0, 17.0 * y) * z], gold);
            pen.circle(c + vec2(-4.6, 4.6 * y) * z, 1.5 * z, h(0x8a6420), None);
        }
    }

    /// Korrigiertes Blatt: rote Haken und Kringel, Note im Kreis, Rotstift.
    pub(super) fn marked_sheet(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let red = self.hue(0);
        let page = wider(p.r, z, 26.0, 18.0, 18.0, 18.0);
        let under = |d: f32| -> Vec<Pos2> { [page.left_top(), page.right_top(), page.right_bottom(), page.left_bottom()].iter().map(|q| page.center() + egui::emath::Rot2::from_angle(d) * (*q - page.center())).collect() };
        pen.polygon(&under(0.03), h(0xdfe3ea));
        pen.polygon(&under(-0.022), h(0xeceff4));
        let fold = 17.0 * z;
        let (rt, edge) = (page.right_top(), h(0xc6cfdc));
        let sheet = [page.left_top(), rt - vec2(fold, 0.0), rt + vec2(0.0, fold), page.right_bottom(), page.left_bottom()];
        pen.fill_shape(&sheet, f);
        closed(pen, &sheet, 1.0 * z, edge);
        // Linien oben und unten, der Text bleibt frei
        for y in [page.top() + 11.0 * z, page.bottom() - 11.0 * z] {
            pen.polyline(&[pos2(page.left() + 24.0 * z, y), pos2(page.right() - 22.0 * z, y)], 0.8 * z, h(0xbdd0ec), false);
        }
        let x = page.left() + 19.0 * z;
        pen.polyline(&[pos2(x, page.top()), pos2(x, page.bottom())], 1.2 * z, h(0xf0a9a2), false);
        pen.fill_shape(&[rt - vec2(fold, 0.0), rt + vec2(0.0, fold), rt + vec2(-fold, fold)], edge);
        for t in [0.34, 0.66] {
            let i = &mut Ink { pen, c: pos2(page.left() + 9.5 * z, page.top() + page.height() * t), r: 6.0 * z };
            i.line(red, 0.34, &[(-0.8, 0.0), (-0.2, 0.7), (0.9, -0.9)]);
        }
        // Note im Kringel
        let c = page.right_bottom() + vec2(-3.0, -1.0) * z;
        pen.circle(c, 15.0 * z, f, None);
        let i = &mut Ink { pen, c, r: 15.0 * z };
        let turn: Vec<Pos2> = (0..=44).map(|k| k as f32 / 44.0).map(|t| i.c + dir(t * 7.4 - 1.2) * i.r * (0.94 + 0.12 * t)).collect();
        i.pen.polyline(&turn, 2.0 * z, red, false);
        i.line(red, 0.17, &[(-0.32, -0.16), (0.1, -0.52), (0.1, 0.52)]);
        // Rotstift liegt links unten an
        let a = page.left_bottom() + vec2(2.0, 17.0) * z;
        let d = dir(-0.13);
        let pencil = |v: &[(f32, f32)]| put(a, d, z, v);
        pen.polygon(&pencil(&[(12.0, -4.5), (74.0, -4.5), (74.0, 4.5), (12.0, 4.5)]), red);
        pen.polygon(&pencil(&[(12.0, -4.5), (74.0, -4.5), (74.0, -1.5), (12.0, -1.5)]), mix(red, Color32::WHITE, 0.35));
        pen.polygon(&pencil(&[(12.0, -4.5), (12.0, 4.5), (0.0, 0.0)]), h(0xf1d3a9));
        pen.polygon(&pencil(&[(4.0, -1.5), (4.0, 1.5), (0.0, 0.0)]), red);
        pen.polygon(&pencil(&[(74.0, -4.5), (80.0, -4.5), (80.0, 4.5), (74.0, 4.5)]), mix(red, Color32::BLACK, 0.4));
    }

    /// Schulheft: Umschlag mit Schild, der Text steht auf dem Schild.
    pub(super) fn notebook(&self, pen: &mut dyn Pen, p: &Plate) {
        let (z, f) = (self.z, self.center_fill(p));
        let blue = self.hue(0);
        let book = wider(p.r, z, 34.0, 38.0, 22.0, 38.0);
        pen.rect(book.translate(vec2(4.0, 5.0) * z), 8.0 * z, h(0xd3dae6), None);
        pen.rect(wider(book, z, 0.0, -2.0, 3.0, 2.0), 7.0 * z, h(0xfdfdfa), Some((0.8 * z, h(0xc3cde0))));
        pen.rect(book, 8.0 * z, blue, None);
        let x = book.left() + 13.0 * z;
        pen.rect(Rect::from_min_max(book.min, pos2(x, book.bottom())), 7.0 * z, mix(blue, Color32::BLACK, 0.28), None);
        for t in [0.3, 0.7] {
            let y = book.top() + book.height() * t;
            pen.polyline(&[pos2(x, y - 7.0 * z), pos2(x, y + 7.0 * z)], 1.8 * z, h(0xdfe6ee), false);
        }
        // Umschlagmuster: Punkte und ein Stern
        let light = mix(blue, Color32::WHITE, 0.22);
        let n = ((book.width() / (26.0 * z)) as i32).clamp(3, 40);
        for k in 0..n {
            let x = book.left() + 26.0 * z + (book.width() - 36.0 * z) * k as f32 / (n - 1) as f32;
            for y in [book.top() + 10.0 * z, book.bottom() - 10.0 * z] {
                pen.circle(pos2(x, y + if k % 2 == 0 { 2.6 } else { -2.6 } * z), 2.6 * z, light, None);
            }
        }
        let label = wider(p.r, z, 8.0, 17.0, 8.0, 17.0);
        pen.rect(label, 6.0 * z, f, Some((1.6 * z, self.hue(3))));
        for y in [label.top() + 12.0 * z, label.bottom() - 12.0 * z] {
            pen.polyline(&[pos2(label.left() + 12.0 * z, y), pos2(label.right() - 12.0 * z, y)], 0.9 * z, h(0xb9c8ea), false);
        }
    }
}
