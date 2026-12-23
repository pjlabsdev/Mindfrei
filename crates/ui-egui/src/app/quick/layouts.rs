//! Kleine Zeichnung je Anordnung. Die Vorschau der Galerie rechnet eine ganze Map aus; auf
//! 20 Bildpunkten sähen Mindmap, Klammer und Rund damit gleich aus.

use super::*;

struct Pen<'a> {
    p: &'a egui::Painter,
    r: Rect,
    /// Lage im Quadrat: gespiegelt oder gedreht
    turn: fn(f32, f32) -> (f32, f32),
    c: Color32,
    blue: Color32,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let (x, y) = (self.turn)(x, y);
        self.r.min + vec2(x, y) * (self.r.width() / 20.0)
    }
    fn line(&self, pts: &[(f32, f32)]) {
        self.p.add(egui::Shape::line(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), Stroke::new(1.0, self.c)));
    }
    fn axis(&self, pts: &[(f32, f32)]) {
        self.p.add(egui::Shape::line(pts.iter().map(|&(x, y)| self.at(x, y)).collect(), Stroke::new(1.4, self.blue)));
    }
    /// Spitze bei `(x, y)`, zeigt nach rechts
    fn tip(&self, x: f32, y: f32) {
        self.p.add(egui::Shape::convex_polygon(vec![self.at(x, y), self.at(x - 4.0, y - 2.6), self.at(x - 4.0, y + 2.6)], self.blue, Stroke::NONE));
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_two_pos(self.at(x, y), self.at(x + w, y + h))
    }
    fn root(&self, x: f32, y: f32, w: f32, h: f32) {
        self.p.rect_filled(self.area(x, y, w, h), 1.0, self.blue);
    }
    fn leaf(&self, x: f32, y: f32, w: f32, h: f32) {
        self.p.rect_filled(self.area(x, y, w, h), 0.5, self.c);
    }
    fn cell(&self, x: f32, y: f32, w: f32, h: f32) {
        self.p.rect_stroke(self.area(x, y, w, h), 0.0, Stroke::new(1.0, self.c), StrokeKind::Middle);
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r * self.r.width() / 20.0, c);
    }
    fn ring(&self, r: f32, from: f32, to: f32, st: Stroke) {
        let pts = (0..=24).map(|i| egui::lerp(from..=to, i as f32 / 24.0).to_radians());
        self.p.add(egui::Shape::line(pts.map(|a| self.at(10.0 + r * a.cos(), 10.0 + r * a.sin())).collect(), st));
    }
}

pub(super) fn paint_layout(p: &egui::Painter, r: Rect, kind: LayoutKind, c: Color32, blue: Color32) {
    use LayoutKind::*;
    let turn: fn(f32, f32) -> (f32, f32) = match kind {
        Left | BracketLeft | TimelineLeft | FishboneLeft => |x, y| (20.0 - x, y),
        OrgUp | TreeUp => |x, y| (x, 20.0 - y),
        TimelineVertical | FishboneBottom => |x, y| (y, x),
        FishboneTop => |x, y| (y, 20.0 - x),
        _ => |x, y| (x, y),
    };
    let q = Pen { p, r, turn, c, blue };
    match kind {
        Mindmap => {
            for (x, side) in [(15.0, 14.5), (1.0, 5.5)] {
                for y in [4.0, 16.0] {
                    q.line(&[(10.0, 10.0), (side, y)]);
                    q.leaf(x, y - 1.2, 4.0, 2.4);
                }
            }
            q.root(6.5, 7.8, 7.0, 4.4);
        }
        Logic | Left => {
            for y in [3.0, 10.0, 17.0] {
                q.line(&[(6.0, 10.0), (12.0, y)]);
                q.leaf(12.0, y - 1.2, 6.5, 2.4);
            }
            q.root(1.5, 7.5, 5.5, 5.0);
        }
        BracketRight | BracketLeft => {
            q.line(&[(12.0, 2.5), (10.0, 3.5), (10.0, 9.0), (8.0, 10.0), (10.0, 11.0), (10.0, 16.5), (12.0, 17.5)]);
            for y in [3.0, 10.0, 17.0] {
                q.leaf(13.5, y - 1.0, 5.0, 2.0);
            }
            q.root(1.5, 7.5, 5.5, 5.0);
        }
        Bracket => {
            q.line(&[(16.0, 3.0), (14.5, 4.0), (14.5, 9.0), (13.5, 10.0), (14.5, 11.0), (14.5, 16.0), (16.0, 17.0)]);
            q.line(&[(4.0, 3.0), (5.5, 4.0), (5.5, 9.0), (6.5, 10.0), (5.5, 11.0), (5.5, 16.0), (4.0, 17.0)]);
            for (x, y) in [(17.0, 5.0), (17.0, 13.0), (0.5, 5.0), (0.5, 13.0)] {
                q.leaf(x, y, 2.5, 2.0);
            }
            q.root(8.0, 7.5, 4.0, 5.0);
        }
        Clockwise => {
            q.ring(8.0, 5.0, 270.0, Stroke::new(1.2, c));
            q.tip(13.5, 2.6);
            q.root(6.5, 7.8, 7.0, 4.4);
        }
        Radial => {
            for i in 0..6 {
                let (s, co) = (i as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
                q.line(&[(10.0, 10.0), (10.0 + 7.5 * co, 10.0 + 7.5 * s)]);
                q.dot(10.0 + 7.5 * co, 10.0 + 7.5 * s, 1.8, c);
            }
            q.dot(10.0, 10.0, 3.4, blue);
        }
        FourCorners => {
            for (x, y) in [(1.0, 1.0), (13.0, 1.0), (1.0, 14.0), (13.0, 14.0)] {
                q.cell(x, y, 6.0, 5.0);
            }
            q.line(&[(4.0, 6.0), (4.0, 14.0)]);
            q.line(&[(16.0, 6.0), (16.0, 14.0)]);
            q.line(&[(4.0, 10.0), (16.0, 10.0)]);
            q.root(7.0, 7.8, 6.0, 4.4);
        }
        UpDown => {
            for (y, side) in [(1.0, 3.0), (16.6, 17.0)] {
                for x in [3.5, 10.0, 16.5] {
                    q.line(&[(10.0, 10.0), (x, side)]);
                    q.leaf(x - 2.3, y, 4.6, 2.4);
                }
            }
            q.root(6.0, 7.8, 8.0, 4.4);
        }
        OrgChart | OrgUp => {
            q.line(&[(10.0, 5.0), (10.0, 9.5)]);
            q.line(&[(3.5, 13.0), (3.5, 9.5), (16.5, 9.5), (16.5, 13.0)]);
            q.line(&[(10.0, 9.5), (10.0, 13.0)]);
            for x in [1.5, 8.0, 14.5] {
                q.leaf(x, 13.0, 4.0, 4.0);
            }
            q.root(6.0, 1.5, 8.0, 4.0);
        }
        Tree | TreeUp => {
            q.line(&[(4.0, 8.5), (4.0, 7.0), (14.0, 7.0), (14.0, 8.5)]);
            q.line(&[(9.0, 5.0), (9.0, 7.0)]);
            for x in [2.0, 12.0] {
                q.leaf(x, 8.5, 5.5, 2.4);
                q.line(&[(x + 1.0, 10.5), (x + 1.0, 17.5), (x + 6.0, 17.5)]);
                q.line(&[(x + 1.0, 14.2), (x + 6.0, 14.2)]);
            }
            q.root(5.0, 1.5, 8.0, 3.6);
        }
        Outline => {
            q.line(&[(3.5, 5.0), (3.5, 17.5), (7.0, 17.5)]);
            for y in [9.0, 13.2, 17.5] {
                q.line(&[(3.5, y), (7.0, y)]);
                q.leaf(7.0, y - 1.0, 11.0, 2.0);
            }
            q.root(1.5, 1.5, 9.0, 4.0);
        }
        Timeline | TimelineLeft | TimelineVertical => {
            for (x, y) in [(4.0, 4.0), (8.5, 16.0), (13.0, 4.0)] {
                q.line(&[(x, 10.0), (x, y)]);
                q.leaf(x - 1.7, y - 1.7, 3.4, 3.4);
            }
            q.axis(&[(1.0, 10.0), (17.0, 10.0)]);
            q.tip(19.5, 10.0);
        }
        TimelineBelow => {
            for x in [3.5, 8.5, 13.5] {
                q.line(&[(x, 5.5), (x, 11.0)]);
                q.leaf(x - 1.7, 11.0, 3.4, 5.5);
            }
            q.axis(&[(1.0, 5.5), (17.0, 5.5)]);
            q.tip(19.5, 5.5);
        }
        TimelineWave => {
            q.axis(&[(1.0, 4.0), (16.5, 4.0), (18.5, 6.0), (18.5, 8.0), (16.5, 10.0), (3.5, 10.0), (1.5, 12.0), (1.5, 14.0), (3.5, 16.0), (16.0, 16.0)]);
            q.tip(19.0, 16.0);
            for (x, y) in [(5.0, 4.0), (12.0, 4.0), (8.5, 10.0), (8.5, 16.0)] {
                q.dot(x, y, 1.6, c);
            }
        }
        Rows => {
            for y in [3.5, 10.0, 16.5] {
                q.root(1.0, y - 1.5, 4.5, 3.0);
                q.line(&[(5.5, y), (19.0, y)]);
                for x in [9.0, 14.5] {
                    q.leaf(x, y - 2.8, 3.0, 2.0);
                }
            }
        }
        Grid => {
            for (x, y) in [(1.5, 7.5), (7.75, 7.5), (14.0, 7.5), (1.5, 13.5), (7.75, 13.5), (14.0, 13.5)] {
                q.leaf(x, y, 4.5, 4.5);
            }
            q.root(1.5, 2.0, 17.0, 3.6);
        }
        Matrix | MatrixColumns => {
            // Kopf der Zeilen links bzw. der Spalten oben
            if kind == Matrix { q.root(1.5, 2.5, 5.5, 15.0) } else { q.root(1.5, 2.5, 17.0, 5.0) }
            q.cell(1.5, 2.5, 17.0, 15.0);
            for y in [7.5, 12.5] {
                q.line(&[(1.5, y), (18.5, y)]);
            }
            let top = if kind == Matrix { 2.5 } else { 7.5 };
            q.line(&[(12.75, top), (12.75, 17.5)]);
            q.line(&[(7.0, top), (7.0, 17.5)]);
        }
        TreeTable => {
            q.root(1.5, 2.0, 17.0, 4.5);
            q.cell(1.5, 2.0, 17.0, 16.0);
            q.line(&[(10.0, 6.5), (10.0, 18.0)]);
            q.line(&[(1.5, 11.5), (18.5, 11.5)]);
            q.line(&[(5.75, 11.5), (5.75, 18.0)]);
            q.line(&[(14.25, 11.5), (14.25, 18.0)]);
        }
        Fishbone | FishboneLeft | FishboneTop | FishboneBottom => {
            for x in [5.5, 10.0, 14.5] {
                q.line(&[(x - 3.5, 3.0), (x, 10.0), (x - 3.5, 17.0)]);
            }
            q.axis(&[(1.0, 10.0), (15.0, 10.0)]);
            q.p.add(egui::Shape::convex_polygon(vec![q.at(19.5, 10.0), q.at(14.5, 6.6), q.at(14.5, 13.4)], blue, Stroke::NONE));
        }
        Sunburst => {
            for (r, n) in [(8.6, 8), (5.6, 4)] {
                q.ring(r, 0.0, 360.0, Stroke::new(1.0, c));
                for i in 0..n {
                    let (s, co) = (i as f32 * std::f32::consts::TAU / n as f32).sin_cos();
                    q.line(&[(10.0 + (r - 3.0) * co, 10.0 + (r - 3.0) * s), (10.0 + r * co, 10.0 + r * s)]);
                }
            }
            q.dot(10.0, 10.0, 2.6, blue);
        }
        Bubble => {
            q.dot(8.5, 11.0, 5.0, blue);
            for (x, y, r) in [(15.8, 5.0, 3.2), (16.2, 14.5, 2.6), (3.6, 3.6, 2.4), (3.0, 17.2, 1.7)] {
                q.p.circle_stroke(q.at(x, y), r * q.r.width() / 20.0, Stroke::new(1.0, c));
            }
        }
    }
}
