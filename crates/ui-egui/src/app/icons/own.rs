//! Selbst gezeichnete Symbole der Oberfläche.

use super::*;

/// Eigene Zeichnung eines Symbols (Rückfall ohne Fluent-Gegenstück).
pub(super) fn paint_own(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
    let side = r.width();
    let g = G { p, r, s: side / 16.0 };
    let soft = c.gamma_multiply(0.35);
    match icon {
        Icon::New => {
            g.closed(&[(3.5, 1.5), (9.5, 1.5), (12.5, 4.5), (12.5, 14.5), (3.5, 14.5)], c, 1.1);
            g.line(&[(9.5, 1.5), (9.5, 4.5), (12.5, 4.5)], c, 1.1);
            g.line(&[(11.5, 9.0), (11.5, 15.0)], accent, 1.6);
            g.line(&[(8.5, 12.0), (14.5, 12.0)], accent, 1.6);
        }
        Icon::Open => {
            g.closed(&[(1.5, 3.0), (6.0, 3.0), (7.5, 4.5), (13.0, 4.5), (13.0, 6.5)], c, 1.1);
            g.line(&[(1.5, 3.0), (1.5, 13.5)], c, 1.1);
            g.fill(&[(1.5, 13.5), (4.0, 7.0), (15.0, 7.0), (12.5, 13.5)], accent.gamma_multiply(0.85));
        }
        Icon::Save => {
            g.rect(2.0, 2.0, 12.0, 12.0, 1.5, None, Some(c));
            g.rect(4.5, 2.0, 6.5, 4.0, 0.0, Some(accent), None);
            g.rect(4.0, 8.5, 8.0, 5.5, 0.5, None, Some(c));
        }
        Icon::Export => {
            g.closed(&[(2.5, 2.0), (8.5, 2.0), (11.0, 4.5), (11.0, 14.0), (2.5, 14.0)], c, 1.1);
            g.line(&[(6.0, 9.5), (15.0, 9.5)], accent, 1.5);
            g.line(&[(12.5, 7.0), (15.0, 9.5), (12.5, 12.0)], accent, 1.5);
        }
        Icon::Child => {
            g.rect(1.0, 6.0, 6.0, 4.0, 1.0, Some(c), None);
            g.branch((7.0, 8.0), (10.0, 3.5), soft, 1.2);
            g.line(&[(10.0, 3.5), (15.0, 3.5)], soft, 1.2);
            g.branch((7.0, 8.0), (10.0, 12.5), accent, 1.4);
            g.line(&[(10.0, 12.5), (15.0, 12.5)], accent, 1.6);
        }
        Icon::Sibling | Icon::SiblingBefore => {
            // der neue Punkt in der Akzentfarbe, unter bzw. über dem vorhandenen
            let (new, old) = if icon == Icon::Sibling { (12.0, 4.0) } else { (4.0, 12.0) };
            g.rect(1.0, 6.0, 5.0, 4.0, 1.0, Some(soft), None);
            g.branch((6.0, 8.0), (9.0, old), c, 1.2);
            g.line(&[(9.0, old), (15.0, old)], c, 1.4);
            g.branch((6.0, 8.0), (9.0, new), accent, 1.4);
            g.line(&[(9.0, new), (15.0, new)], accent, 1.6);
        }
        Icon::MainBranch => {
            g.rect(5.0, 6.0, 6.0, 4.0, 2.0, Some(c), None);
            g.branch((11.0, 8.0), (15.0, 3.0), soft, 1.4);
            g.branch((5.0, 8.0), (1.0, 3.0), soft, 1.4);
            g.branch((11.0, 8.0), (15.0, 13.0), accent, 1.8);
        }
        Icon::ToMainBranch => {
            // Punkt wandert an die Mitte
            g.rect(1.0, 6.0, 5.0, 4.0, 2.0, Some(c), None);
            g.rect(10.5, 11.0, 4.5, 3.5, 1.0, Some(soft), None);
            g.line(&[(12.7, 9.5), (12.7, 8.0), (8.0, 8.0)], accent, 1.5);
            g.line(&[(10.3, 5.7), (8.0, 8.0), (10.3, 10.3)], accent, 1.5);
        }
        Icon::Edit => {
            g.line(&[(3.0, 13.0), (4.0, 10.0), (11.5, 2.5), (13.5, 4.5), (6.0, 12.0), (3.0, 13.0)], c, 1.1);
            g.line(&[(10.0, 4.0), (12.0, 6.0)], c, 1.1);
            g.line(&[(8.0, 14.5), (15.0, 14.5)], accent, 1.4);
        }
        Icon::Delete => {
            g.line(&[(2.5, 4.0), (13.5, 4.0)], c, 1.2);
            g.line(&[(6.0, 4.0), (6.5, 2.0), (9.5, 2.0), (10.0, 4.0)], c, 1.1);
            g.closed(&[(3.8, 4.0), (12.2, 4.0), (11.3, 14.5), (4.7, 14.5)], c, 1.1);
            g.line(&[(6.7, 6.5), (6.9, 12.0)], accent, 1.2);
            g.line(&[(9.3, 6.5), (9.1, 12.0)], accent, 1.2);
        }
        Icon::Undo | Icon::Redo => {
            let m = |x: f32| if icon == Icon::Undo { x } else { 16.0 - x };
            g.line(&[(m(4.0), 6.0), (m(10.0), 6.0)], c, 1.3);
            g.branch((m(10.0), 6.0), (m(10.0), 13.0), c, 1.3);
            let pts: Vec<(f32, f32)> = vec![(m(3.0), 6.0), (m(6.5), 2.8), (m(6.5), 9.2)];
            g.fill(&pts, accent);
            // runder Bogen rechts
            let cx = m(10.5);
            let steps = 10;
            let arc: Vec<(f32, f32)> = (0..=steps)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / steps as f32;
                    let x = if icon == Icon::Undo { cx + 3.5 * a.cos() } else { cx - 3.5 * a.cos() };
                    (x, 9.5 + 3.5 * a.sin())
                })
                .collect();
            g.line(&arc, c, 1.3);
            g.line(&[(m(10.5), 13.0), (m(5.0), 13.0)], c, 1.3);
        }
        Icon::Up | Icon::Down => {
            let f = |y: f32| if icon == Icon::Up { y } else { 16.0 - y };
            g.line(&[(8.0, f(3.0)), (8.0, f(14.0))], c, 1.3);
            g.fill(&[(8.0, f(1.5)), (12.5, f(6.5)), (3.5, f(6.5))], accent);
        }
        Icon::Fold => {
            g.rect(1.0, 6.0, 6.0, 4.0, 1.0, Some(c), None);
            g.line(&[(7.0, 8.0), (10.0, 8.0)], c, 1.2);
            g.circle(12.5, 8.0, 3.0, Some(accent), None);
            g.line(&[(11.0, 8.0), (14.0, 8.0)], Color32::WHITE, 1.2);
        }
        Icon::Bold => {
            g.line(&[(4.5, 2.5), (4.5, 13.5)], c, 2.0);
            g.line(&[(4.5, 2.5), (9.0, 2.5)], c, 2.0);
            let arc = |cy: f32, rr: f32| -> Vec<(f32, f32)> {
                (0..=10)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 10.0;
                        (9.0 + rr * a.cos(), cy + rr * a.sin())
                    })
                    .collect()
            };
            g.line(&arc(5.25, 2.75), c, 2.0);
            g.line(&[(4.5, 8.0), (9.5, 8.0)], c, 2.0);
            let mut b = arc(10.75, 2.75);
            for p in &mut b {
                p.0 += 0.5;
            }
            g.line(&b, c, 2.0);
            g.line(&[(4.5, 13.5), (9.5, 13.5)], c, 2.0);
        }
        Icon::Note => {
            g.closed(&[(2.5, 1.5), (13.5, 1.5), (13.5, 10.5), (9.5, 14.5), (2.5, 14.5)], c, 1.1);
            g.line(&[(13.5, 10.5), (9.5, 10.5), (9.5, 14.5)], c, 1.1);
            for y in [4.5, 7.0, 9.5] {
                g.line(&[(5.0, y), (11.0, y)], accent, 1.2);
            }
        }
        Icon::Link => {
            let [a, b, bar] = crate::app::draw::link_glyph(r.center(), side);
            for (pts, col) in [(a, c), (b, c), (bar, accent)] {
                p.add(egui::Shape::line(pts, Stroke::new(1.3 * g.s, col)));
            }
        }
        Icon::LayoutMind => {
            g.rect(5.5, 6.5, 5.0, 3.0, 1.5, Some(accent), None);
            for (a, b) in [((10.5, 8.0), (15.0, 3.5)), ((10.5, 8.0), (15.0, 12.5)), ((5.5, 8.0), (1.0, 3.5)), ((5.5, 8.0), (1.0, 12.5))] {
                g.branch(a, b, c, 1.2);
            }
        }
        Icon::LayoutLogic => {
            g.rect(0.5, 6.5, 5.0, 3.0, 1.5, Some(accent), None);
            for y in [2.5, 8.0, 13.5] {
                g.branch((5.5, 8.0), (10.0, y), c, 1.2);
                g.line(&[(10.0, y), (15.0, y)], c, 1.2);
            }
        }
        Icon::LayoutOrg => {
            g.rect(5.5, 1.0, 5.0, 3.0, 1.5, Some(accent), None);
            g.line(&[(8.0, 4.0), (8.0, 7.0)], c, 1.2);
            g.line(&[(2.5, 7.0), (13.5, 7.0)], c, 1.2);
            for x in [2.5, 8.0, 13.5] {
                g.line(&[(x, 7.0), (x, 10.0)], c, 1.2);
                g.rect(x - 2.0, 10.0, 4.0, 3.0, 1.0, None, Some(c));
            }
        }
        Icon::Fit => {
            for (a, b, cc) in [((1.5, 5.0), (1.5, 1.5), (5.0, 1.5)), ((11.0, 1.5), (14.5, 1.5), (14.5, 5.0)), ((14.5, 11.0), (14.5, 14.5), (11.0, 14.5)), ((5.0, 14.5), (1.5, 14.5), (1.5, 11.0))] {
                g.line(&[a, b, cc], c, 1.3);
            }
            g.rect(5.0, 6.0, 6.0, 4.0, 2.0, Some(accent), None);
        }
        Icon::ZoomIn | Icon::ZoomOut | Icon::Search | Icon::Zoom100 => {
            g.circle(6.5, 6.5, 4.8, None, Some(c));
            g.line(&[(10.0, 10.0), (14.5, 14.5)], c, 1.8);
            match icon {
                Icon::ZoomIn => {
                    g.line(&[(4.2, 6.5), (8.8, 6.5)], accent, 1.3);
                    g.line(&[(6.5, 4.2), (6.5, 8.8)], accent, 1.3);
                }
                Icon::ZoomOut => g.line(&[(4.2, 6.5), (8.8, 6.5)], accent, 1.3),
                Icon::Zoom100 => {
                    g.line(&[(5.2, 5.0), (6.2, 4.2), (6.2, 9.0)], accent, 1.2);
                    g.line(&[(8.0, 5.2), (8.0, 5.4)], accent, 1.2);
                    g.line(&[(8.0, 8.0), (8.0, 8.2)], accent, 1.2);
                }
                _ => {}
            }
        }
        Icon::CollapseAll | Icon::ExpandAll => {
            g.rect(1.0, 1.5, 6.0, 3.5, 1.0, Some(c), None);
            g.line(&[(3.0, 5.0), (3.0, 12.5), (6.0, 12.5)], c, 1.1);
            g.line(&[(3.0, 8.5), (6.0, 8.5)], c, 1.1);
            for y in [8.5, 12.5] {
                g.rect(6.5, y - 1.8, 3.6, 3.6, 0.6, None, Some(c));
            }
            let col = accent;
            if icon == Icon::CollapseAll {
                g.line(&[(11.5, 4.0), (13.5, 6.0), (15.5, 4.0)], col, 1.3);
                g.line(&[(11.5, 12.0), (13.5, 10.0), (15.5, 12.0)], col, 1.3);
            } else {
                g.line(&[(11.5, 6.0), (13.5, 4.0), (15.5, 6.0)], col, 1.3);
                g.line(&[(11.5, 10.0), (13.5, 12.0), (15.5, 10.0)], col, 1.3);
            }
        }
        Icon::Panel => {
            g.rect(1.5, 2.5, 13.0, 11.0, 1.5, None, Some(c));
            g.rect(9.5, 2.5, 5.0, 11.0, 0.0, Some(accent.gamma_multiply(0.8)), None);
        }
        Icon::Windows => {
            g.line(&[(4.5, 5.0), (4.5, 3.0), (14.5, 3.0), (14.5, 10.0), (12.0, 10.0)], c, 1.1);
            g.rect(1.5, 5.5, 10.0, 8.0, 1.2, None, Some(c));
            g.rect(1.5, 5.5, 10.0, 2.2, 0.6, Some(accent), None);
        }
        Icon::Ribbon => {
            g.rect(1.5, 2.5, 13.0, 11.0, 1.5, None, Some(c));
            g.rect(1.5, 2.5, 13.0, 4.0, 0.0, Some(accent.gamma_multiply(0.8)), None);
        }
        Icon::Next => {
            g.line(&[(2.0, 8.0), (13.0, 8.0)], c, 1.3);
            g.fill(&[(15.0, 8.0), (10.0, 3.5), (10.0, 12.5)], accent);
        }
        Icon::Keyboard => {
            g.rect(0.5, 3.5, 15.0, 9.5, 1.5, None, Some(c));
            for y in [6.0, 8.5] {
                for x in [3.0, 5.5, 8.0, 10.5, 13.0] {
                    g.rect(x - 0.7, y - 0.7, 1.4, 1.4, 0.2, Some(c), None);
                }
            }
            g.line(&[(4.5, 11.0), (11.5, 11.0)], accent, 1.3);
        }
        Icon::Info => {
            g.circle(8.0, 8.0, 6.5, None, Some(c));
            g.circle(8.0, 4.8, 0.9, Some(accent), None);
            g.line(&[(8.0, 7.0), (8.0, 12.0)], accent, 1.6);
        }
        Icon::Back => {
            g.circle(8.0, 8.0, 6.8, None, Some(c));
            g.line(&[(11.5, 8.0), (4.8, 8.0)], c, 1.3);
            g.line(&[(7.8, 5.0), (4.8, 8.0), (7.8, 11.0)], c, 1.3);
        }
        Icon::Home => {
            g.closed(&[(2.0, 7.5), (8.0, 2.0), (14.0, 7.5)], c, 1.2);
            g.closed(&[(3.5, 6.5), (3.5, 14.0), (12.5, 14.0), (12.5, 6.5)], c, 1.1);
            g.rect(6.5, 9.5, 3.0, 4.5, 0.5, Some(accent), None);
        }
        _ => super::own_insert::paint_own_insert(p, r, icon, c, accent),
    }
}
