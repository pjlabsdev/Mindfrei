//! Zeichnen der Symbole.

use super::*;

/// Zeichnet ein Symbol mittig auf `c` mit Durchmesser `s`.
pub fn paint_icon(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    match name {
        n if n.starts_with("full-") => {
            let i: usize = n[5..].parse().unwrap_or(1);
            pen.circle(c, r, hex(PRIO[(i.max(1) - 1) % PRIO.len()]), None);
            pen.text(c, Align2::CENTER_CENTER, &i.to_string(), if i >= 10 { s * 0.55 } else { s * 0.68 }, true, white);
        }
        "todo-open" | "todo-done" => {
            let b = Rect::from_center_size(c, vec2(s * 0.8, s * 0.8));
            if name == "todo-done" {
                pen.rect(b, s * 0.14, hex(0x2BA471), None);
                pen.polyline(&[pt(4.6, 8.3), pt(7.0, 10.8), pt(11.6, 5.6)], w * 1.3, white, false);
            } else {
                pen.rect(b, s * 0.14, white, Some((w, hex(0x8A94A6))));
            }
        }
        n if n.starts_with("month-") || n.starts_with("day-") => {
            let k: usize = n.rsplit('-').next().and_then(|x| x.parse().ok()).unwrap_or(1);
            let month = n.starts_with("month-");
            let label = if month {
                const M: [&str; 12] = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
                crate::i18n::trc("Monat", M[(k.max(1) - 1) % 12])
            } else {
                const D: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
                crate::i18n::trc("Wochentag", D[(k.max(1) - 1) % 7])
            };
            let col = if month { hex(0x2BA471) } else if k >= 6 { hex(0xE5484D) } else { hex(0xF2811D) };
            let b = Rect::from_center_size(c, vec2(s, s));
            pen.rect(b, s * 0.2, col, None);
            pen.rect(Rect::from_min_size(b.min, vec2(s, s * 0.18)), s * 0.1, mix(col, Color32::BLACK, 0.2), None);
            let fs = if label.chars().count() > 2 { s * 0.4 } else { s * 0.5 };
            pen.text(pos2(c.x, c.y + s * 0.07), Align2::CENTER_CENTER, label, fs, true, white);
        }
        n if n.starts_with("avatar-") => {
            let k: usize = n[7..].parse().unwrap_or(1);
            pen.circle(c, r, hex(AVATAR[(k.max(1) - 1) % AVATAR.len()]), None);
            pen.circle(pt(8.0, 6.0), s * 0.17, white, None);
            let body: Vec<Pos2> = (0..=12).map(|i| {
                let a = std::f32::consts::PI + std::f32::consts::PI * i as f32 / 12.0;
                pt(8.0 + 4.6 * a.cos(), 13.4 + 4.0 * a.sin())
            }).collect();
            pen.polygon(&body, white);
        }
        n if n.ends_with('%') => {
            let p: f32 = n.trim_end_matches('%').parse().unwrap_or(0.0);
            let col = hex(0x2BA471);
            pen.circle(c, r, white, Some((w, col)));
            if p >= 100.0 {
                pen.circle(c, r - w, col, None);
                pen.polyline(&[pt(4.5, 8.5), pt(7.0, 11.0), pt(11.5, 5.5)], w * 1.2, white, false);
            } else if p > 0.0 {
                let a1 = std::f32::consts::TAU * p / 100.0;
                let mut pts = vec![c];
                let steps = (p / 5.0).max(2.0) as usize;
                for k in 0..=steps {
                    let a = -std::f32::consts::FRAC_PI_2 + a1 * k as f32 / steps as f32;
                    pts.push(pos2(c.x + (r - w * 1.5) * a.cos(), c.y + (r - w * 1.5) * a.sin()));
                }
                // konvexe Teilstücke zeichnen
                for k in 1..pts.len() - 1 {
                    pen.polygon(&[c, pts[k], pts[k + 1]], col);
                }
            }
        }
        n if n.starts_with("flag") => {
            let col = match n {
                "flag-orange" => hex(0xF2811D),
                "flag-yellow" => hex(0xE8B923),
                "flag-green" => hex(0x2BA471),
                "flag-blue" => hex(0x2F7DD1),
                "flag-pink" => hex(0xE0569B),
                "flag-purple" => hex(0x8E6BD8),
                "flag-black" => hex(0x333333),
                _ => hex(0xE5484D),
            };
            pen.polyline(&[pt(4.0, 15.0), pt(4.0, 2.0)], w, hex(0x555555), false);
            pen.polygon(&[pt(4.0, 2.5), pt(13.5, 5.5), pt(4.0, 9.0)], col);
        }
        n if n.starts_with("arrow-") => {
            let gray = n.starts_with("arrow-gray-");
            let dir = n.trim_start_matches("arrow-gray-").trim_start_matches("arrow-");
            let (deg, col) = match dir {
                "up" => (0.0, 0x2BA471),
                "up-right" => (45.0, 0x8DBF3F),
                "right" => (90.0, 0xE8B923),
                "down-right" => (135.0, 0xF2811D),
                _ => (180.0, 0xE5484D),
            };
            let col = if gray { hex(0x7D8790) } else { hex(col) };
            let rot = rotator(c, s, deg);
            pen.polygon(&[rot(8.0, 1.0), rot(14.5, 8.0), rot(1.5, 8.0)], col);
            pen.polygon(&[rot(5.6, 7.5), rot(10.4, 7.5), rot(10.4, 15.0), rot(5.6, 15.0)], col);
        }
        "trend-up" => pen.polygon(&[pt(8.0, 2.5), pt(14.5, 13.0), pt(1.5, 13.0)], hex(0x2BA471)),
        "trend-down" => pen.polygon(&[pt(1.5, 3.0), pt(14.5, 3.0), pt(8.0, 13.5)], hex(0xE5484D)),
        "trend-flat" => pen.rect(Rect::from_min_max(pt(2.0, 6.0), pt(14.0, 10.0)), 1.0, hex(0xE8B923), None),
        n if n.starts_with("light-") || n.starts_with("dot-") => {
            let col = match n {
                "light-green" => 0x2BA471,
                "light-yellow" => 0xF2C230,
                "light-red" | "dot-red" => 0xE5484D,
                "dot-pink" => 0xF0959A,
                "dot-gray" => 0x9AA3AD,
                _ => 0x2E2E2E,
            };
            // Punkte etwas kleiner als Ampellichter, damit beide Sätze unterscheidbar bleiben
            pen.circle(c, if n.starts_with("dot-") { r * 0.84 } else { r * 0.94 }, hex(col), None);
        }
        n if n.starts_with("lamp-") => {
            let col = match n {
                "lamp-green" => 0x2BA471,
                "lamp-yellow" => 0xF2C230,
                _ => 0xE5484D,
            };
            pen.circle(c, r, hex(0x2E2E2E), None);
            pen.circle(c, r * 0.68, hex(col), None);
        }
        "sign-green" => pen.circle(c, r, hex(0x2BA471), None),
        "sign-yellow" => pen.polygon(&[pt(8.0, 1.5), pt(15.0, 14.0), pt(1.0, 14.0)], hex(0xF2C230)),
        "sign-red" => pen.polygon(&[pt(8.0, 0.8), pt(15.2, 8.0), pt(8.0, 15.2), pt(0.8, 8.0)], hex(0xE5484D)),
        "circle-exclaim" | "info" => {
            let (col, ch) = if name == "info" { (0x2F7DD1, "i") } else { (0xE8A317, "!") };
            pen.circle(c, r, hex(col), None);
            pen.text(c, Align2::CENTER_CENTER, ch, s * 0.72, true, white);
        }
        "mark-check" => pen.polyline(&[pt(2.0, 8.5), pt(6.0, 12.8), pt(14.0, 3.2)], w * 2.0, hex(0x2BA471), false),
        "mark-cross" => {
            pen.polyline(&[pt(3.0, 3.0), pt(13.0, 13.0)], w * 2.0, hex(0xE5484D), false);
            pen.polyline(&[pt(13.0, 3.0), pt(3.0, 13.0)], w * 2.0, hex(0xE5484D), false);
        }
        "mark-exclaim" => {
            let col = hex(0xE8A317);
            pen.polygon(&[pt(6.2, 1.0), pt(9.8, 1.0), pt(9.0, 10.5), pt(7.0, 10.5)], col);
            pen.circle(pt(8.0, 13.6), s * 0.12, col, None);
        }
        "star-empty" | "star-half" | "star-full" => {
            let gold = hex(0xF2B01E);
            let pts = star_points(c, r);
            if name != "star-empty" {
                for piece in star_pieces(c, r) {
                    let piece = if name == "star-half" { clip_left(&piece, c.x) } else { piece };
                    if piece.len() >= 3 {
                        pen.polygon(&piece, gold);
                    }
                }
            }
            let mut ring = pts.clone();
            ring.push(pts[0]);
            pen.polyline(&ring, w * 0.8, gold, false);
        }
        n if n.starts_with("star-") => {
            let col = match n {
                "star-red" => 0xE5484D,
                "star-orange" => 0xF2811D,
                "star-green" => 0x2BA471,
                "star-blue" => 0x2F7DD1,
                _ => 0x8E6BD8,
            };
            for piece in star_pieces(c, r) {
                pen.polygon(&piece, hex(col));
            }
        }
        n if n.starts_with("bars-") => {
            let k: usize = n[5..].parse().unwrap_or(0);
            for i in 0..4 {
                let x = 1.5 + i as f32 * 3.6;
                let top = 11.0 - i as f32 * 3.0;
                let col = if i < k { hex(0x2F7DD1) } else { hex(0xC5CCD4) };
                pen.rect(Rect::from_min_max(pt(x, top), pt(x + 2.6, 15.0)), 0.5, col, None);
            }
        }
        n if n.starts_with("quarter-") => {
            let k: usize = n[8..].parse().unwrap_or(0);
            let dark = hex(0x3F4A55);
            pen.circle(c, r, white, Some((w, dark)));
            if k >= 4 {
                pen.circle(c, r, dark, None);
            } else {
                // je Viertel ein konvexes Tortenstück
                let rr = r - w * 0.5;
                for q in 0..k {
                    let mut wedge = vec![c];
                    for j in 0..=6 {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_2 * (q as f32 + j as f32 / 6.0);
                        wedge.push(pos2(c.x + rr * a.cos(), c.y + rr * a.sin()));
                    }
                    pen.polygon(&wedge, dark);
                }
            }
        }
        n if n.starts_with("boxes-") => {
            let k: usize = n[6..].parse().unwrap_or(0);
            for (i, (x, y)) in [(1.5, 1.5), (8.5, 1.5), (1.5, 8.5), (8.5, 8.5)].into_iter().enumerate() {
                let r = Rect::from_min_max(pt(x, y), pt(x + 6.0, y + 6.0));
                if i < k {
                    pen.rect(r, 1.0, hex(0x2F7DD1), None);
                } else {
                    pen.rect(r, 1.0, white, Some((w * 0.7, hex(0x9AA3AD))));
                }
            }
        }
        "heart" => {
            let col = hex(0xE5484D);
            pen.circle(pt(5.0, 5.8), s * 0.24, col, None);
            pen.circle(pt(11.0, 5.8), s * 0.24, col, None);
            pen.polygon(&[pt(1.35, 7.0), pt(14.65, 7.0), pt(8.0, 14.5)], col);
        }
        "lightning" => {
            let col = hex(0xF2A81D);
            pen.polygon(&[pt(10.5, 0.8), pt(3.0, 9.2), pt(9.2, 9.2)], col);
            pen.polygon(&[pt(6.8, 6.8), pt(13.0, 6.8), pt(5.5, 15.2)], col);
        }
        "thumb-up" | "thumb-down" => {
            let (col, deg) = if name == "thumb-up" { (0x2BA471, 0.0) } else { (0xE5484D, 180.0) };
            let rot = rotator(c, s, deg);
            let col = hex(col);
            pen.polygon(&[rot(1.5, 7.5), rot(4.5, 7.5), rot(4.5, 15.0), rot(1.5, 15.0)], col);
            pen.polygon(&[rot(5.5, 7.5), rot(8.0, 1.2), rot(10.0, 1.8), rot(9.5, 7.0)], col);
            pen.polygon(&[rot(5.5, 7.0), rot(14.0, 7.0), rot(13.0, 15.0), rot(5.5, 15.0)], col);
        }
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

/// Flamme auf dem 16er-Raster um (`x`, `y`) mit Größe `k` (1 = ganze Fläche).
pub(super) fn flame(pen: &mut dyn Pen, pt: &dyn Fn(f32, f32) -> Pos2, x: f32, y: f32, k: f32, s: f32, col: Color32) {
    pen.circle(pt(x, y + 2.0 * k), s / 16.0 * 3.0 * k, col, None);
    pen.polygon(&[pt(x - 2.9 * k, y + 1.6 * k), pt(x + 0.6 * k, y - 5.0 * k), pt(x + 2.9 * k, y + 1.6 * k)], col);
    // seitliche Zunge, damit die Flamme nicht wie ein Tropfen aussieht
    pen.polygon(&[pt(x - 3.0 * k, y + 2.4 * k), pt(x - 3.4 * k, y - 2.6 * k), pt(x - 0.8 * k, y + 0.4 * k)], col);
    pen.polygon(&[pt(x + 1.2 * k, y + 0.6 * k), pt(x + 3.6 * k, y - 1.8 * k), pt(x + 3.0 * k, y + 2.4 * k)], col);
}

/// Kleine Person (Kopf und Körper) mit Mitte bei (`x`, `y`).
pub(super) fn person(pen: &mut dyn Pen, pt: &dyn Fn(f32, f32) -> Pos2, x: f32, y: f32, s: f32, col: Color32) {
    pen.circle(pt(x, y - 3.0), s * 0.11, col, None);
    pen.polygon(&[pt(x - 2.6, y + 4.0), pt(x - 1.8, y - 0.8), pt(x + 1.8, y - 0.8), pt(x + 2.6, y + 4.0)], col);
}
