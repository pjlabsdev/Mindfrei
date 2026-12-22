//! Eigene Symbole für die Tabellenwerkzeuge (Fortsetzung von `paint_own_format`).

use super::*;

/// Eigene Symbole für die Tabellenwerkzeuge.
pub(super) fn paint_own_table(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
    let g = G { p, r, s: r.width() / 16.0 };
    let soft = accent.gamma_multiply(0.3);
    let red = Color32::from_rgb(0xD1, 0x34, 0x38);
    let frame = |x: f32, y: f32, w: f32, h: f32| g.rect(x, y, w, h, 1.0, None, Some(c));
    let plus = |x: f32, y: f32| {
        g.line(&[(x - 2.0, y), (x + 2.0, y)], accent, 1.4);
        g.line(&[(x, y - 2.0), (x, y + 2.0)], accent, 1.4);
    };
    // Pfeilspitze bei (x, y) in Richtung (dx, dy)
    let tip = |x: f32, y: f32, dx: f32, dy: f32, col: Color32| g.line(&[(x - 2.0 * dx - 2.0 * dy, y - 2.0 * dy - 2.0 * dx), (x, y), (x - 2.0 * dx + 2.0 * dy, y - 2.0 * dy + 2.0 * dx)], col, 1.2);
    match icon {
        Icon::MoveAll => {
            g.line(&[(8.0, 1.5), (8.0, 14.5)], c, 1.1);
            g.line(&[(1.5, 8.0), (14.5, 8.0)], c, 1.1);
            for (x, y, dx, dy) in [(8.0, 1.0, 0.0, -1.0), (8.0, 15.0, 0.0, 1.0), (1.0, 8.0, -1.0, 0.0), (15.0, 8.0, 1.0, 0.0)] {
                tip(x, y, dx, dy, c);
            }
        }
        Icon::Eraser => {
            g.fill(&[(6.0, 6.5), (9.5, 10.0), (6.5, 13.0), (3.0, 9.5)], soft);
            g.closed(&[(10.5, 2.0), (14.0, 5.5), (6.5, 13.0), (3.0, 9.5)], c, 1.1);
            g.line(&[(6.0, 6.5), (9.5, 10.0)], c, 1.1);
            g.line(&[(2.0, 14.5), (14.0, 14.5)], accent, 1.2);
        }
        Icon::TableDelete => {
            frame(1.5, 2.0, 11.0, 10.0);
            g.line(&[(1.5, 5.3), (12.5, 5.3)], c, 1.0);
            g.line(&[(1.5, 8.6), (9.0, 8.6)], c, 1.0);
            g.line(&[(7.0, 2.0), (7.0, 12.0)], c, 1.0);
            g.line(&[(9.5, 9.5), (14.5, 14.5)], red, 1.6);
            g.line(&[(14.5, 9.5), (9.5, 14.5)], red, 1.6);
        }
        Icon::RowAbove | Icon::RowBelow => {
            let up = icon == Icon::RowAbove;
            let (new, old) = if up { (5.0, 9.5) } else { (7.0, 1.5) };
            g.rect(1.5, new, 13.0, 4.0, 0.5, Some(soft), Some(accent));
            frame(1.5, old, 13.0, 5.0);
            g.line(&[(8.0, old), (8.0, old + 5.0)], c, 1.0);
            plus(8.0, if up { 2.3 } else { 13.7 });
        }
        Icon::ColLeft | Icon::ColRight => {
            let before = icon == Icon::ColLeft;
            let (new, old) = if before { (5.0, 9.5) } else { (7.0, 1.5) };
            g.rect(new, 1.5, 4.0, 13.0, 0.5, Some(soft), Some(accent));
            frame(old, 1.5, 5.0, 13.0);
            g.line(&[(old, 8.0), (old + 5.0, 8.0)], c, 1.0);
            plus(if before { 2.3 } else { 13.7 }, 8.0);
        }
        Icon::CellMerge => {
            g.rect(1.5, 5.0, 13.0, 6.0, 0.5, Some(soft), Some(c));
            g.line(&[(8.0, 1.5), (8.0, 5.0)], c, 1.0);
            g.line(&[(8.0, 11.0), (8.0, 14.5)], c, 1.0);
            g.line(&[(3.0, 8.0), (6.5, 8.0)], accent, 1.2);
            g.line(&[(13.0, 8.0), (9.5, 8.0)], accent, 1.2);
            tip(7.2, 8.0, 1.0, 0.0, accent);
            tip(8.8, 8.0, -1.0, 0.0, accent);
        }
        Icon::CellSplit => {
            frame(1.5, 3.0, 13.0, 10.0);
            g.line(&[(8.0, 3.0), (8.0, 13.0)], accent, 1.4);
            g.line(&[(1.5, 8.0), (14.5, 8.0)], accent, 1.4);
        }
        Icon::TableSplit => {
            frame(1.5, 1.0, 13.0, 5.0);
            frame(1.5, 10.0, 13.0, 5.0);
            g.line(&[(8.0, 1.0), (8.0, 6.0)], c, 1.0);
            g.line(&[(8.0, 10.0), (8.0, 15.0)], c, 1.0);
            g.line(&[(1.5, 8.0), (5.0, 8.0)], accent, 1.4);
            g.line(&[(6.3, 8.0), (9.7, 8.0)], accent, 1.4);
            g.line(&[(11.0, 8.0), (14.5, 8.0)], accent, 1.4);
        }
        Icon::TableFit => {
            frame(1.5, 2.0, 13.0, 7.0);
            g.line(&[(8.0, 2.0), (8.0, 9.0)], c, 1.0);
            g.line(&[(1.5, 5.5), (14.5, 5.5)], c, 1.0);
            g.line(&[(2.0, 12.5), (14.0, 12.5)], accent, 1.3);
            tip(1.5, 12.5, -1.0, 0.0, accent);
            tip(14.5, 12.5, 1.0, 0.0, accent);
        }
        Icon::RowsEven => {
            frame(1.5, 1.5, 9.0, 13.0);
            g.line(&[(1.5, 5.8), (10.5, 5.8)], c, 1.0);
            g.line(&[(1.5, 10.2), (10.5, 10.2)], c, 1.0);
            g.line(&[(13.5, 2.5), (13.5, 13.5)], accent, 1.2);
            tip(13.5, 1.8, 0.0, -1.0, accent);
            tip(13.5, 14.2, 0.0, 1.0, accent);
        }
        Icon::ColsEven => {
            frame(1.5, 1.5, 13.0, 9.0);
            g.line(&[(5.8, 1.5), (5.8, 10.5)], c, 1.0);
            g.line(&[(10.2, 1.5), (10.2, 10.5)], c, 1.0);
            g.line(&[(2.5, 13.5), (13.5, 13.5)], accent, 1.2);
            tip(1.8, 13.5, -1.0, 0.0, accent);
            tip(14.2, 13.5, 1.0, 0.0, accent);
        }
        Icon::TextTurn => {
            g.line(&[(1.5, 12.5), (4.5, 3.5), (7.5, 12.5)], c, 1.3);
            g.line(&[(2.6, 9.3), (6.4, 9.3)], c, 1.2);
            g.line(&[(9.5, 2.5), (12.0, 2.5), (13.2, 3.7), (13.2, 12.5)], accent, 1.3);
            tip(13.2, 13.5, 0.0, 1.0, accent);
        }
        Icon::CellMargins => {
            frame(1.5, 2.5, 13.0, 11.0);
            g.rect(4.5, 5.0, 7.0, 6.0, 0.0, Some(soft), Some(accent));
        }
        Icon::TableText => {
            frame(1.0, 1.5, 8.0, 7.0);
            g.line(&[(5.0, 1.5), (5.0, 8.5)], c, 1.0);
            g.line(&[(1.0, 5.0), (9.0, 5.0)], c, 1.0);
            g.line(&[(11.0, 3.0), (13.5, 3.0), (13.5, 7.5)], accent, 1.2);
            tip(13.5, 8.5, 0.0, 1.0, accent);
            for y in [11.0, 13.8] {
                g.line(&[(4.0, y), (15.0, y)], c, 1.2);
            }
        }
        Icon::Shading => {
            g.fill(&[(7.0, 2.0), (12.5, 7.5), (7.5, 12.0), (2.0, 6.8)], soft);
            g.closed(&[(7.0, 2.0), (12.5, 7.5), (7.5, 12.0), (2.0, 6.8)], c, 1.1);
            g.line(&[(2.5, 7.0), (12.5, 7.0)], c, 1.0);
            g.circle(14.0, 11.0, 1.5, Some(accent), None);
        }
        Icon::Borders => {
            for (a, b) in [((1.5, 8.0), (14.5, 8.0)), ((8.0, 1.5), (8.0, 14.5))] {
                g.line(&[a, b], c.gamma_multiply(0.45), 1.0);
            }
            g.rect(1.5, 1.5, 13.0, 13.0, 0.0, None, Some(c));
        }
        Icon::CellAlign(h, v) => {
            frame(1.0, 1.0, 14.0, 14.0);
            let y = 3.4 + f32::from(v.min(2)) * 3.4;
            for (i, w) in [8.0f32, 5.0].into_iter().enumerate() {
                let x = 3.0 + (10.0 - w) * f32::from(h.min(2)) / 2.0;
                g.line(&[(x, y + i as f32 * 2.4), (x + w, y + i as f32 * 2.4)], accent, 1.3);
            }
        }
        _ => {}
    }
}
