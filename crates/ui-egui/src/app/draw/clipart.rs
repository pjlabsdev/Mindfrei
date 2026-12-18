//! Cliparts und Formeln.

use super::*;

/// Eingebaute Cliparts: eigene Vektorzeichnungen in einem 16 × 16-Raster.
pub fn clipart(pen: &mut dyn Pen, r: Rect, name: &str, accent: Color32, dark: bool) {
    let side = r.width().min(r.height());
    let o = r.center() - vec2(side, side) / 2.0;
    let u = side / 16.0;
    let p = |x: f32, y: f32| o + vec2(x, y) * u;
    let ink = if dark { Color32::from_gray(230) } else { Color32::from_rgb(52, 56, 66) };
    let yellow = Color32::from_rgb(246, 190, 40);
    let red = Color32::from_rgb(220, 64, 70);
    let green = Color32::from_rgb(46, 160, 90);
    let blue = Color32::from_rgb(52, 120, 220);
    let orange = Color32::from_rgb(240, 140, 40);
    let w = (1.1 * u).max(1.0);
    let poly = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32| pen.polygon(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), c);
    let line = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32, lw: f32| pen.polyline(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), lw, c, false);
    let star = |pen: &mut dyn Pen, cx: f32, cy: f32, ro: f32, c: Color32| {
        let pts: Vec<(f32, f32)> = (0..10)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let rr = if i % 2 == 0 { ro } else { ro * 0.45 };
                (cx + rr * a.cos(), cy + rr * a.sin())
            })
            .collect();
        // Stern als Fächer aus Dreiecken (konvexe Teile)
        for i in 0..10 {
            let a = pts[i];
            let b = pts[(i + 1) % 10];
            pen.polygon(&[p(cx, cy), p(a.0, a.1), p(b.0, b.1)], c);
        }
    };
    match name {
        "idea" => {
            pen.circle(p(8.0, 6.5), 4.6 * u, yellow, Some((w, ink)));
            pen.rect(Rect::from_min_max(p(6.0, 10.6), p(10.0, 13.6)), 1.0 * u, Color32::from_gray(160), Some((w * 0.8, ink)));
            line(pen, &[(6.0, 12.1), (10.0, 12.1)], ink, w * 0.8);
            line(pen, &[(7.0, 14.6), (9.0, 14.6)], ink, w);
            line(pen, &[(7.0, 8.5), (8.0, 5.0), (9.0, 8.5)], ink, w * 0.8);
        }
        "star" => star(pen, 8.0, 8.6, 7.0, yellow),
        "heart" => {
            pen.circle(p(5.5, 6.0), 3.3 * u, red, None);
            pen.circle(p(10.5, 6.0), 3.3 * u, red, None);
            poly(pen, &[(2.35, 7.0), (13.65, 7.0), (8.0, 14.0)], red);
        }
        "check" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, green, None);
            line(pen, &[(4.5, 8.2), (7.0, 10.8), (11.8, 5.4)], Color32::WHITE, 1.8 * u);
        }
        "cross" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, red, None);
            line(pen, &[(5.2, 5.2), (10.8, 10.8)], Color32::WHITE, 1.8 * u);
            line(pen, &[(10.8, 5.2), (5.2, 10.8)], Color32::WHITE, 1.8 * u);
        }
        "warning" => {
            poly(pen, &[(8.0, 1.0), (15.2, 14.2), (0.8, 14.2)], orange);
            line(pen, &[(8.0, 5.5), (8.0, 10.0)], Color32::WHITE, 1.6 * u);
            pen.circle(p(8.0, 12.2), 0.9 * u, Color32::WHITE, None);
        }
        "question" | "info" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, blue, None);
            if name == "info" {
                pen.circle(p(8.0, 4.6), 1.0 * u, Color32::WHITE, None);
                line(pen, &[(8.0, 7.0), (8.0, 12.0)], Color32::WHITE, 1.7 * u);
            } else {
                line(pen, &[(5.8, 6.0), (6.3, 4.4), (8.0, 3.8), (9.8, 4.5), (10.2, 6.0), (8.0, 8.0), (8.0, 9.6)], Color32::WHITE, 1.5 * u);
                pen.circle(p(8.0, 12.0), 1.0 * u, Color32::WHITE, None);
            }
        }
        "target" => {
            for (i, rr) in [7.0, 5.0, 3.0, 1.2].iter().enumerate() {
                pen.circle(p(8.0, 8.0), rr * u, if i % 2 == 0 { red } else { Color32::WHITE }, None);
            }
        }
        "rocket" => {
            poly(pen, &[(8.0, 0.8), (10.6, 4.5), (10.6, 11.0), (5.4, 11.0), (5.4, 4.5)], Color32::from_gray(225));
            line(pen, &[(8.0, 0.8), (10.6, 4.5), (10.6, 11.0), (5.4, 11.0), (5.4, 4.5), (8.0, 0.8)], ink, w);
            pen.circle(p(8.0, 6.0), 1.4 * u, blue, Some((w * 0.7, ink)));
            poly(pen, &[(5.4, 8.0), (3.0, 12.5), (5.4, 11.0)], red);
            poly(pen, &[(10.6, 8.0), (13.0, 12.5), (10.6, 11.0)], red);
            poly(pen, &[(6.5, 11.0), (9.5, 11.0), (8.0, 15.3)], orange);
        }
        "trophy" => {
            poly(pen, &[(4.0, 1.5), (12.0, 1.5), (11.0, 7.5), (8.0, 9.5), (5.0, 7.5)], yellow);
            line(pen, &[(4.2, 3.0), (1.8, 3.0), (2.4, 6.0), (5.0, 7.0)], yellow, w * 1.2);
            line(pen, &[(11.8, 3.0), (14.2, 3.0), (13.6, 6.0), (11.0, 7.0)], yellow, w * 1.2);
            pen.rect(Rect::from_min_max(p(7.2, 9.0), p(8.8, 12.0)), 0.0, yellow, None);
            pen.rect(Rect::from_min_max(p(5.0, 12.0), p(11.0, 14.5)), 0.8 * u, Color32::from_rgb(150, 100, 40), None);
        }
        "flag" => {
            line(pen, &[(3.5, 1.5), (3.5, 15.0)], ink, 1.3 * u);
            poly(pen, &[(3.8, 1.8), (13.5, 4.8), (3.8, 8.6)], accent);
        }
        "person" | "team" => {
            let fig = |pen: &mut dyn Pen, x: f32, s: f32, c: Color32| {
                pen.circle(p(x, 5.0 * s + (1.0 - s) * 6.0), 2.6 * s * u, c, None);
                let top = 9.0 * s + (1.0 - s) * 8.0;
                pen.rect(Rect::from_min_max(p(x - 4.2 * s, top), p(x + 4.2 * s, 15.0)), 3.5 * s * u, c, None);
            };
            if name == "team" {
                fig(pen, 4.4, 0.75, accent.gamma_multiply(0.7));
                fig(pen, 11.6, 0.75, accent.gamma_multiply(0.7));
            }
            fig(pen, 8.0, 1.0, accent);
        }
        "house" => {
            poly(pen, &[(8.0, 1.5), (15.0, 7.8), (1.0, 7.8)], red);
            pen.rect(Rect::from_min_max(p(3.0, 7.5), p(13.0, 14.5)), 0.0, Color32::from_rgb(236, 220, 190), Some((w * 0.8, ink)));
            pen.rect(Rect::from_min_max(p(7.0, 10.0), p(9.6, 14.5)), 0.0, Color32::from_rgb(150, 100, 40), None);
        }
        "gear" => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                line(pen, &[(8.0 + 4.5 * c, 8.0 + 4.5 * s), (8.0 + 7.0 * c, 8.0 + 7.0 * s)], Color32::from_gray(120), 2.4 * u);
            }
            pen.circle(p(8.0, 8.0), 5.2 * u, Color32::from_gray(140), None);
            pen.circle(p(8.0, 8.0), 2.0 * u, Color32::WHITE, None);
        }
        "clock" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, Color32::WHITE, Some((1.2 * u, ink)));
            line(pen, &[(8.0, 3.5), (8.0, 8.0), (11.0, 10.0)], ink, 1.2 * u);
        }
        "calendar" => {
            pen.rect(Rect::from_min_max(p(1.5, 3.0), p(14.5, 15.0)), 1.2 * u, Color32::WHITE, Some((w, ink)));
            pen.rect(Rect::from_min_max(p(1.5, 3.0), p(14.5, 6.5)), 1.2 * u, red, None);
            for (x, y) in [(4.5, 9.0), (8.0, 9.0), (11.5, 9.0), (4.5, 12.0), (8.0, 12.0)] {
                pen.circle(p(x, y), 0.9 * u, ink, None);
            }
        }
        "mail" => {
            pen.rect(Rect::from_min_max(p(1.0, 3.5), p(15.0, 12.5)), 1.0 * u, Color32::WHITE, Some((w, ink)));
            line(pen, &[(1.3, 3.8), (8.0, 9.0), (14.7, 3.8)], ink, w);
        }
        "phone" => {
            pen.rect(Rect::from_min_max(p(4.5, 0.8), p(11.5, 15.2)), 1.6 * u, ink, None);
            pen.rect(Rect::from_min_max(p(5.5, 2.4), p(10.5, 12.4)), 0.4 * u, blue, None);
            pen.circle(p(8.0, 13.8), 0.7 * u, Color32::WHITE, None);
        }
        "book" => {
            poly(pen, &[(1.0, 3.0), (7.6, 4.2), (7.6, 14.5), (1.0, 13.0)], accent);
            poly(pen, &[(8.4, 4.2), (15.0, 3.0), (15.0, 13.0), (8.4, 14.5)], accent.gamma_multiply(0.75));
            line(pen, &[(8.0, 4.2), (8.0, 14.5)], ink, w * 0.8);
        }
        "money" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, yellow, Some((w, Color32::from_rgb(170, 120, 20))));
            pen.text(p(8.0, 8.2), Align2::CENTER_CENTER, "€", 9.5 * u, true, Color32::from_rgb(120, 80, 10));
        }
        "chart" => {
            line(pen, &[(1.5, 1.5), (1.5, 14.5), (14.5, 14.5)], ink, w);
            for (i, (h, c)) in [(5.0, blue), (8.5, green), (11.5, orange)].iter().enumerate() {
                let x = 3.5 + i as f32 * 3.8;
                pen.rect(Rect::from_min_max(p(x, 14.0 - h), p(x + 2.8, 14.0)), 0.0, *c, None);
            }
        }
        "lock" => {
            line(pen, &[(4.8, 7.0), (4.8, 4.5), (6.0, 2.2), (8.0, 1.6), (10.0, 2.2), (11.2, 4.5), (11.2, 7.0)], ink, 1.5 * u);
            pen.rect(Rect::from_min_max(p(3.0, 7.0), p(13.0, 15.0)), 1.2 * u, yellow, Some((w * 0.8, ink)));
            pen.circle(p(8.0, 10.6), 1.2 * u, ink, None);
        }
        "key" => {
            pen.circle(p(4.8, 8.0), 3.5 * u, yellow, Some((w, ink)));
            pen.circle(p(4.8, 8.0), 1.1 * u, Color32::WHITE, None);
            line(pen, &[(8.2, 8.0), (15.0, 8.0), (15.0, 10.5)], ink, 1.4 * u);
            line(pen, &[(12.5, 8.0), (12.5, 10.0)], ink, 1.4 * u);
        }
        "globe" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, blue, None);
            poly(pen, &[(4.0, 4.0), (8.0, 3.0), (8.5, 7.0), (5.0, 9.5), (3.0, 7.0)], green);
            poly(pen, &[(10.0, 8.5), (13.0, 9.0), (12.0, 13.0), (9.5, 12.0)], green);
            pen.circle(p(8.0, 8.0), 7.0 * u, Color32::TRANSPARENT, Some((w * 0.8, ink)));
        }
        "cloud" => {
            let c = Color32::from_rgb(170, 200, 235);
            pen.circle(p(5.0, 9.5), 3.3 * u, c, None);
            pen.circle(p(8.5, 7.2), 4.2 * u, c, None);
            pen.circle(p(11.8, 9.8), 3.0 * u, c, None);
            pen.rect(Rect::from_min_max(p(5.0, 9.5), p(11.8, 12.8)), 0.0, c, None);
        }
        "sun" => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (s, c) = a.sin_cos();
                line(pen, &[(8.0 + 5.2 * c, 8.0 + 5.2 * s), (8.0 + 7.4 * c, 8.0 + 7.4 * s)], orange, 1.3 * u);
            }
            pen.circle(p(8.0, 8.0), 4.2 * u, yellow, None);
        }
        "leaf" => {
            let pts: Vec<(f32, f32)> = (0..=12).map(|i| { let t = i as f32 / 12.0; (2.5 + 11.0 * t, 13.5 - 11.0 * t - 4.5 * (std::f32::consts::PI * t).sin()) }).chain((0..=12).map(|i| { let t = 1.0 - i as f32 / 12.0; (2.5 + 11.0 * t + 4.5 * (std::f32::consts::PI * t).sin(), 13.5 - 11.0 * t) })).collect();
            // als Fächer um die Mitte zeichnen (die Blattform ist konvex)
            for k in 0..pts.len() {
                let a = pts[k];
                let b = pts[(k + 1) % pts.len()];
                pen.polygon(&[p(8.0, 8.0), p(a.0, a.1), p(b.0, b.1)], green);
            }
            line(pen, &[(2.0, 14.0), (12.5, 3.5)], Color32::from_rgb(30, 110, 60), w);
        }
        "puzzle" => {
            pen.rect(Rect::from_min_max(p(2.0, 4.0), p(12.0, 14.0)), 1.0 * u, accent, None);
            pen.circle(p(7.0, 3.6), 2.0 * u, accent, None);
            pen.circle(p(12.4, 9.0), 2.0 * u, accent, None);
        }
        name => clipart_more(pen, r, name, accent, dark),
    }
}

/// Formel-Teile zeichnen: `fx` linker Rand, `base` Grundlinie, `z` Zoom.
pub fn paint_formula(pen: &mut dyn Pen, fb: &crate::formula::Boxed, fx: f32, base: f32, z: f32, col: Color32) {
    for piece in &fb.pieces {
        match piece {
            crate::formula::Piece::Text { x, y: py, size, text, italic } => {
                // Text oben angelegt: Grundlinie liegt etwa bei 0,8 × Schriftgröße
                let pos = pos2(fx + x * z, base + (py - size * 0.8) * z);
                if *italic {
                    pen.text_italic(pos, Align2::LEFT_TOP, text, size * z, false, col);
                } else {
                    pen.text(pos, Align2::LEFT_TOP, text, size * z, false, col);
                }
            }
            crate::formula::Piece::Line { pts, width } => {
                let pts: Vec<Pos2> = pts.iter().map(|(x, py)| pos2(fx + x * z, base + py * z)).collect();
                pen.polyline(&pts, width * z, col, false);
            }
        }
    }
}
