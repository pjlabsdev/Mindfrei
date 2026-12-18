//! Weitere Cliparts.

use super::*;

/// Weitere Cliparts (Büro, Technik, Natur, Reisen, Alltag, Gefühle) im selben 16er-Raster.
pub(super) fn clipart_more(pen: &mut dyn Pen, r: Rect, name: &str, accent: Color32, dark: bool) {
    let side = r.width().min(r.height());
    let o = r.center() - vec2(side, side) / 2.0;
    let u = side / 16.0;
    let p = |x: f32, y: f32| o + vec2(x, y) * u;
    let rc = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(p(x0, y0), p(x1, y1));
    let ink = if dark { Color32::from_gray(230) } else { Color32::from_rgb(52, 56, 66) };
    let paper = if dark { Color32::from_gray(70) } else { Color32::WHITE };
    let grey = Color32::from_gray(150);
    let yellow = Color32::from_rgb(246, 190, 40);
    let red = Color32::from_rgb(220, 64, 70);
    let green = Color32::from_rgb(46, 160, 90);
    let blue = Color32::from_rgb(52, 120, 220);
    let orange = Color32::from_rgb(240, 140, 40);
    let brown = Color32::from_rgb(140, 92, 56);
    let purple = Color32::from_rgb(140, 90, 200);
    let w = (1.1 * u).max(1.0);
    let poly = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32| pen.polygon(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), c);
    let line = |pen: &mut dyn Pen, pts: &[(f32, f32)], c: Color32, lw: f32| pen.polyline(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), lw, c, false);
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<(f32, f32)> {
        (0..=16).map(|i| { let a = (a0 + (a1 - a0) * i as f32 / 16.0).to_radians(); (cx + rx * a.cos(), cy + ry * a.sin()) }).collect()
    };
    let cloud = |pen: &mut dyn Pen, c: Color32| {
        pen.circle(p(5.5, 8.0), 3.0 * u, c, None);
        pen.circle(p(9.0, 6.5), 3.8 * u, c, None);
        pen.circle(p(12.0, 8.6), 2.6 * u, c, None);
        pen.rect(rc(5.5, 8.0, 12.0, 11.2), 1.5 * u, c, None);
    };
    match name {
        "laptop" => {
            pen.rect(rc(3.0, 3.5, 13.0, 10.5), 0.8 * u, ink, None);
            pen.rect(rc(4.0, 4.5, 12.0, 9.5), 0.3 * u, blue, None);
            poly(pen, &[(1.0, 12.8), (15.0, 12.8), (13.6, 10.8), (2.4, 10.8)], grey);
        }
        "document" | "clipboard" => {
            let top = if name == "clipboard" { 3.0 } else { 1.5 };
            pen.rect(rc(3.5, top, 12.5, 14.5), 1.0 * u, paper, Some((w, ink)));
            if name == "clipboard" {
                pen.rect(rc(6.0, 1.8, 10.0, 4.2), 0.6 * u, brown, None);
            }
            for y in [6.0, 8.0, 10.0, 12.0] {
                line(pen, &[(5.5, y), (10.5, y)], grey, 0.8 * u);
            }
        }
        "folder" => {
            poly(pen, &[(1.5, 4.0), (6.0, 4.0), (7.5, 5.5), (14.5, 5.5), (14.5, 13.5), (1.5, 13.5)], orange);
            pen.rect(rc(1.5, 7.0, 14.5, 13.5), 0.6 * u, yellow, None);
        }
        "pencil" => {
            poly(pen, &[(3.0, 13.0), (11.0, 5.0), (13.0, 7.0), (5.0, 15.0)], yellow);
            poly(pen, &[(3.0, 13.0), (5.0, 15.0), (1.6, 16.0)], Color32::from_rgb(240, 210, 160));
            poly(pen, &[(11.0, 5.0), (12.6, 3.4), (14.6, 5.4), (13.0, 7.0)], red);
        }
        "briefcase" => {
            pen.rect(rc(6.0, 2.5, 10.0, 5.0), 0.8 * u, Color32::TRANSPARENT, Some((w, brown)));
            pen.rect(rc(1.5, 4.5, 14.5, 13.5), 1.2 * u, brown, None);
            line(pen, &[(1.5, 8.5), (14.5, 8.5)], mix(brown, Color32::BLACK, 0.3), w);
        }
        "printer" => {
            pen.rect(rc(4.5, 2.0, 11.5, 6.0), 0.3 * u, paper, Some((w * 0.8, ink)));
            pen.rect(rc(1.5, 5.5, 14.5, 11.5), 1.2 * u, grey, None);
            pen.rect(rc(4.5, 9.5, 11.5, 14.5), 0.3 * u, paper, Some((w * 0.8, ink)));
            pen.circle(p(12.5, 7.5), 0.7 * u, green, None);
        }
        "server" | "database" => {
            if name == "server" {
                for (k, y) in [2.0f32, 6.2, 10.4].iter().enumerate() {
                    pen.rect(rc(2.5, *y, 13.5, *y + 3.6), 0.8 * u, ink, None);
                    pen.circle(p(11.5, *y + 1.8), 0.7 * u, if k == 0 { green } else { blue }, None);
                }
            } else {
                for y in [11.0f32, 7.5, 4.0] {
                    pen.rect(rc(3.0, y - 0.2, 13.0, y + 3.0), 0.0, blue, None);
                    pen.fill_shape(&arc(8.0, y + 3.0, 5.0, 1.6, 0.0, 180.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), blue);
                    line(pen, &arc(8.0, y, 5.0, 1.6, 0.0, 180.0), paper, 0.6 * u);
                }
                pen.fill_shape(&arc(8.0, 3.8, 5.0, 1.6, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), mix(blue, Color32::WHITE, 0.35));
            }
        }
        "wifi" => {
            for (k, rr) in [8.0f32, 5.4, 2.8].iter().enumerate() {
                line(pen, &arc(8.0, 12.5, *rr, *rr, 225.0, 315.0), if k == 0 { ink } else { mix(ink, accent, 0.25 * k as f32) }, 1.6 * u);
            }
            pen.circle(p(8.0, 12.5), 1.4 * u, ink, None);
        }
        "battery" => {
            pen.rect(rc(1.5, 4.5, 13.5, 11.5), 1.2 * u, Color32::TRANSPARENT, Some((1.2 * u, ink)));
            pen.rect(rc(13.5, 6.5, 15.0, 9.5), 0.4 * u, ink, None);
            pen.rect(rc(3.0, 6.0, 10.0, 10.0), 0.4 * u, green, None);
        }
        "bug" => {
            for y in [6.5f32, 9.0, 11.5] {
                line(pen, &[(2.5, y - 1.0), (13.5, y + 1.0)], ink, 0.8 * u);
                line(pen, &[(13.5, y - 1.0), (2.5, y + 1.0)], ink, 0.8 * u);
            }
            pen.circle(p(8.0, 5.0), 2.4 * u, ink, None);
            pen.fill_shape(&arc(8.0, 9.5, 4.0, 5.0, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            line(pen, &[(8.0, 5.0), (8.0, 14.4)], ink, 0.8 * u);
        }
        "code" => {
            pen.rect(rc(1.0, 2.5, 15.0, 13.5), 1.2 * u, ink, None);
            line(pen, &[(5.5, 5.5), (3.0, 8.0), (5.5, 10.5)], green, 1.2 * u);
            line(pen, &[(10.5, 5.5), (13.0, 8.0), (10.5, 10.5)], green, 1.2 * u);
            line(pen, &[(9.0, 4.8), (7.0, 11.2)], paper, 1.0 * u);
        }
        "robot" => {
            line(pen, &[(8.0, 1.5), (8.0, 4.0)], ink, w);
            pen.circle(p(8.0, 1.5), 0.9 * u, red, None);
            pen.rect(rc(3.0, 4.0, 13.0, 12.0), 2.0 * u, grey, None);
            pen.circle(p(6.0, 7.5), 1.2 * u, blue, None);
            pen.circle(p(10.0, 7.5), 1.2 * u, blue, None);
            line(pen, &[(6.0, 10.0), (10.0, 10.0)], ink, w);
            pen.rect(rc(5.0, 12.0, 11.0, 15.0), 0.8 * u, ink, None);
        }
        "rain" | "snow" | "lightning" => {
            cloud(pen, if dark { Color32::from_gray(180) } else { Color32::from_gray(170) });
            match name {
                "rain" => {
                    for x in [5.5f32, 8.5, 11.5] {
                        line(pen, &[(x, 12.5), (x - 1.0, 15.0)], blue, 1.1 * u);
                    }
                }
                "snow" => {
                    for x in [5.0f32, 8.0, 11.0] {
                        pen.circle(p(x, 13.6), 0.9 * u, if dark { Color32::WHITE } else { Color32::from_rgb(150, 190, 235) }, None);
                    }
                }
                _ => poly(pen, &[(9.0, 10.5), (6.0, 13.8), (8.2, 13.8), (7.0, 16.0), (10.8, 12.4), (8.6, 12.4), (10.0, 10.5)], yellow),
            }
        }
        "moon" => {
            // Kreis minus versetzter Kreis, Bögen treffen sich in den Schnittpunkten
            let mut pts = arc(8.0, 8.0, 6.5, 6.5, 23.36, 277.15);
            pts.extend(arc(11.5, 6.0, 5.2, 5.2, 238.83, 61.68));
            pen.fill_shape(&pts.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), yellow);
        }
        "tree" => {
            pen.rect(rc(7.0, 10.0, 9.0, 15.0), 0.3 * u, brown, None);
            pen.circle(p(8.0, 6.5), 4.6 * u, green, None);
            pen.circle(p(5.2, 9.0), 2.8 * u, green, None);
            pen.circle(p(10.8, 9.0), 2.8 * u, green, None);
        }
        "flower" => {
            line(pen, &[(8.0, 9.0), (8.0, 15.0)], green, 1.1 * u);
            for k in 0..6 {
                let a = (k as f32 * 60.0).to_radians();
                pen.circle(p(8.0 + 2.8 * a.cos(), 6.0 + 2.8 * a.sin()), 1.9 * u, Color32::from_rgb(230, 100, 160), None);
            }
            pen.circle(p(8.0, 6.0), 1.6 * u, yellow, None);
        }
        "umbrella" => {
            let mut top = arc(8.0, 8.0, 7.0, 6.0, 180.0, 360.0);
            top.push((8.0, 8.0));
            pen.fill_shape(&top.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            line(pen, &[(8.0, 8.0), (8.0, 13.5)], ink, w);
            line(pen, &arc(9.2, 13.5, 1.2, 1.2, 0.0, 180.0), ink, w);
        }
        "car" => {
            poly(pen, &[(4.0, 8.0), (5.5, 4.5), (10.5, 4.5), (12.0, 8.0)], blue);
            pen.rect(rc(1.5, 7.5, 14.5, 11.5), 1.5 * u, blue, None);
            poly(pen, &[(5.2, 7.6), (6.2, 5.4), (9.8, 5.4), (10.8, 7.6)], paper);
            pen.circle(p(4.8, 11.8), 1.8 * u, ink, None);
            pen.circle(p(11.2, 11.8), 1.8 * u, ink, None);
        }
        "bike" => {
            pen.circle(p(4.0, 10.5), 3.0 * u, Color32::TRANSPARENT, Some((w, ink)));
            pen.circle(p(12.0, 10.5), 3.0 * u, Color32::TRANSPARENT, Some((w, ink)));
            line(pen, &[(4.0, 10.5), (7.0, 6.0), (11.0, 6.0), (12.0, 10.5)], red, w);
            line(pen, &[(7.0, 6.0), (8.5, 10.5), (11.0, 6.0)], red, w);
            line(pen, &[(6.0, 4.5), (8.0, 4.5)], ink, w);
        }
        "plane" => {
            poly(pen, &[(1.5, 8.6), (14.0, 7.2), (15.0, 8.0), (14.0, 8.8)], blue);
            poly(pen, &[(6.0, 8.2), (9.5, 8.0), (5.5, 14.0), (4.0, 14.0)], blue);
            poly(pen, &[(6.0, 8.0), (9.5, 8.0), (5.5, 2.4), (4.0, 2.4)], blue);
            poly(pen, &[(1.5, 8.6), (3.0, 8.4), (2.0, 5.0), (1.0, 5.0)], blue);
        }
        "train" => {
            pen.rect(rc(3.0, 2.0, 13.0, 12.5), 2.0 * u, red, None);
            pen.rect(rc(4.5, 3.5, 11.5, 7.5), 0.6 * u, paper, None);
            pen.circle(p(5.5, 10.0), 0.9 * u, yellow, None);
            pen.circle(p(10.5, 10.0), 0.9 * u, yellow, None);
            line(pen, &[(5.0, 12.5), (3.0, 15.0)], ink, w);
            line(pen, &[(11.0, 12.5), (13.0, 15.0)], ink, w);
        }
        "ship" => {
            poly(pen, &[(1.0, 9.5), (15.0, 9.5), (12.5, 13.5), (3.5, 13.5)], blue);
            pen.rect(rc(5.0, 5.5, 11.0, 9.5), 0.4 * u, paper, Some((w * 0.7, ink)));
            pen.rect(rc(7.0, 2.5, 9.5, 5.5), 0.3 * u, red, None);
            line(pen, &[(1.0, 15.0), (4.0, 14.2), (7.0, 15.0), (10.0, 14.2), (13.0, 15.0)], blue, 0.8 * u);
        }
        "pin" => {
            let mut drop = arc(8.0, 6.0, 4.6, 4.6, 150.0, 390.0);
            drop.push((8.0, 15.0));
            pen.fill_shape(&drop.iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), red);
            pen.circle(p(8.0, 6.0), 1.8 * u, Color32::WHITE, None);
        }
        "coffee" => {
            pen.rect(rc(3.0, 6.0, 11.5, 14.0), 1.5 * u, brown, None);
            pen.circle(p(12.0, 9.5), 2.2 * u, Color32::TRANSPARENT, Some((1.1 * u, brown)));
            for x in [5.5f32, 8.5] {
                line(pen, &[(x, 4.8), (x + 0.6, 3.6), (x, 2.4), (x + 0.6, 1.2)], grey, 0.8 * u);
            }
        }
        "apple" => {
            pen.circle(p(6.3, 9.3), 4.4 * u, red, None);
            pen.circle(p(9.7, 9.3), 4.4 * u, red, None);
            line(pen, &[(8.0, 5.5), (8.6, 2.5)], brown, w);
            poly(pen, &[(8.6, 3.6), (11.5, 2.0), (12.0, 3.4), (9.2, 4.6)], green);
        }
        "cake" => {
            pen.rect(rc(2.0, 8.0, 14.0, 14.5), 1.0 * u, Color32::from_rgb(240, 200, 150), None);
            pen.rect(rc(2.0, 8.0, 14.0, 10.0), 1.0 * u, Color32::from_rgb(230, 110, 150), None);
            for x in [5.0f32, 8.0, 11.0] {
                pen.rect(rc(x - 0.4, 4.5, x + 0.4, 8.0), 0.2 * u, blue, None);
                pen.circle(p(x, 3.8), 0.7 * u, orange, None);
            }
        }
        "pizza" => {
            poly(pen, &[(8.0, 15.0), (1.5, 3.0), (14.5, 3.0)], yellow);
            pen.rect(rc(1.2, 1.8, 14.8, 3.6), 0.9 * u, Color32::from_rgb(210, 150, 80), None);
            for (x, y) in [(6.0, 5.5), (10.0, 6.0), (8.0, 9.5)] {
                pen.circle(p(x, y), 1.1 * u, red, None);
            }
        }
        "graduation" => {
            poly(pen, &[(8.0, 3.0), (15.0, 6.5), (8.0, 10.0), (1.0, 6.5)], ink);
            poly(pen, &[(4.0, 8.0), (12.0, 8.0), (12.0, 12.0), (8.0, 13.5), (4.0, 12.0)], ink);
            line(pen, &[(14.0, 7.0), (14.0, 11.5)], yellow, 0.8 * u);
            pen.circle(p(14.0, 11.8), 0.7 * u, yellow, None);
        }
        "flask" => {
            pen.rect(rc(6.5, 1.5, 9.5, 2.5), 0.3 * u, ink, None);
            poly(pen, &[(6.8, 2.5), (9.2, 2.5), (9.2, 6.5), (13.8, 14.5), (2.2, 14.5), (6.8, 6.5)], Color32::from_gray(225));
            poly(pen, &[(4.4, 10.5), (11.6, 10.5), (13.8, 14.5), (2.2, 14.5)], green);
            pen.circle(p(7.0, 12.5), 0.6 * u, Color32::WHITE, None);
        }
        "medical" => {
            pen.rect(rc(1.5, 1.5, 14.5, 14.5), 2.5 * u, red, None);
            pen.rect(rc(6.5, 3.5, 9.5, 12.5), 0.3 * u, Color32::WHITE, None);
            pen.rect(rc(3.5, 6.5, 12.5, 9.5), 0.3 * u, Color32::WHITE, None);
        }
        "pill" => {
            let rot = |x: f32, y: f32| {
                let (s, c) = (-std::f32::consts::FRAC_1_SQRT_2, std::f32::consts::FRAC_1_SQRT_2);
                (8.0 + (x - 8.0) * c - (y - 8.0) * s, 8.0 + (x - 8.0) * s + (y - 8.0) * c)
            };
            let half = |x0: f32, x1: f32| -> Vec<(f32, f32)> { vec![rot(x0, 5.5), rot(x1, 5.5), rot(x1, 10.5), rot(x0, 10.5)] };
            poly(pen, &half(4.5, 8.0), red);
            poly(pen, &half(8.0, 11.5), paper);
            let (a, b) = (rot(4.5, 8.0), rot(11.5, 8.0));
            pen.circle(p(a.0, a.1), 2.5 * u, red, None);
            pen.circle(p(b.0, b.1), 2.5 * u, paper, Some((0.6 * u, grey)));
        }
        "pulse" => {
            pen.circle(p(5.5, 6.0), 3.3 * u, red.gamma_multiply(0.25), None);
            pen.circle(p(10.5, 6.0), 3.3 * u, red.gamma_multiply(0.25), None);
            line(pen, &[(0.5, 8.5), (4.0, 8.5), (5.5, 5.0), (7.5, 12.5), (9.5, 3.5), (11.0, 8.5), (15.5, 8.5)], red, 1.2 * u);
        }
        "ball" => {
            pen.circle(p(8.0, 8.0), 6.8 * u, paper, Some((w, ink)));
            let hex: Vec<(f32, f32)> = (0..5).map(|k| { let a = (-90.0 + 72.0 * k as f32).to_radians(); (8.0 + 2.6 * a.cos(), 8.0 + 2.6 * a.sin()) }).collect();
            poly(pen, &hex, ink);
            for &(x, y) in &hex {
                line(pen, &[(x, y), (8.0 + (x - 8.0) * 2.4, 8.0 + (y - 8.0) * 2.4)], ink, 0.8 * u);
            }
        }
        "medal" => {
            poly(pen, &[(4.0, 1.0), (7.0, 1.0), (9.0, 7.0), (6.5, 8.0)], blue);
            poly(pen, &[(12.0, 1.0), (9.0, 1.0), (7.0, 7.0), (9.5, 8.0)], red);
            pen.circle(p(8.0, 10.5), 4.2 * u, yellow, Some((w * 0.8, orange)));
            pen.text(p(8.0, 10.6), Align2::CENTER_CENTER, "1", 4.8 * u, true, orange);
        }
        "gift" => {
            pen.rect(rc(2.0, 7.0, 14.0, 14.5), 0.6 * u, red, None);
            pen.rect(rc(1.5, 5.0, 14.5, 7.5), 0.6 * u, mix(red, Color32::BLACK, 0.15), None);
            pen.rect(rc(7.0, 5.0, 9.0, 14.5), 0.0, yellow, None);
            pen.circle(p(6.0, 3.8), 1.8 * u, Color32::TRANSPARENT, Some((1.0 * u, yellow)));
            pen.circle(p(10.0, 3.8), 1.8 * u, Color32::TRANSPARENT, Some((1.0 * u, yellow)));
        }
        "balloon" => {
            pen.fill_shape(&arc(8.0, 6.5, 4.8, 5.6, 0.0, 360.0).iter().map(|&(x, y)| p(x, y)).collect::<Vec<_>>(), purple);
            poly(pen, &[(7.2, 12.4), (8.8, 12.4), (8.0, 11.4)], purple);
            line(pen, &[(8.0, 12.4), (7.2, 13.6), (8.8, 14.6), (8.0, 15.6)], ink, 0.7 * u);
            pen.circle(p(6.3, 4.6), 1.0 * u, Color32::from_white_alpha(140), None);
        }
        "music" => {
            line(pen, &[(6.0, 12.0), (6.0, 3.0), (13.0, 1.5), (13.0, 10.5)], ink, 1.1 * u);
            line(pen, &[(6.0, 5.5), (13.0, 4.0)], ink, 1.1 * u);
            pen.circle(p(4.5, 12.2), 2.0 * u, accent, None);
            pen.circle(p(11.5, 10.7), 2.0 * u, accent, None);
        }
        "happy" | "sad" => {
            pen.circle(p(8.0, 8.0), 7.0 * u, yellow, None);
            pen.circle(p(5.6, 6.2), 0.9 * u, ink, None);
            pen.circle(p(10.4, 6.2), 0.9 * u, ink, None);
            let mouth = if name == "happy" { arc(8.0, 8.6, 3.6, 3.0, 20.0, 160.0) } else { arc(8.0, 13.2, 3.2, 2.4, 200.0, 340.0) };
            line(pen, &mouth, ink, 1.0 * u);
        }
        "thumbs" => {
            pen.rect(rc(1.5, 7.0, 4.5, 14.5), 0.6 * u, blue, None);
            poly(pen, &[(5.0, 7.0), (8.0, 2.0), (9.5, 2.4), (9.0, 6.5), (14.0, 6.5), (14.6, 7.6), (13.0, 14.5), (5.0, 14.5)], yellow);
        }
        _ => pen.rect(r, 4.0 * u, accent.gamma_multiply(0.3), Some((w, accent))),
    }
}
