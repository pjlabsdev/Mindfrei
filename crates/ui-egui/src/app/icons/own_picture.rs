//! Eigene Symbole für die Bildbearbeitung (Fortsetzung von `paint_own`).

use super::*;

/// Kreisbogen um die Mitte, Winkel in Grad im Uhrzeigersinn ab rechts.
fn arc(r: f32, from: f32, to: f32) -> Vec<(f32, f32)> {
    (0..=20)
        .map(|i| {
            let a = (from + (to - from) * i as f32 / 20.0).to_radians();
            (8.0 + r * a.cos(), 8.5 + r * a.sin())
        })
        .collect()
}

pub(super) fn paint_own_picture(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
    let g = G { p, r, s: r.width() / 16.0 };
    let soft = accent.gamma_multiply(0.25);
    match icon {
        Icon::Crop => {
            g.rect(4.5, 4.5, 7.0, 7.0, 0.0, Some(soft), None);
            g.line(&[(4.5, 1.0), (4.5, 11.5), (15.0, 11.5)], c, 1.3);
            g.line(&[(1.0, 4.5), (11.5, 4.5), (11.5, 15.0)], accent, 1.3);
        }
        Icon::RotateRight | Icon::RotateLeft => {
            let m = |x: f32| if icon == Icon::RotateRight { x } else { 16.0 - x };
            let flip = |v: Vec<(f32, f32)>| v.into_iter().map(|(x, y)| (m(x), y)).collect::<Vec<_>>();
            g.line(&flip(arc(5.8, 60.0, 325.0)), c, 1.3);
            let tip = flip(vec![(14.6, 2.0), (14.6, 7.2), (9.6, 5.8)]);
            g.fill(&tip, accent);
        }
        Icon::Flip => {
            for y in [1.0f32, 4.5, 8.0, 11.5] {
                g.line(&[(8.0, y), (8.0, y + 2.2)], c, 1.1);
            }
            g.closed(&[(6.0, 3.5), (6.0, 12.5), (1.0, 12.5)], c, 1.1);
            g.fill(&[(10.0, 3.5), (15.0, 12.5), (10.0, 12.5)], accent);
        }
        Icon::Brightness => {
            // Sonne, rechte Hälfte gefüllt: Helligkeit und Kontrast
            let mut half = arc(3.4, -90.0, 90.0);
            half.push((8.0, 5.1));
            g.fill(&half, accent);
            g.line(&arc(3.4, 0.0, 360.0), c, 1.1);
            for i in 0..8 {
                let a = (i as f32 * 45.0).to_radians();
                g.line(&[(8.0 + 5.3 * a.cos(), 8.5 + 5.3 * a.sin()), (8.0 + 7.0 * a.cos(), 8.5 + 7.0 * a.sin())], c, 1.2);
            }
        }
        Icon::Effects => {
            // Zauberstab mit Funken
            g.line(&[(1.8, 14.2), (9.2, 6.8)], c, 1.8);
            for (x, y, s) in [(11.8f32, 4.2f32, 3.2f32), (4.4, 4.0, 2.0), (13.0, 11.2, 2.0)] {
                g.fill(&[(x, y - s), (x + s * 0.28, y), (x, y + s), (x - s * 0.28, y)], accent);
                g.fill(&[(x - s, y), (x, y - s * 0.28), (x + s, y), (x, y + s * 0.28)], accent);
            }
        }
        Icon::Transparency => {
            for (i, a) in [1.0f32, 0.65, 0.35].into_iter().enumerate() {
                let x = 2.0 + i as f32 * 4.0;
                g.rect(x, 3.0, 4.0, 5.0, 0.0, Some(accent.gamma_multiply(if i % 2 == 0 { a } else { a * 0.4 })), None);
                g.rect(x, 8.0, 4.0, 5.0, 0.0, Some(accent.gamma_multiply(if i % 2 == 0 { a * 0.4 } else { a })), None);
            }
            g.rect(1.5, 2.5, 13.0, 11.0, 1.0, None, Some(c));
        }
        Icon::Compress => {
            g.rect(5.5, 5.5, 5.0, 5.0, 0.5, Some(soft), Some(c));
            for (sx, sy) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                let at = |d: f32| (8.0 - sx * d, 8.0 - sy * d);
                g.line(&[at(7.0), at(4.0)], accent, 1.2);
                let (x, y) = at(3.8);
                g.line(&[(x - sx * 2.4, y), (x, y), (x, y - sy * 2.4)], accent, 1.2);
            }
        }
        Icon::AltText => {
            g.rect(1.5, 1.5, 13.0, 9.0, 1.0, None, Some(c));
            g.circle(5.0, 4.6, 1.2, Some(accent), None);
            g.fill(&[(3.0, 9.3), (7.8, 4.8), (12.6, 9.3)], accent);
            g.line(&[(1.5, 12.7), (14.5, 12.7)], c, 1.1);
            g.line(&[(1.5, 15.0), (10.0, 15.0)], c, 1.1);
        }
        Icon::PicturePos => {
            g.rect(1.5, 4.5, 6.0, 6.0, 0.5, Some(soft), Some(accent));
            for (y, x) in [(2.0f32, 1.5f32), (5.5, 9.5), (9.5, 9.5), (13.5, 1.5)] {
                g.line(&[(x, y), (14.5, y)], c, 1.1);
            }
        }
        _ => super::own_table::paint_own_table(p, r, icon, c, accent),
    }
}
