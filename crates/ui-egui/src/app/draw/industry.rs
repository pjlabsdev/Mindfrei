//! Symbole für Industrie und Sicherheit.

use super::*;

/// Symbole der Gruppe „Industrie“.
pub(super) fn paint_industry(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    let steel = hex(0x5A6B7D);
    let orange = hex(0xF2811D);
    match name {
        "ind-gear" => {
            for k in 0..8 {
                let rot = rotator(c, s, k as f32 * 45.0);
                pen.polygon(&[rot(6.6, 0.4), rot(9.4, 0.4), rot(9.8, 4.0), rot(6.2, 4.0)], steel);
            }
            pen.circle(c, r * 0.72, steel, None);
            pen.circle(c, r * 0.3, white, None);
        }
        "ind-factory" => {
            let col = hex(0x6B7785);
            pen.rect(Rect::from_min_max(pt(11.0, 1.0), pt(13.5, 8.0)), 0.3, col, None);
            for x in [0.5, 5.0] {
                pen.polygon(&[pt(x, 9.0), pt(x, 5.0), pt(x + 4.5, 9.0)], col);
            }
            pen.rect(Rect::from_min_max(pt(0.5, 8.5), pt(15.5, 15.0)), 0.3, col, None);
            for x in [2.0, 6.0, 10.0] {
                pen.rect(Rect::from_min_max(pt(x, 10.5), pt(x + 2.0, 12.5)), 0.2, hex(0xF2C230), None);
            }
        }
        "ind-wrench" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(6.8, 6.0), rot(9.2, 6.0), rot(9.2, 15.5), rot(6.8, 15.5)], steel);
            pen.circle(rot(8.0, 4.2), s * 0.24, steel, None);
            pen.polygon(&[rot(6.6, 0.0), rot(9.4, 0.0), rot(9.4, 4.0), rot(6.6, 4.0)], white);
        }
        "ind-hammer" => {
            let rot = rotator(c, s, 45.0);
            pen.polygon(&[rot(7.0, 5.0), rot(9.0, 5.0), rot(9.0, 15.8), rot(7.0, 15.8)], hex(0x9C6B3C));
            pen.polygon(&[rot(3.0, 1.2), rot(13.0, 1.2), rot(13.0, 5.6), rot(3.0, 5.6)], steel);
        }
        "ind-robot" => {
            pen.rect(Rect::from_min_max(pt(1.5, 13.0), pt(8.5, 15.5)), 0.5, steel, None);
            pen.polyline(&[pt(5.0, 13.0), pt(4.0, 6.0), pt(11.5, 3.5)], w * 2.0, orange, false);
            pen.circle(pt(4.0, 6.0), s * 0.12, steel, None);
            pen.circle(pt(5.0, 13.0), s * 0.12, steel, None);
            pen.polyline(&[pt(12.0, 2.0), pt(12.0, 3.6), pt(14.5, 3.6)], w, steel, false);
            pen.polyline(&[pt(12.0, 5.2), pt(12.0, 3.6)], w, steel, false);
        }
        "ind-conveyor" => {
            pen.rect(Rect::from_min_max(pt(0.5, 9.5), pt(15.5, 14.5)), s * 0.15, steel, None);
            for x in [3.0, 8.0, 13.0] {
                pen.circle(pt(x, 12.0), s * 0.1, white, None);
            }
            pen.rect(Rect::from_min_max(pt(5.0, 3.5), pt(11.0, 9.0)), 0.5, hex(0xC8964E), None);
        }
        "ind-forklift" => {
            let col = hex(0xF2B01E);
            pen.polyline(&[pt(1.5, 1.0), pt(1.5, 13.5), pt(0.0, 13.5)], w, steel, false);
            pen.polyline(&[pt(1.5, 13.5), pt(-0.2, 13.5)], w, steel, false);
            pen.rect(Rect::from_min_max(pt(3.0, 7.0), pt(14.5, 12.5)), 0.8, col, None);
            pen.polyline(&[pt(6.0, 7.0), pt(7.5, 2.0), pt(12.0, 2.0), pt(12.0, 7.0)], w, steel, false);
            pen.circle(pt(5.5, 13.0), s * 0.15, hex(0x2E2E2E), None);
            pen.circle(pt(12.0, 13.0), s * 0.15, hex(0x2E2E2E), None);
        }
        "ind-truck" => {
            pen.rect(Rect::from_min_max(pt(0.5, 3.0), pt(10.5, 12.0)), 0.5, hex(0x2F7DD1), None);
            pen.polygon(&[pt(11.0, 6.0), pt(13.5, 6.0), pt(15.5, 9.0), pt(15.5, 12.0), pt(11.0, 12.0)], hex(0x5A6B7D));
            pen.circle(pt(4.0, 12.8), s * 0.14, hex(0x2E2E2E), None);
            pen.circle(pt(12.8, 12.8), s * 0.14, hex(0x2E2E2E), None);
        }
        "ind-package" => {
            let col = hex(0xC8964E);
            pen.rect(Rect::from_min_max(pt(1.5, 2.5), pt(14.5, 14.5)), 0.8, col, None);
            pen.rect(Rect::from_min_max(pt(6.5, 2.5), pt(9.5, 7.0)), 0.2, hex(0xF5E6C8), None);
            pen.polyline(&[pt(1.5, 5.5), pt(14.5, 5.5)], w * 0.6, hex(0x9C6B3C), false);
        }
        "ind-crane" => {
            let col = hex(0xF2B01E);
            pen.polyline(&[pt(4.0, 15.5), pt(4.0, 1.5)], w * 1.8, col, false);
            pen.polyline(&[pt(0.5, 2.5), pt(15.0, 2.5)], w * 1.5, col, false);
            pen.polyline(&[pt(4.0, 6.0), pt(1.0, 2.5)], w, col, false);
            pen.polyline(&[pt(12.5, 2.5), pt(12.5, 9.0)], w * 0.7, steel, false);
            pen.rect(Rect::from_min_max(pt(10.5, 9.0), pt(14.5, 12.0)), 0.3, steel, None);
            pen.rect(Rect::from_min_max(pt(1.5, 14.0), pt(6.5, 15.5)), 0.3, steel, None);
        }
        "ind-valve" => {
            let col = hex(0xE5484D);
            pen.rect(Rect::from_min_max(pt(0.5, 8.5), pt(15.5, 12.5)), 0.3, steel, None);
            pen.polygon(&[pt(3.0, 6.5), pt(8.0, 10.5), pt(3.0, 14.5)], col);
            pen.polygon(&[pt(13.0, 6.5), pt(13.0, 14.5), pt(8.0, 10.5)], col);
            pen.polyline(&[pt(8.0, 10.5), pt(8.0, 3.0)], w, steel, false);
            pen.rect(Rect::from_min_max(pt(4.5, 1.5), pt(11.5, 3.5)), 0.8, col, None);
        }
        "ind-gauge" => {
            pen.circle(c, r, white, Some((w, steel)));
            for k in 0..5 {
                let a = std::f32::consts::PI * (0.75 + 0.375 * k as f32);
                let p0 = pos2(c.x + r * 0.62 * a.cos(), c.y + r * 0.62 * a.sin());
                let p1 = pos2(c.x + r * 0.82 * a.cos(), c.y + r * 0.82 * a.sin());
                pen.polyline(&[p0, p1], w * 0.6, steel, false);
            }
            pen.polyline(&[c, pt(12.0, 4.5)], w * 1.1, hex(0xE5484D), false);
            pen.circle(c, s * 0.08, steel, None);
        }
        "ind-thermometer" => {
            pen.rect(Rect::from_min_max(pt(6.2, 0.8), pt(9.8, 11.0)), s * 0.11, white, Some((w * 0.8, steel)));
            pen.rect(Rect::from_min_max(pt(7.2, 5.0), pt(8.8, 11.5)), 0.2, hex(0xE5484D), None);
            pen.circle(pt(8.0, 12.6), s * 0.18, hex(0xE5484D), None);
        }
        "ind-oil" => {
            let col = hex(0x3A3A3A);
            // heller Rand: dieselbe Form etwas größer darunter
            pen.circle(pt(8.0, 10.2), s * 0.35, super::icon_paint::EDGE, None);
            pen.polygon(&[pt(2.6, 9.2), pt(8.0, -0.6), pt(13.4, 9.2)], super::icon_paint::EDGE);
            pen.circle(pt(8.0, 10.2), s * 0.3, col, None);
            pen.polygon(&[pt(3.6, 9.0), pt(8.0, 0.8), pt(12.4, 9.0)], col);
            pen.circle(pt(6.3, 10.5), s * 0.07, white, None);
        }
        "ind-plug" => {
            pen.polyline(&[pt(4.0, 1.0), pt(4.0, 4.5)], w * 1.2, steel, false);
            pen.polyline(&[pt(12.0, 1.0), pt(12.0, 4.5)], w * 1.2, steel, false);
            pen.rect(Rect::from_min_max(pt(1.5, 4.5), pt(14.5, 10.5)), s * 0.12, hex(0x2E2E2E), Some((w * 0.7, super::icon_paint::EDGE)));
            pen.rect(Rect::from_min_max(pt(6.5, 10.5), pt(9.5, 15.5)), 0.3, hex(0x2E2E2E), Some((w * 0.7, super::icon_paint::EDGE)));
        }
        "ind-battery" => {
            pen.rect(Rect::from_min_max(pt(0.5, 4.0), pt(14.0, 12.0)), 1.0, white, Some((w, steel)));
            pen.rect(Rect::from_min_max(pt(14.0, 6.2), pt(15.6, 9.8)), 0.3, steel, None);
            pen.rect(Rect::from_min_max(pt(2.3, 5.8), pt(9.5, 10.2)), 0.3, hex(0x2BA471), None);
        }
        "ind-sensor" => {
            let col = hex(0x2F7DD1);
            pen.circle(pt(8.0, 12.5), s * 0.12, col, None);
            for rr in [4.0, 7.0] {
                let arc: Vec<Pos2> = (0..=8)
                    .map(|j| {
                        let a = std::f32::consts::PI * (1.25 + 0.5 * j as f32 / 8.0);
                        pt(8.0 + rr * a.cos(), 12.5 + rr * a.sin())
                    })
                    .collect();
                pen.polyline(&arc, w * 1.2, col, false);
            }
        }
        "ind-magnet" => {
            let col = hex(0xE5484D);
            let arc: Vec<Pos2> = (0..=10)
                .map(|j| {
                    let a = std::f32::consts::PI * j as f32 / 10.0;
                    pt(8.0 + 4.5 * a.cos(), 7.5 + 4.5 * a.sin())
                })
                .collect();
            pen.polyline(&arc, w * 2.6, col, false);
            pen.rect(Rect::from_min_max(pt(1.6, 1.0), pt(5.4, 7.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(10.6, 1.0), pt(14.4, 7.5)), 0.2, col, None);
            pen.rect(Rect::from_min_max(pt(1.6, 1.0), pt(5.4, 3.5)), 0.2, hex(0xC5CCD4), None);
            pen.rect(Rect::from_min_max(pt(10.6, 1.0), pt(14.4, 3.5)), 0.2, hex(0xC5CCD4), None);
        }
        "ind-lab" => {
            pen.rect(Rect::from_min_max(pt(6.3, 0.8), pt(9.7, 6.0)), 0.2, hex(0x9AA3AD), None);
            pen.polygon(&[pt(6.3, 5.5), pt(9.7, 5.5), pt(15.0, 15.0), pt(1.0, 15.0)], hex(0x9AA3AD));
            pen.polygon(&[pt(3.9, 10.0), pt(12.1, 10.0), pt(14.0, 14.2), pt(2.0, 14.2)], hex(0x2BA471));
        }
        "ind-recycle" => {
            let col = hex(0x2BA471);
            for k in 0..3 {
                let a0 = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 3.0 + 0.35;
                let arc: Vec<Pos2> = (0..=6)
                    .map(|j| {
                        let a = a0 + 1.35 * j as f32 / 6.0;
                        pos2(c.x + r * 0.7 * a.cos(), c.y + r * 0.7 * a.sin())
                    })
                    .collect();
                pen.polyline(&arc, w * 1.3, col, false);
                let a = a0 + 1.35;
                let tip = pos2(c.x + r * 0.7 * (a + 0.45).cos(), c.y + r * 0.7 * (a + 0.45).sin());
                let o = pos2(c.x + r * 0.98 * a.cos(), c.y + r * 0.98 * a.sin());
                let i = pos2(c.x + r * 0.42 * a.cos(), c.y + r * 0.42 * a.sin());
                pen.polygon(&[o, tip, i], col);
            }
        }
        "ind-quality" => {
            let col = hex(0x2F7DD1);
            let pts: Vec<Pos2> = (0..24)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / 24.0;
                    let rr = if k % 2 == 0 { r } else { r * 0.84 };
                    pos2(c.x + rr * a.cos(), c.y + rr * a.sin())
                })
                .collect();
            for k in 0..24 {
                pen.polygon(&[c, pts[k], pts[(k + 1) % 24]], col);
            }
            pen.polyline(&[pt(4.8, 8.3), pt(7.2, 10.8), pt(11.4, 5.4)], w * 1.3, white, false);
        }
        _ => {
            // ind-chart
            pen.polyline(&[pt(1.0, 1.0), pt(1.0, 15.0), pt(15.0, 15.0)], w, steel, false);
            for (i, h) in [5.0, 9.0, 7.0, 12.0].into_iter().enumerate() {
                let x = 3.0 + i as f32 * 3.0;
                pen.rect(Rect::from_min_max(pt(x, 14.0 - h), pt(x + 2.0, 14.0)), 0.2, hex(0x2F7DD1), None);
            }
        }
    }
}

/// Symbole der Gruppe „Sicherheit“: Warn-, Gebots-, Verbots- und Rettungszeichen in eigener Zeichnung.
pub(super) fn paint_safety(pen: &mut dyn Pen, name: &str, c: Pos2, s: f32) {
    let r = s / 2.0;
    let white = Color32::WHITE;
    let dark = hex(0x222222);
    let pt = |x: f32, y: f32| pos2(c.x + (x - 8.0) * s / 16.0, c.y + (y - 8.0) * s / 16.0);
    let w = (s / 16.0 * 1.4).max(1.0);
    if name.starts_with("safe-no-") {
        // Verbot: weißer Kreis, roter Ring, Bild darunter, Schrägstrich darüber
        pen.circle(c, r, white, None);
        match name {
            "safe-no-entry" => person(pen, &pt, 8.0, 8.6, s, dark),
            "safe-no-fire" => flame(pen, &pt, 8.0, 8.4, 0.95, s, dark),
            _ => {
                pen.rect(Rect::from_min_max(pt(2.5, 9.0), pt(11.5, 11.0)), 0.2, dark, None);
                pen.rect(Rect::from_min_max(pt(12.0, 9.0), pt(13.5, 11.0)), 0.2, dark, None);
                pen.polyline(&[pt(12.8, 7.5), pt(12.0, 5.5), pt(13.2, 3.5)], w * 0.7, dark, false);
            }
        }
        let red = hex(0xD7262B);
        pen.circle(c, r - w * 0.9, Color32::TRANSPARENT, Some((w * 1.8, red)));
        pen.polyline(&[pt(3.0, 3.0), pt(13.0, 13.0)], w * 1.8, red, false);
        return;
    }
    match name {
        "safe-electric" | "safe-fire" | "safe-toxic" | "safe-hot" | "safe-radiation" => {
            pen.polygon(&[pt(8.0, 0.6), pt(15.8, 14.6), pt(0.2, 14.6)], dark);
            pen.polygon(&[pt(8.0, 2.9), pt(14.0, 13.5), pt(2.0, 13.5)], hex(0xF5C400));
            match name {
                "safe-electric" => {
                    pen.polygon(&[pt(9.0, 5.0), pt(5.8, 10.2), pt(8.6, 10.2)], dark);
                    pen.polygon(&[pt(7.4, 8.8), pt(10.2, 8.8), pt(7.0, 13.0)], dark);
                }
                "safe-fire" => flame(pen, &pt, 8.0, 9.3, 0.62, s, dark),
                "safe-toxic" => {
                    pen.circle(pt(8.0, 8.4), s * 0.15, dark, None);
                    pen.rect(Rect::from_min_max(pt(6.8, 9.0), pt(9.2, 10.6)), 0.2, dark, None);
                    pen.circle(pt(7.2, 8.2), s * 0.045, white, None);
                    pen.circle(pt(8.8, 8.2), s * 0.045, white, None);
                    pen.polyline(&[pt(5.0, 10.4), pt(11.0, 12.6)], w * 0.7, dark, false);
                    pen.polyline(&[pt(11.0, 10.4), pt(5.0, 12.6)], w * 0.7, dark, false);
                }
                "safe-hot" => {
                    for x in [6.0, 8.0, 10.0] {
                        pen.polyline(&[pt(x, 11.0), pt(x - 0.7, 9.8), pt(x + 0.3, 8.6), pt(x - 0.5, 7.2)], w * 0.6, dark, false);
                    }
                    pen.rect(Rect::from_min_max(pt(4.6, 11.6), pt(11.4, 12.6)), 0.2, dark, None);
                }
                _ => {
                    let m = pt(8.0, 9.6);
                    pen.circle(m, s * 0.06, dark, None);
                    for k in 0..3 {
                        let a0 = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * k as f32 / 3.0 - 0.5;
                        let mut wedge = Vec::new();
                        for j in 0..=4 {
                            let a = a0 + 1.0 * j as f32 / 4.0;
                            wedge.push(pos2(m.x + s * 0.09 * a.cos(), m.y + s * 0.09 * a.sin()));
                        }
                        for j in (0..=4).rev() {
                            let a = a0 + 1.0 * j as f32 / 4.0;
                            wedge.push(pos2(m.x + s * 0.24 * a.cos(), m.y + s * 0.24 * a.sin()));
                        }
                        // konvexe Teilstücke (Ringsegment in vier Vierecke)
                        for j in 0..4 {
                            pen.polygon(&[wedge[j], wedge[j + 1], wedge[8 - j], wedge[9 - j]], dark);
                        }
                    }
                }
            }
        }
        "safe-helmet" | "safe-goggles" | "safe-gloves" | "safe-ear" => {
            pen.circle(c, r, hex(0x1E5BB8), None);
            match name {
                "safe-helmet" => {
                    let mut dome: Vec<Pos2> = (0..=10)
                        .map(|j| {
                            let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                            pt(8.0 + 4.6 * a.cos(), 9.5 + 4.6 * a.sin())
                        })
                        .collect();
                    dome.push(pt(12.6, 9.5));
                    pen.polygon(&dome, white);
                    pen.rect(Rect::from_min_max(pt(2.5, 9.6), pt(13.5, 11.2)), 0.5, white, None);
                }
                "safe-goggles" => {
                    pen.polyline(&[pt(2.0, 7.0), pt(14.0, 7.0)], w * 0.8, white, false);
                    pen.circle(pt(5.3, 8.6), s * 0.17, white, None);
                    pen.circle(pt(10.7, 8.6), s * 0.17, white, None);
                    pen.circle(pt(5.3, 8.6), s * 0.08, hex(0x1E5BB8), None);
                    pen.circle(pt(10.7, 8.6), s * 0.08, hex(0x1E5BB8), None);
                }
                "safe-gloves" => {
                    pen.rect(Rect::from_min_max(pt(5.0, 7.0), pt(10.8, 13.5)), 1.0, white, None);
                    for x in [5.0, 6.5, 8.0, 9.5] {
                        pen.rect(Rect::from_min_max(pt(x, 3.0), pt(x + 1.3, 7.5)), 0.6, white, None);
                    }
                    pen.polygon(&[pt(10.5, 9.5), pt(12.8, 6.6), pt(13.6, 7.4), pt(10.8, 11.5)], white);
                }
                _ => {
                    let arc: Vec<Pos2> = (0..=10)
                        .map(|j| {
                            let a = std::f32::consts::PI + std::f32::consts::PI * j as f32 / 10.0;
                            pt(8.0 + 4.0 * a.cos(), 8.5 + 4.5 * a.sin())
                        })
                        .collect();
                    pen.polyline(&arc, w, white, false);
                    pen.rect(Rect::from_min_max(pt(2.3, 7.5), pt(5.3, 12.5)), 1.0, white, None);
                    pen.rect(Rect::from_min_max(pt(10.7, 7.5), pt(13.7, 12.5)), 1.0, white, None);
                }
            }
        }
        "safe-first-aid" | "safe-exit" => {
            pen.rect(Rect::from_min_max(pt(0.5, 0.5), pt(15.5, 15.5)), s * 0.08, hex(0x0E8A4A), None);
            if name == "safe-first-aid" {
                pen.rect(Rect::from_min_max(pt(6.3, 3.0), pt(9.7, 13.0)), 0.2, white, None);
                pen.rect(Rect::from_min_max(pt(3.0, 6.3), pt(13.0, 9.7)), 0.2, white, None);
            } else {
                pen.rect(Rect::from_min_max(pt(9.5, 2.5), pt(13.5, 13.5)), 0.2, white, None);
                pen.rect(Rect::from_min_max(pt(2.5, 7.0), pt(6.5, 9.0)), 0.2, white, None);
                pen.polygon(&[pt(6.0, 5.0), pt(9.0, 8.0), pt(6.0, 11.0)], white);
            }
        }
        "safe-fire-extinguisher" => {
            pen.rect(Rect::from_min_max(pt(0.5, 0.5), pt(15.5, 15.5)), s * 0.08, hex(0xD7262B), None);
            pen.rect(Rect::from_min_max(pt(5.5, 5.0), pt(10.5, 14.0)), 1.5, white, None);
            pen.rect(Rect::from_min_max(pt(7.2, 2.8), pt(8.8, 5.0)), 0.2, white, None);
            pen.polyline(&[pt(8.8, 3.4), pt(12.0, 3.4), pt(13.0, 6.0)], w * 0.8, white, false);
        }
        _ => {
            // safe-stop: Not-Halt
            pen.circle(c, r, hex(0xF5C400), None);
            pen.circle(c, r * 0.68, hex(0xD7262B), None);
            pen.circle(c, r * 0.4, hex(0xA81B1F), None);
        }
    }
}
