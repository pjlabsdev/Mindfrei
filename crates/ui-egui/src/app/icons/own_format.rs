//! Eigene Symbole für Ansichten, Format, Seite und Markierung (Fortsetzung von `paint_own`).

use super::*;

/// Eigene Symbole für Ansichten, Format, Seite und Markierung (Fortsetzung von `paint_own`).
pub(super) fn paint_own_format(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
    let side = r.width();
    let g = G { p, r, s: side / 16.0 };
    let soft = c.gamma_multiply(0.35);
    match icon {
        Icon::Kanban => {
            g.rect(1.0, 1.5, 4.0, 13.0, 1.0, None, Some(c));
            g.rect(6.0, 1.5, 4.0, 13.0, 1.0, None, Some(c));
            g.rect(11.0, 1.5, 4.0, 13.0, 1.0, None, Some(c));
            g.rect(1.8, 3.0, 2.4, 2.5, 0.5, Some(accent), None);
            g.rect(1.8, 6.5, 2.4, 2.5, 0.5, Some(accent), None);
            g.rect(6.8, 3.0, 2.4, 2.5, 0.5, Some(accent), None);
            g.rect(11.8, 3.0, 2.4, 2.5, 0.5, Some(accent), None);
        }
        Icon::Update => {
            // Zwei Pfeile im Kreis wie das Windows-Update-Symbol
            let (cx, cy, r) = (8.0f32, 8.0f32, 5.2f32);
            for (d0, d1) in [(200.0f32, 328.0f32), (20.0, 148.0)] {
                let (a0, a1) = (d0.to_radians(), d1.to_radians());
                let arc: Vec<(f32, f32)> = (0..=12)
                    .map(|i| {
                        let a = a0 + (a1 - a0) * i as f32 / 12.0;
                        (cx + r * a.cos(), cy + r * a.sin())
                    })
                    .collect();
                g.line(&arc, c, 1.2);
                // Pfeilspitze am Ende des Bogens, in Laufrichtung
                let (ex, ey) = (cx + r * a1.cos(), cy + r * a1.sin());
                let (tx, ty) = (-a1.sin(), a1.cos());
                let (nx, ny) = (a1.cos(), a1.sin());
                g.fill(&[(ex + 2.4 * tx, ey + 2.4 * ty), (ex - 1.9 * nx, ey - 1.9 * ny), (ex + 1.9 * nx, ey + 1.9 * ny)], accent);
            }
        }
        Icon::Superscript => {
            // x mit kleiner Zwei oben rechts
            g.line(&[(1.5, 6.0), (8.5, 14.0)], c, 1.3);
            g.line(&[(8.5, 6.0), (1.5, 14.0)], c, 1.3);
            g.line(&[(10.0, 3.0), (11.5, 1.5), (13.5, 1.5), (14.5, 2.8), (13.5, 4.5), (10.0, 8.0), (15.0, 8.0)], accent, 1.1);
        }
        Icon::Subscript => {
            g.line(&[(1.5, 2.0), (8.5, 10.0)], c, 1.3);
            g.line(&[(8.5, 2.0), (1.5, 10.0)], c, 1.3);
            g.line(&[(10.0, 9.0), (11.5, 7.5), (13.5, 7.5), (14.5, 8.8), (13.5, 10.5), (10.0, 14.0), (15.0, 14.0)], accent, 1.1);
        }
        Icon::Indent | Icon::Outdent => {
            for (y, x) in [(2.0, 1.0), (5.0, 7.0), (8.0, 7.0), (11.0, 7.0), (14.0, 1.0)] {
                g.line(&[(x, y), (15.0, y)], c, 1.2);
            }
            let (tip, back) = if icon == Icon::Indent { (5.0, 1.5) } else { (1.5, 5.0) };
            g.fill(&[(tip, 8.0), (back, 5.2), (back, 10.8)], accent);
        }
        Icon::LineSpacing => {
            for y in [3.5, 8.0, 12.5] {
                g.line(&[(8.0, y), (15.0, y)], c, 1.2);
            }
            g.line(&[(3.5, 2.0), (3.5, 14.0)], accent, 1.2);
            g.line(&[(1.3, 4.2), (3.5, 2.0), (5.7, 4.2)], accent, 1.2);
            g.line(&[(1.3, 11.8), (3.5, 14.0), (5.7, 11.8)], accent, 1.2);
        }
        Icon::Zoom => {
            g.circle(6.5, 6.5, 5.0, None, Some(c));
            g.line(&[(4.0, 6.5), (9.0, 6.5)], c, 1.2);
            g.line(&[(6.5, 4.0), (6.5, 9.0)], c, 1.2);
            g.line(&[(10.3, 10.3), (15.0, 15.0)], accent, 1.6);
        }
        Icon::Embed => {
            g.rect(1.0, 3.0, 10.0, 9.0, 1.0, None, Some(c));
            g.fill(&[(2.5, 10.5), (5.0, 7.0), (7.5, 10.5)], c);
            g.circle(8.0, 6.0, 1.2, Some(c), None);
            g.line(&[(15.0, 6.0), (15.0, 14.0), (8.0, 14.0)], accent, 1.4);
            g.line(&[(10.0, 12.0), (8.0, 14.0), (10.0, 16.0)], accent, 1.4);
        }
        Icon::Import => {
            g.closed(&[(5.5, 2.0), (11.5, 2.0), (14.0, 4.5), (14.0, 14.0), (5.5, 14.0)], c, 1.1);
            g.line(&[(0.5, 9.0), (9.5, 9.0)], accent, 1.5);
            g.line(&[(7.0, 6.5), (9.5, 9.0), (7.0, 11.5)], accent, 1.5);
        }
        Icon::Balance => {
            g.line(&[(8.0, 2.0), (8.0, 14.0)], c, 1.2);
            g.line(&[(2.0, 4.5), (14.0, 4.5)], c, 1.2);
            g.fill(&[(2.0, 5.0), (0.5, 9.5), (3.5, 9.5)], accent);
            g.fill(&[(14.0, 5.0), (12.5, 9.5), (15.5, 9.5)], accent);
            g.line(&[(5.0, 14.0), (11.0, 14.0)], c, 1.3);
        }
        Icon::Level(_) => {
            g.rect(1.0, 2.0, 5.0, 3.0, 1.0, Some(accent), None);
            g.line(&[(3.5, 5.0), (3.5, 12.5), (7.0, 12.5)], c, 1.0);
            g.line(&[(3.5, 8.5), (7.0, 8.5)], c, 1.0);
            g.rect(7.5, 7.0, 7.0, 3.0, 1.0, None, Some(c));
            g.rect(7.5, 11.0, 7.0, 3.0, 1.0, None, Some(c));
        }
        Icon::Image => {
            g.rect(1.5, 2.5, 13.0, 11.0, 1.5, None, Some(c));
            g.circle(5.0, 6.0, 1.5, Some(accent), None);
            g.fill(&[(2.5, 12.5), (7.0, 7.5), (10.0, 10.5)], c);
            g.fill(&[(7.5, 12.5), (11.0, 8.5), (14.0, 12.5)], accent);
        }
        Icon::Comment => {
            g.rect(1.5, 2.0, 13.0, 9.0, 2.0, None, Some(c));
            g.fill(&[(4.0, 10.8), (8.0, 10.8), (4.0, 14.5)], c);
            g.line(&[(4.0, 5.0), (12.0, 5.0)], accent, 1.1);
            g.line(&[(4.0, 7.8), (10.0, 7.8)], accent, 1.1);
        }
        Icon::Callout => {
            g.rect(4.0, 1.5, 11.0, 7.0, 2.0, Some(accent.gamma_multiply(0.2)), Some(accent));
            g.line(&[(6.5, 8.5), (3.0, 11.5)], accent, 1.2);
            g.rect(0.5, 11.0, 6.0, 4.0, 1.0, Some(c), None);
        }
        Icon::Brush => {
            g.rect(8.0, 1.5, 6.5, 5.0, 1.0, Some(accent), None);
            g.line(&[(11.0, 6.5), (11.0, 8.5), (6.0, 8.5), (6.0, 10.5)], c, 1.2);
            g.rect(5.0, 10.5, 2.2, 4.5, 0.8, Some(c), None);
        }
        Icon::Underline => {
            g.line(&[(4.5, 2.5), (4.5, 8.5)], c, 1.6);
            g.line(&[(11.5, 2.5), (11.5, 8.5)], c, 1.6);
            let arc: Vec<(f32, f32)> = (0..=10).map(|i| {
                let a = std::f32::consts::PI * i as f32 / 10.0;
                (8.0 - 3.5 * a.cos(), 8.5 + 3.0 * a.sin())
            }).collect();
            g.line(&arc, c, 1.6);
            g.line(&[(3.0, 14.5), (13.0, 14.5)], accent, 1.4);
        }
        Icon::Strike => {
            g.line(&[(11.5, 4.0), (10.0, 2.8), (6.0, 2.8), (4.5, 4.5), (6.0, 6.8), (10.0, 8.8), (11.5, 11.0), (10.0, 13.2), (6.0, 13.2), (4.5, 12.0)], c, 1.5);
            g.line(&[(2.5, 8.0), (13.5, 8.0)], accent, 1.4);
        }
        Icon::AlignLeft | Icon::AlignCenter | Icon::AlignRight => {
            for (i, w) in [12.0f32, 8.0, 12.0, 7.0].iter().enumerate() {
                let y = 3.5 + i as f32 * 3.0;
                let x0 = match icon {
                    Icon::AlignLeft => 2.0,
                    Icon::AlignCenter => 8.0 - w / 2.0,
                    _ => 14.0 - w,
                };
                g.line(&[(x0, y), (x0 + w, y)], c, 1.3);
            }
        }
        Icon::ClearFormat => {
            g.line(&[(3.0, 3.0), (11.0, 3.0)], c, 1.4);
            g.line(&[(7.0, 3.0), (5.0, 13.0)], c, 1.6);
            g.line(&[(9.5, 9.5), (14.0, 14.0)], accent, 1.4);
            g.line(&[(14.0, 9.5), (9.5, 14.0)], accent, 1.4);
        }
        Icon::Highlight => {
            g.line(&[(4.0, 11.0), (10.5, 3.5), (13.0, 6.0), (6.5, 13.5), (4.0, 11.0)], c, 1.3);
            g.line(&[(2.0, 15.0), (14.5, 15.0)], Color32::from_rgb(0xf2, 0xc9, 0x4c), 2.2);
        }
        Icon::Settings => {
            let pts: Vec<(f32, f32)> = (0..=48).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 48.0;
                let r = if (i / 3) % 2 == 0 { 6.3 } else { 4.9 };
                (8.0 + r * a.cos(), 8.0 + r * a.sin())
            }).collect();
            g.line(&pts, c, 1.3);
            let inner: Vec<(f32, f32)> = (0..=24).map(|i| {
                let a = std::f32::consts::TAU * i as f32 / 24.0;
                (8.0 + 2.2 * a.cos(), 8.0 + 2.2 * a.sin())
            }).collect();
            g.line(&inner, accent, 1.3);
        }
        Icon::Italic => {
            g.line(&[(9.5, 2.5), (6.5, 13.5)], c, 1.8);
            g.line(&[(7.0, 2.5), (12.5, 2.5)], c, 1.4);
            g.line(&[(3.5, 13.5), (9.0, 13.5)], c, 1.4);
        }
        Icon::FontBigger | Icon::FontSmaller => {
            g.line(&[(1.5, 14.0), (5.5, 3.0), (9.5, 14.0)], c, 1.4);
            g.line(&[(3.0, 10.0), (8.0, 10.0)], c, 1.2);
            if icon == Icon::FontBigger {
                g.line(&[(11.0, 6.0), (13.0, 3.5), (15.0, 6.0)], accent, 1.3);
            } else {
                g.line(&[(11.0, 3.5), (13.0, 6.0), (15.0, 3.5)], accent, 1.3);
            }
        }
        Icon::ChangeCase => {
            // großes A und kleines a
            g.line(&[(1.0, 14.0), (5.0, 2.5), (9.0, 14.0)], c, 1.4);
            g.line(&[(2.5, 10.0), (7.5, 10.0)], c, 1.2);
            g.circle(12.0, 11.5, 2.3, None, Some(accent));
            g.line(&[(14.3, 8.5), (14.3, 14.0)], accent, 1.3);
        }
        Icon::TextColor => {
            g.line(&[(3.0, 11.0), (8.0, 1.5), (13.0, 11.0)], c, 1.4);
            g.line(&[(5.0, 7.5), (11.0, 7.5)], c, 1.2);
            g.rect(1.5, 12.5, 13.0, 2.5, 0.5, Some(accent), None);
        }
        Icon::Spacing => {
            g.rect(1.0, 6.5, 4.0, 3.0, 1.0, Some(c), None);
            g.rect(11.0, 6.5, 4.0, 3.0, 1.0, Some(c), None);
            g.line(&[(5.5, 8.0), (10.5, 8.0)], accent, 1.2);
            g.line(&[(7.0, 6.5), (5.5, 8.0), (7.0, 9.5)], accent, 1.1);
            g.line(&[(9.0, 6.5), (10.5, 8.0), (9.0, 9.5)], accent, 1.1);
        }
        Icon::Grid => {
            for y in [3.0, 8.0, 13.0] {
                for x in [3.0, 8.0, 13.0] {
                    g.circle(x, y, 1.0, Some(if x == 8.0 && y == 8.0 { accent } else { c }), None);
                }
            }
        }
        Icon::Zen => {
            g.circle(8.0, 8.0, 6.5, None, Some(c));
            g.circle(8.0, 8.0, 2.0, Some(accent), None);
        }
        Icon::Selection => {
            for (a, b) in [((1.0, 1.0), (5.0, 1.0)), ((11.0, 1.0), (15.0, 1.0)), ((1.0, 15.0), (5.0, 15.0)), ((11.0, 15.0), (15.0, 15.0))] {
                g.line(&[a, b], c, 1.2);
            }
            g.rect(4.0, 5.5, 8.0, 5.0, 1.5, Some(accent), None);
        }
        Icon::Print => {
            g.rect(4.0, 1.5, 8.0, 4.0, 0.5, None, Some(c));
            g.rect(1.5, 5.5, 13.0, 6.0, 1.5, Some(c.gamma_multiply(0.15)), Some(c));
            g.rect(4.0, 9.5, 8.0, 5.0, 0.5, Some(Color32::WHITE), Some(c));
            g.circle(12.5, 7.5, 0.8, Some(accent), None);
        }
        Icon::Paper => {
            // Blatt mit gestricheltem Rand und kleiner Map
            g.closed(&[(2.5, 1.5), (13.5, 1.5), (13.5, 14.5), (2.5, 14.5)], c, 1.1);
            for (a, b) in [((4.5, 3.5), (11.5, 3.5)), ((4.5, 12.5), (11.5, 12.5))] {
                g.line(&[a, (a.0 + 2.0, a.1)], soft, 0.9);
                g.line(&[(b.0 - 2.0, b.1), b], soft, 0.9);
            }
            g.rect(6.0, 7.0, 4.0, 2.4, 0.8, Some(accent), None);
            g.line(&[(10.0, 8.2), (11.8, 6.0)], c, 0.9);
            g.line(&[(6.0, 8.2), (4.2, 10.2)], c, 0.9);
        }
        Icon::Portrait => {
            g.rect(4.0, 1.5, 8.0, 13.0, 1.0, Some(accent.gamma_multiply(0.18)), Some(c));
            g.line(&[(6.0, 5.0), (10.0, 5.0)], accent, 1.2);
        }
        Icon::Landscape => {
            g.rect(1.5, 4.0, 13.0, 8.0, 1.0, Some(accent.gamma_multiply(0.18)), Some(c));
            g.line(&[(4.0, 6.5), (9.0, 6.5)], accent, 1.2);
        }
        Icon::Marker => {
            g.fill(&[(5.0, 10.5), (11.0, 2.5), (14.0, 5.0), (8.0, 13.0)], c);
            g.fill(&[(5.0, 10.5), (8.0, 13.0), (5.5, 14.0), (3.5, 12.0)], c);
            g.rect(1.0, 14.0, 14.0, 1.8, 0.5, Some(accent), None);
        }
        _ => super::own_picture::paint_own_picture(p, r, icon, c, accent),
    }
}
