//! Eigene Symbole für Bedienelemente, Einfügen, Formen und Linien (Fortsetzung von `paint_own`).

use super::*;

/// Eigene Symbole für Bedienelemente, Einfügen, Formen und Linien (Fortsetzung von `paint_own`).
pub(super) fn paint_own_insert(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
    let side = r.width();
    let g = G { p, r, s: side / 16.0 };
    let soft = c.gamma_multiply(0.35);
    match icon {
        Icon::Close => {
            g.line(&[(3.5, 3.5), (12.5, 12.5)], c, 1.4);
            g.line(&[(12.5, 3.5), (3.5, 12.5)], c, 1.4);
        }
        Icon::Chevron => g.line(&[(4.0, 6.0), (8.0, 10.0), (12.0, 6.0)], c, 1.3),
        Icon::More => {
            for x in [3.5, 8.0, 12.5] {
                g.circle(x, 8.0, 1.2, Some(c), None);
            }
        }
        Icon::Plus => {
            g.line(&[(8.0, 3.0), (8.0, 13.0)], c, 1.3);
            g.line(&[(3.0, 8.0), (13.0, 8.0)], c, 1.3);
        }
        Icon::Minus => g.line(&[(3.0, 8.0), (13.0, 8.0)], c, 1.3),
        Icon::Share => {
            g.line(&[(8.0, 10.5), (8.0, 1.8)], c, 1.2);
            g.line(&[(5.0, 4.8), (8.0, 1.8), (11.0, 4.8)], c, 1.2);
            g.line(&[(5.5, 7.0), (3.0, 7.0), (3.0, 14.0), (13.0, 14.0), (13.0, 7.0), (10.5, 7.0)], c, 1.1);
        }
        Icon::Sun => {
            g.circle(8.0, 8.0, 3.0, Some(soft), Some(c));
            for i in 0..8 {
                let (y, x) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                g.line(&[(8.0 + 4.6 * x, 8.0 + 4.6 * y), (8.0 + 6.6 * x, 8.0 + 6.6 * y)], c, 1.1);
            }
        }
        Icon::PaperLight | Icon::PaperDark => {
            let dark = icon == Icon::PaperDark;
            g.rect(3.0, 1.5, 10.0, 13.0, 0.5, dark.then_some(soft), Some(c));
            g.circle(8.0, 8.5, 2.4, dark.then_some(c), Some(c));
        }
        Icon::Moon => {
            g.circle(8.0, 8.0, 6.0, None, Some(c));
            let half: Vec<(f32, f32)> = (0..=12)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                    (8.0 + 6.0 * a.cos(), 8.0 + 6.0 * a.sin())
                })
                .collect();
            let mut poly = half.clone();
            poly.push((8.0, 14.0));
            g.fill(&[(8.0, 2.0), (14.0, 8.0), (8.0, 14.0)], c);
            g.line(&half, c, 1.1);
        }
        Icon::Lock => {
            g.line(&[(5.0, 7.0), (5.0, 4.8), (5.6, 3.0), (6.8, 1.9), (8.0, 1.6), (9.2, 1.9), (10.4, 3.0), (11.0, 4.8), (11.0, 7.0)], c, 1.4);
            g.rect(3.0, 7.0, 10.0, 7.5, 1.2, Some(accent), None);
            g.circle(8.0, 10.2, 1.1, Some(Color32::WHITE), None);
            g.line(&[(8.0, 10.6), (8.0, 12.6)], Color32::WHITE, 1.2);
        }
        Icon::Command => {
            g.circle(6.5, 6.5, 4.8, None, Some(c));
            g.line(&[(10.0, 10.0), (14.5, 14.5)], c, 1.8);
            g.line(&[(4.6, 5.2), (6.0, 6.5), (4.6, 7.8)], accent, 1.1);
        }
        Icon::Paste => {
            g.rect(2.5, 2.5, 9.0, 12.0, 1.2, None, Some(c));
            g.rect(5.0, 1.2, 4.0, 2.6, 0.8, Some(c), None);
            g.rect(7.0, 6.5, 7.5, 8.5, 1.0, Some(accent.gamma_multiply(0.25)), Some(accent));
            for y in [9.0, 11.5] {
                g.line(&[(8.7, y), (12.8, y)], accent, 1.0);
            }
        }
        Icon::Cut => {
            g.circle(4.5, 12.0, 2.3, None, Some(c));
            g.circle(11.5, 12.0, 2.3, None, Some(c));
            g.line(&[(6.0, 10.3), (11.5, 2.0)], c, 1.2);
            g.line(&[(10.0, 10.3), (4.5, 2.0)], accent, 1.2);
        }
        Icon::Copy => {
            g.rect(2.0, 1.5, 8.5, 10.0, 1.2, None, Some(c));
            g.rect(5.5, 4.5, 8.5, 10.0, 1.2, Some(Color32::TRANSPARENT), Some(accent));
        }
        Icon::Duplicate => {
            g.rect(1.0, 6.0, 5.0, 4.0, 1.0, Some(c), None);
            g.line(&[(6.0, 8.0), (8.0, 8.0)], c, 1.1);
            g.branch((8.0, 8.0), (10.5, 4.0), c, 1.2);
            g.branch((8.0, 8.0), (10.5, 12.0), accent, 1.2);
            g.line(&[(10.5, 4.0), (15.0, 4.0)], c, 1.4);
            g.line(&[(10.5, 12.0), (15.0, 12.0)], accent, 1.4);
        }
        Icon::Floating => {
            // verbundenes Thema unten, daneben ein loses ohne Linie
            g.rect(0.8, 9.6, 8.0, 4.8, 1.6, Some(c), None);
            g.rect(5.6, 1.6, 9.6, 5.6, 1.6, None, Some(accent));
        }
        Icon::Relation => {
            g.rect(0.5, 10.0, 5.0, 4.0, 1.0, Some(c), None);
            g.rect(10.5, 2.0, 5.0, 4.0, 1.0, Some(c), None);
            g.branch((3.0, 10.0), (10.5, 4.0), accent, 1.3);
            g.fill(&[(10.8, 4.0), (8.2, 2.6), (8.4, 5.6)], accent);
        }
        Icon::Boundary => {
            g.rect(1.0, 2.0, 14.0, 12.0, 3.5, Some(accent.gamma_multiply(0.18)), Some(accent));
            g.rect(3.5, 6.5, 4.0, 3.0, 1.0, Some(c), None);
            g.line(&[(7.5, 8.0), (11.5, 5.5)], c, 1.0);
            g.line(&[(7.5, 8.0), (11.5, 10.5)], c, 1.0);
        }
        Icon::Summary => {
            for y in [2.5, 8.0, 13.5] {
                g.line(&[(1.0, y), (5.5, y)], c, 1.3);
            }
            g.line(&[(6.5, 2.0), (8.0, 3.0), (8.0, 6.8), (9.6, 8.0), (8.0, 9.2), (8.0, 13.0), (6.5, 14.0)], accent, 1.2);
            g.rect(11.0, 6.0, 4.5, 4.0, 1.0, None, Some(accent));
        }
        Icon::Task => {
            g.rect(2.0, 2.0, 12.0, 12.0, 2.0, None, Some(c));
            g.line(&[(4.5, 8.0), (7.0, 10.5), (11.5, 5.0)], accent, 1.6);
        }
        Icon::Tag => {
            g.closed(&[(1.5, 2.0), (8.0, 2.0), (14.5, 8.5), (8.5, 14.5), (1.5, 8.0)], c, 1.1);
            g.circle(5.0, 5.5, 1.4, Some(accent), None);
        }
        Icon::Smiley => {
            g.circle(8.0, 8.0, 6.5, Some(accent.gamma_multiply(0.85)), None);
            g.circle(5.8, 6.3, 0.9, Some(Color32::WHITE), None);
            g.circle(10.2, 6.3, 0.9, Some(Color32::WHITE), None);
            g.line(&[(5.0, 9.6), (8.0, 11.8), (11.0, 9.6)], Color32::WHITE, 1.2);
        }
        Icon::ShapeUnderline => {
            g.line(&[(3.0, 7.0), (13.0, 7.0)], soft, 1.4);
            g.line(&[(1.5, 11.0), (14.5, 11.0)], accent, 1.8);
        }
        Icon::ShapeRounded => g.rect(1.5, 4.0, 13.0, 8.0, 2.5, Some(accent.gamma_multiply(0.2)), Some(accent)),
        Icon::ShapeRect => g.rect(1.5, 4.0, 13.0, 8.0, 0.3, Some(accent.gamma_multiply(0.2)), Some(accent)),
        Icon::ShapeCapsule => g.rect(1.0, 4.5, 14.0, 7.0, 3.5, Some(accent.gamma_multiply(0.2)), Some(accent)),
        Icon::ShapePlain => {
            g.line(&[(3.0, 6.0), (13.0, 6.0)], c, 1.3);
            g.line(&[(3.0, 10.0), (10.0, 10.0)], c, 1.3);
        }
        Icon::LineCurve => g.branch((1.0, 13.0), (15.0, 3.0), accent, 1.5),
        Icon::LineTaper => {
            g.branch((1.0, 13.0), (15.0, 3.0), accent, 1.0);
            g.branch((1.0, 13.5), (8.0, 8.0), accent, 2.4);
        }
        Icon::LineElbow => g.line(&[(1.0, 13.0), (7.0, 13.0), (7.0, 3.0), (15.0, 3.0)], accent, 1.5),
        Icon::LineStraight => g.line(&[(1.0, 13.0), (15.0, 3.0)], accent, 1.5),
        Icon::LineRoundElbow => g.line(&[(1.0, 13.0), (4.5, 13.0), (6.4, 12.4), (7.0, 10.5), (7.0, 5.5), (7.6, 3.6), (9.5, 3.0), (15.0, 3.0)], accent, 1.5),
        Icon::Spelling => {
            g.line(&[(1.0, 10.0), (3.5, 2.0), (6.0, 10.0)], c, 1.3);
            g.line(&[(2.1, 7.0), (4.9, 7.0)], c, 1.2);
            g.line(&[(8.0, 2.0), (8.0, 10.0)], c, 1.3);
            g.circle(9.9, 8.1, 1.9, None, Some(c));
            g.line(&[(6.0, 12.2), (8.6, 14.8), (15.0, 8.0)], Color32::from_rgb(40, 150, 70), 1.6);
        }
        Icon::LineArc => g.line(&[(2.0, 13.0), (2.3, 9.5), (3.4, 6.8), (5.4, 4.7), (8.2, 3.4), (11.5, 3.0), (15.0, 3.0)], accent, 1.5),
        Icon::Numbering => {
            for (i, y) in [3.5, 8.0, 12.5].iter().enumerate() {
                let _ = i;
                g.circle(2.8, *y, 1.6, Some(accent), None);
                g.line(&[(6.0, *y), (15.0, *y)], c, 1.2);
            }
        }
        Icon::Rainbow => {
            for (i, col) in [0xE5484Du32, 0xF2C230, 0x2BA471, 0x2F7DD1].iter().enumerate() {
                let cc = Color32::from_rgb((col >> 16) as u8, (col >> 8) as u8, *col as u8);
                let r = 7.0 - i as f32 * 1.5;
                let arc: Vec<(f32, f32)> = (0..=10)
                    .map(|k| {
                        let a = std::f32::consts::PI + std::f32::consts::PI * k as f32 / 10.0;
                        (8.0 + r * a.cos(), 12.5 + r * a.sin())
                    })
                    .collect();
                g.line(&arc, cc, 1.3);
            }
        }
        Icon::Outline => {
            for (x, y) in [(1.5, 3.0), (4.5, 6.5), (4.5, 10.0), (1.5, 13.5)] {
                g.circle(x + 0.5, y, 1.0, Some(accent), None);
                g.line(&[(x + 2.5, y), (15.0, y)], c, 1.2);
            }
        }
        Icon::Gantt => {
            g.line(&[(1.0, 1.5), (1.0, 14.5), (15.0, 14.5)], c, 1.0);
            g.rect(3.0, 3.0, 6.0, 2.6, 1.0, Some(accent), None);
            g.rect(6.0, 7.0, 7.0, 2.6, 1.0, Some(accent.gamma_multiply(0.7)), None);
            g.rect(9.0, 11.0, 5.0, 2.0, 1.0, Some(c), None);
        }
        Icon::Present => {
            g.rect(1.0, 2.0, 14.0, 9.5, 1.0, None, Some(c));
            g.fill(&[(6.5, 4.5), (11.0, 6.8), (6.5, 9.0)], accent);
            g.line(&[(8.0, 11.5), (8.0, 14.5)], c, 1.1);
            g.line(&[(5.0, 14.5), (11.0, 14.5)], c, 1.1);
        }
        Icon::Focus => {
            for (a, b, cc) in [((1.5, 5.0), (1.5, 1.5), (5.0, 1.5)), ((11.0, 1.5), (14.5, 1.5), (14.5, 5.0)), ((14.5, 11.0), (14.5, 14.5), (11.0, 14.5)), ((5.0, 14.5), (1.5, 14.5), (1.5, 11.0))] {
                g.line(&[a, b, cc], c, 1.3);
            }
            g.circle(8.0, 8.0, 2.6, Some(accent), None);
        }
        Icon::Sort => {
            g.line(&[(4.0, 2.0), (4.0, 14.0)], c, 1.2);
            g.line(&[(1.5, 11.5), (4.0, 14.0), (6.5, 11.5)], c, 1.2);
            g.line(&[(8.5, 3.0), (14.5, 3.0)], accent, 1.2);
            g.line(&[(8.5, 7.0), (13.0, 7.0)], accent, 1.2);
            g.line(&[(8.5, 11.0), (11.0, 11.0)], accent, 1.2);
        }
        Icon::Replace => {
            g.line(&[(2.0, 5.0), (12.0, 5.0)], c, 1.3);
            g.line(&[(9.5, 2.5), (12.0, 5.0), (9.5, 7.5)], c, 1.3);
            g.line(&[(14.0, 11.0), (4.0, 11.0)], accent, 1.3);
            g.line(&[(6.5, 8.5), (4.0, 11.0), (6.5, 13.5)], accent, 1.3);
        }
        Icon::Formula => {
            // Wurzelzeichen mit Strich und x
            g.line(&[(1.0, 9.0), (3.0, 8.0), (5.5, 14.0), (8.5, 2.0), (15.0, 2.0)], c, 1.3);
            g.line(&[(9.5, 6.5), (14.0, 12.5)], accent, 1.4);
            g.line(&[(14.0, 6.5), (9.5, 12.5)], accent, 1.4);
        }
        Icon::Table => {
            g.rect(1.5, 2.5, 13.0, 11.0, 1.5, None, Some(c));
            g.rect(1.5, 2.5, 13.0, 3.5, 1.5, Some(accent), None);
            g.line(&[(1.5, 9.5), (14.5, 9.5)], c, 1.0);
            g.line(&[(6.0, 2.5), (6.0, 13.5)], c, 1.0);
            g.line(&[(10.5, 2.5), (10.5, 13.5)], c, 1.0);
        }
        Icon::Clipart => {
            g.circle(6.0, 6.0, 4.5, Some(accent), None);
            g.fill(&[(8.0, 15.0), (11.5, 7.5), (15.0, 15.0)], c);
            g.rect(1.0, 10.5, 5.5, 4.5, 1.0, None, Some(c));
        }
        Icon::Brainstorm => {
            // Glühbirne mit Strahlen
            g.circle(8.0, 7.0, 4.2, None, Some(accent));
            g.line(&[(6.3, 11.5), (6.3, 13.5), (9.7, 13.5), (9.7, 11.5)], c, 1.1);
            g.line(&[(8.0, 0.5), (8.0, 1.8)], c, 1.1);
            g.line(&[(1.5, 7.0), (2.8, 7.0)], c, 1.1);
            g.line(&[(13.2, 7.0), (14.5, 7.0)], c, 1.1);
            g.line(&[(3.2, 2.2), (4.1, 3.1)], c, 1.1);
            g.line(&[(12.8, 2.2), (11.9, 3.1)], c, 1.1);
        }
        _ => super::own_format::paint_own_format(p, r, icon, c, accent),
    }
}
