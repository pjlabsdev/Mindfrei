//! Weitere Symbole: Gesichter, Personen, Flaggen und Sonstiges (Fortsetzung von `paint_icon`).

use super::*;

/// Weitere Symbole: Gesichter, Personen, Flaggen und Sonstiges (Fortsetzung von `paint_icon`).
pub(super) fn paint_icon_more(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    match name {
        "smiley-laugh" | "smiley-surprise" | "smiley-angry" => {
            let col = match name {
                "smiley-laugh" => hex(0x2BA471),
                "smiley-surprise" => hex(0x2F7DD1),
                _ => hex(0xD9480F),
            };
            pen.circle(c, r, col, None);
            pen.circle(pt(5.8, 6.0), s * 0.07, white, None);
            pen.circle(pt(10.2, 6.0), s * 0.07, white, None);
            match name {
                "smiley-laugh" => {
                    let mut m = vec![pt(4.0, 8.8)];
                    for j in 0..=8 {
                        let a = std::f32::consts::PI * j as f32 / 8.0;
                        m.push(pt(8.0 + 4.0 * a.cos(), 8.8 + 3.6 * a.sin()));
                    }
                    pen.polygon(&m, white);
                }
                "smiley-surprise" => pen.circle(pt(8.0, 11.0), s * 0.14, white, None),
                _ => {
                    pen.polyline(&[pt(3.8, 3.6), pt(7.0, 5.0)], w, white, false);
                    pen.polyline(&[pt(12.2, 3.6), pt(9.0, 5.0)], w, white, false);
                    pen.polyline(&[pt(5.0, 12.0), pt(8.0, 10.0), pt(11.0, 12.0)], w, white, false);
                }
            }
        }
        "female1" => {
            pen.circle(pt(8.0, 4.6), s * 0.19, hex(0xE0569B), None);
            pen.polygon(&[pt(8.0, 7.5), pt(13.5, 15.0), pt(2.5, 15.0)], hex(0xE0569B));
        }
        "group" => {
            let back = hex(0x8AA9CC);
            pen.circle(pt(4.0, 4.5), s * 0.15, back, None);
            pen.circle(pt(12.0, 4.5), s * 0.15, back, None);
            pen.polygon(&[pt(0.5, 12.0), pt(1.5, 7.8), pt(6.5, 7.8), pt(7.5, 12.0)], back);
            pen.polygon(&[pt(8.5, 12.0), pt(9.5, 7.8), pt(14.5, 7.8), pt(15.5, 12.0)], back);
            pen.circle(pt(8.0, 6.6), s * 0.18, hex(0x2F7DD1), None);
            pen.polygon(&[pt(3.5, 15.5), pt(5.0, 10.5), pt(11.0, 10.5), pt(12.5, 15.5)], hex(0x2F7DD1));
        }
        "phone" => {
            let col = hex(0x5A6B7D);
            pen.rect(Rect::from_min_max(pt(4.0, 1.0), pt(12.0, 15.0)), s * 0.1, col, None);
            pen.rect(Rect::from_min_max(pt(5.3, 2.8), pt(10.7, 11.5)), 0.5, white, None);
            pen.circle(pt(8.0, 13.2), s * 0.06, white, None);
        }
        "home" => {
            let col = hex(0xD9480F);
            pen.polygon(&[pt(8.0, 1.0), pt(15.5, 8.0), pt(0.5, 8.0)], col);
            pen.rect(Rect::from_min_max(pt(2.8, 7.5), pt(13.2, 15.0)), 0.5, hex(0x5A6B7D), None);
            pen.rect(Rect::from_min_max(pt(6.6, 10.0), pt(9.4, 15.0)), 0.5, white, None);
        }
        "pencil" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(5.8, 4.0), rot(10.2, 4.0), rot(10.2, 12.0), rot(5.8, 12.0)], hex(0xF2B01E));
            pen.polygon(&[rot(5.8, 1.0), rot(10.2, 1.0), rot(10.2, 3.6), rot(5.8, 3.6)], hex(0xE0569B));
            pen.polygon(&[rot(5.8, 12.0), rot(10.2, 12.0), rot(8.0, 15.8)], hex(0x5A4632));
        }
        "password" => {
            let col = hex(0xC99A1A);
            pen.circle(pt(4.8, 8.0), s * 0.23, col, None);
            pen.circle(pt(4.8, 8.0), s * 0.09, white, None);
            pen.rect(Rect::from_min_max(pt(7.5, 7.0), pt(15.0, 9.0)), 0.3, col, None);
            pen.rect(Rect::from_min_max(pt(11.0, 9.0), pt(12.5, 12.0)), 0.3, col, None);
            pen.rect(Rect::from_min_max(pt(13.5, 9.0), pt(15.0, 11.0)), 0.3, col, None);
        }
        "encrypted" => {
            let dark = hex(0x5A6B7D);
            let mut arc = Vec::new();
            for j in 0..=10 {
                let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                arc.push(pt(8.0 + 3.6 * a.cos(), 6.8 + 4.6 * a.sin()));
            }
            arc.insert(0, pt(4.4, 7.5));
            arc.push(pt(11.6, 7.5));
            pen.polyline(&arc, w * 1.3, dark, false);
            pen.rect(Rect::from_min_max(pt(2.0, 7.0), pt(14.0, 15.0)), s * 0.08, hex(0xF2B01E), None);
            pen.circle(pt(8.0, 10.4), s * 0.08, dark, None);
            pen.rect(Rect::from_min_max(pt(7.4, 10.4), pt(8.6, 13.0)), 0.2, dark, None);
        }
        "money" => {
            let col = hex(0x2BA471);
            pen.rect(Rect::from_min_max(pt(0.5, 3.5), pt(15.5, 12.5)), s * 0.06, col, None);
            pen.circle(c, s * 0.17, white, None);
            pen.circle(c, s * 0.09, col, None);
        }
        "bell" => {
            let col = hex(0xF2B01E);
            pen.circle(pt(8.0, 6.5), s * 0.28, col, None);
            pen.polygon(&[pt(3.5, 6.5), pt(12.5, 6.5), pt(14.0, 12.5), pt(2.0, 12.5)], col);
            pen.circle(pt(8.0, 14.0), s * 0.11, hex(0x8A6A10), None);
        }
        "pin" => {
            let col = hex(0xE5484D);
            pen.polygon(&[pt(3.2, 7.0), pt(12.8, 7.0), pt(8.0, 15.5)], col);
            pen.circle(pt(8.0, 6.0), s * 0.31, col, None);
            pen.circle(pt(8.0, 6.0), s * 0.12, white, None);
        }
        "target" => {
            let col = hex(0xE5484D);
            pen.circle(c, r, col, None);
            pen.circle(c, r * 0.68, white, None);
            pen.circle(c, r * 0.4, col, None);
        }
        "trophy" => {
            let col = hex(0xF2B01E);
            pen.circle(pt(3.2, 5.0), s * 0.15, Color32::TRANSPARENT, Some((w, col)));
            pen.circle(pt(12.8, 5.0), s * 0.15, Color32::TRANSPARENT, Some((w, col)));
            pen.polygon(&[pt(3.5, 1.5), pt(12.5, 1.5), pt(11.0, 8.5), pt(5.0, 8.5)], col);
            pen.circle(pt(8.0, 7.5), s * 0.19, col, None);
            pen.rect(Rect::from_min_max(pt(7.0, 9.0), pt(9.0, 12.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(4.0, 12.5), pt(12.0, 15.0)), 0.8, hex(0x8A6A10), None);
        }
        "launch" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(6.0, 10.5), rot(3.0, 14.0), rot(6.0, 14.0)], hex(0xE5484D));
            pen.polygon(&[rot(10.0, 10.5), rot(13.0, 14.0), rot(10.0, 14.0)], hex(0xE5484D));
            pen.polygon(&[rot(6.5, 13.5), rot(9.5, 13.5), rot(8.0, 16.0)], hex(0xF2811D));
            pen.polygon(&[rot(6.0, 4.5), rot(10.0, 4.5), rot(10.0, 13.5), rot(6.0, 13.5)], hex(0x9AA3AD));
            pen.polygon(&[rot(8.0, 0.0), rot(10.0, 4.6), rot(6.0, 4.6)], hex(0xE5484D));
            pen.circle(rot(8.0, 7.5), s * 0.09, hex(0x2F7DD1), None);
        }
        n if n.starts_with("ind-") => paint_industry(pen, n, c, s),
        n if n.starts_with("safe-") => paint_safety(pen, n, c, s),
        "yes" => {
            pen.circle(c, r, hex(0xE5484D), None);
            pen.text(c, Align2::CENTER_CENTER, "!", s * 0.75, true, white);
        }
        "help" => {
            pen.circle(c, r, hex(0x2F7DD1), None);
            pen.text(c, Align2::CENTER_CENTER, "?", s * 0.72, true, white);
        }
        "idea" => {
            pen.circle(pt(8.0, 6.5), r * 0.72, hex(0xF2C230), None);
            pen.rect(Rect::from_min_max(pt(6.0, 11.0), pt(10.0, 14.5)), 1.0, hex(0x8A8A8A), None);
        }
        "button_ok" => {
            pen.circle(c, r, hex(0x2BA471), None);
            pen.polyline(&[pt(4.5, 8.5), pt(7.0, 11.0), pt(11.5, 5.5)], w * 1.3, white, false);
        }
        "button_cancel" => {
            pen.circle(c, r, hex(0xE5484D), None);
            pen.polyline(&[pt(5.0, 5.0), pt(11.0, 11.0)], w * 1.3, white, false);
            pen.polyline(&[pt(11.0, 5.0), pt(5.0, 11.0)], w * 1.3, white, false);
        }
        "messagebox_warning" => {
            pen.polygon(&[pt(8.0, 1.5), pt(15.0, 14.5), pt(1.0, 14.5)], hex(0xF2C230));
            pen.text(pt(8.0, 9.8), Align2::CENTER_CENTER, "!", s * 0.6, true, hex(0x333333));
        }
        "stop-sign" => {
            let pts: Vec<Pos2> = (0..8)
                .map(|k| {
                    let a = std::f32::consts::TAU * (k as f32 + 0.5) / 8.0;
                    pos2(c.x + r * a.cos(), c.y + r * a.sin())
                })
                .collect();
            pen.polygon(&pts, hex(0xD63B3B));
            pen.polyline(&[pt(4.5, 8.0), pt(11.5, 8.0)], w * 1.4, white, false);
        }
        "bookmark" => {
            for piece in star_pieces(c, r) {
                pen.polygon(&piece, hex(0xF2C230));
            }
        }
        "smiley-good" | "smiley-neutral" | "smily_bad" => {
            let col = match name {
                "smiley-good" => hex(0x2BA471),
                "smiley-neutral" => hex(0xE8B923),
                _ => hex(0xE5484D),
            };
            pen.circle(c, r, col, None);
            pen.circle(pt(5.8, 6.3), s * 0.07, white, None);
            pen.circle(pt(10.2, 6.3), s * 0.07, white, None);
            let mouth = match name {
                "smiley-good" => vec![pt(5.0, 9.5), pt(8.0, 11.8), pt(11.0, 9.5)],
                "smiley-neutral" => vec![pt(5.0, 10.5), pt(11.0, 10.5)],
                _ => vec![pt(5.0, 11.5), pt(8.0, 9.5), pt(11.0, 11.5)],
            };
            pen.polyline(&mouth, w, white, false);
        }
        "calendar" => {
            pen.rect(Rect::from_min_max(pt(2.0, 3.0), pt(14.0, 14.5)), 1.5, white, Some((w, hex(0x5A6B7D))));
            pen.rect(Rect::from_min_max(pt(2.0, 3.0), pt(14.0, 6.5)), 1.5, hex(0xE5484D), None);
        }
        "clock" => {
            pen.circle(c, r, white, Some((w, hex(0x5A6B7D))));
            pen.polyline(&[pt(8.0, 4.0), pt(8.0, 8.0), pt(11.0, 10.0)], w, hex(0x5A6B7D), false);
        }
        "male1" => {
            pen.circle(pt(8.0, 5.0), s * 0.19, hex(0x2F7DD1), None);
            pen.polygon(&[pt(3.0, 15.0), pt(4.5, 10.0), pt(11.5, 10.0), pt(13.0, 15.0)], hex(0x2F7DD1));
        }
        "attach" => {
            pen.polyline(&[pt(10.5, 4.0), pt(10.5, 11.5), pt(8.0, 14.0), pt(5.5, 11.5), pt(5.5, 3.5), pt(7.5, 1.5), pt(9.0, 3.0), pt(9.0, 11.0)], w, hex(0x5A6B7D), false);
        }
        "Mail" => {
            pen.rect(Rect::from_min_max(pt(1.5, 4.0), pt(14.5, 13.0)), 1.0, white, Some((w, hex(0x2F7DD1))));
            pen.polyline(&[pt(1.5, 4.5), pt(8.0, 9.5), pt(14.5, 4.5)], w, hex(0x2F7DD1), false);
        }
        "list" => {
            for y in [4.0, 8.0, 12.0] {
                pen.circle(pt(3.0, y), s * 0.07, hex(0x5A6B7D), None);
                pen.polyline(&[pt(5.5, y), pt(14.0, y)], w, hex(0x5A6B7D), false);
            }
        }
        _ => {
            pen.circle(c, r * 0.8, Color32::TRANSPARENT, Some((w, hex(0x8A8A8A))));
        }
    }
}
