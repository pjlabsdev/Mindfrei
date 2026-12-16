//! Symbole der Oberfläche (Menüband, Titelleiste, Datei-Seite).
//!
//! Wie in Word kommen die Symbole aus den Fluent UI System Icons von Microsoft (MIT-Lizenz,
//! `assets/fluent-icons/LICENSE`), dem Symbolstil von Office. Jedes Symbol ist dem Befehl in
//! Word zugeordnet, der dasselbe tut (`fluent_name`). Die SVGs werden mit resvg in genau der
//! Bildschirmgröße gerastert, zwischengespeichert und in der Textfarbe eingefärbt.
//! Ohne Fluent-Gegenstück (Vorschau von Punktform und Linienart) und auf wasm zeichnen
//! eigene Vektor-Icons auf einem 16×16-Raster (Technik nach GridCraft, MIT/Apache-2.0).

use egui::epaint::{PathShape, PathStroke};
use egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Underline,
    Strike,
    AlignLeft,
    AlignCenter,
    AlignRight,
    ClearFormat,
    Highlight,
    Settings,
    New,
    Open,
    Save,
    Export,
    Child,
    Sibling,
    MainBranch,
    Edit,
    Delete,
    Undo,
    Redo,
    Up,
    Down,
    Fold,
    Bold,
    Note,
    Link,
    LayoutMind,
    LayoutLogic,
    LayoutOrg,
    Fit,
    ZoomIn,
    ZoomOut,
    Zoom100,
    CollapseAll,
    ExpandAll,
    Panel,
    Ribbon,
    Search,
    Next,
    Keyboard,
    Info,
    Marker,
    Back,
    Home,
    Close,
    Chevron,
    More,
    Plus,
    Minus,
    Share,
    Moon,
    Command,
    Lock,
    Paste,
    Cut,
    Copy,
    Duplicate,
    Floating,
    Relation,
    Boundary,
    Summary,
    Task,
    Tag,
    Smiley,
    ShapeUnderline,
    ShapeRounded,
    ShapeRect,
    ShapeCapsule,
    ShapePlain,
    LineCurve,
    LineTaper,
    LineElbow,
    LineStraight,
    Numbering,
    Rainbow,
    Outline,
    Gantt,
    Present,
    Focus,
    Sort,
    Replace,
    Import,
    Balance,
    Level,
    Image,
    Comment,
    Callout,
    Brush,
    Italic,
    FontBigger,
    FontSmaller,
    TextColor,
    Spacing,
    Grid,
    Zen,
    Minimap,
    Selection,
    LinkNode,
    Print,
    Formula,
    Table,
    Clipart,
    Brainstorm,
    Kanban,
    Embed,
    Update,
    Paper,
    Portrait,
    Landscape,
    ChangeCase,
}

struct G<'a> {
    p: &'a Painter,
    r: Rect,
    s: f32,
}

impl G<'_> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.r.left() + x * self.s, self.r.top() + y * self.s)
    }
    fn w(&self, w: f32) -> f32 {
        w * self.s.clamp(1.0, 2.0)
    }
    fn line(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::line(v, PathStroke::new(self.w(w), c)));
    }
    fn closed(&self, pts: &[(f32, f32)], c: Color32, w: f32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::closed_line(v, PathStroke::new(self.w(w), c)));
    }
    fn fill(&self, pts: &[(f32, f32)], c: Color32) {
        let v = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        self.p.add(PathShape::convex_polygon(v, c, Stroke::NONE));
    }
    #[allow(clippy::too_many_arguments)]
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        let rr = Rect::from_min_size(self.pt(x, y), vec2(w, h) * self.s);
        if let Some(f) = fill {
            self.p.rect_filled(rr, r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.rect_stroke(rr, r * self.s, Stroke::new(self.w(1.1), c), egui::StrokeKind::Inside);
        }
    }
    fn circle(&self, x: f32, y: f32, r: f32, fill: Option<Color32>, stroke: Option<Color32>) {
        if let Some(f) = fill {
            self.p.circle_filled(self.pt(x, y), r * self.s, f);
        }
        if let Some(c) = stroke {
            self.p.circle_stroke(self.pt(x, y), r * self.s, Stroke::new(self.w(1.1), c));
        }
    }
    /// Kubische Kurve zwischen zwei Punkten, horizontal angesetzt – wie eine Mindmap-Kante.
    fn branch(&self, a: (f32, f32), b: (f32, f32), c: Color32, w: f32) {
        let mx = (a.0 + b.0) / 2.0;
        let pts = [self.pt(a.0, a.1), self.pt(mx, a.1), self.pt(mx, b.1), self.pt(b.0, b.1)];
        self.p.add(egui::epaint::CubicBezierShape::from_points_stroke(
            pts,
            false,
            Color32::TRANSPARENT,
            Stroke::new(self.w(w), c),
        ));
    }
}

/// Zeichnet `icon` in `rect`. `accent` färbt den hervorgehobenen Teil.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32, accent: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), vec2(side, side));
    #[cfg(not(target_arch = "wasm32"))]
    if fluent::paint(p, r, icon, c, accent) {
        return;
    }
    paint_own(p, r, icon, c, accent);
}

/// Eigene Zeichnung eines Symbols (Rückfall ohne Fluent-Gegenstück).
fn paint_own(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) {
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
        Icon::Sibling => {
            g.rect(1.0, 6.0, 5.0, 4.0, 1.0, Some(soft), None);
            g.branch((6.0, 8.0), (9.0, 4.0), c, 1.2);
            g.line(&[(9.0, 4.0), (15.0, 4.0)], c, 1.4);
            g.branch((6.0, 8.0), (9.0, 12.0), accent, 1.4);
            g.line(&[(9.0, 12.0), (15.0, 12.0)], accent, 1.6);
        }
        Icon::MainBranch => {
            g.rect(5.0, 6.0, 6.0, 4.0, 2.0, Some(c), None);
            g.branch((11.0, 8.0), (15.0, 3.0), soft, 1.4);
            g.branch((5.0, 8.0), (1.0, 3.0), soft, 1.4);
            g.branch((11.0, 8.0), (15.0, 13.0), accent, 1.8);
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
            g.rect(1.5, 5.5, 7.0, 5.0, 2.5, None, Some(c));
            g.rect(7.5, 5.5, 7.0, 5.0, 2.5, None, Some(accent));
            g.line(&[(5.5, 8.0), (10.5, 8.0)], c, 1.2);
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
            g.rect(1.0, 9.0, 5.5, 3.5, 1.5, Some(c), None);
            g.rect(8.5, 2.0, 6.5, 4.0, 2.0, None, Some(accent));
            g.line(&[(11.8, 3.2), (11.8, 4.8)], accent, 1.0);
            g.line(&[(11.0, 4.0), (12.6, 4.0)], accent, 1.0);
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
            // Kreispfeil (Aktualisieren) mit Pfeil nach unten (Herunterladen)
            let (cx, cy, r) = (8.0, 8.0, 6.0);
            let steps = 24;
            let (a0, a1) = (-1.2f32, 4.2f32);
            let arc: Vec<(f32, f32)> = (0..=steps)
                .map(|i| {
                    let a = a0 + (a1 - a0) * i as f32 / steps as f32;
                    (cx + r * a.cos(), cy + r * a.sin())
                })
                .collect();
            g.line(&arc, c, 1.3);
            // Pfeilspitze am Ende des Bogens, in Laufrichtung
            let (ex, ey) = (cx + r * a1.cos(), cy + r * a1.sin());
            let (tx, ty) = (-a1.sin(), a1.cos());
            let (nx, ny) = (a1.cos(), a1.sin());
            g.fill(&[(ex + 2.6 * tx, ey + 2.6 * ty), (ex - 2.2 * nx, ey - 2.2 * ny), (ex + 2.2 * nx, ey + 2.2 * ny)], c);
            g.line(&[(8.0, 4.8), (8.0, 10.6)], accent, 1.4);
            g.fill(&[(5.6, 9.0), (10.4, 9.0), (8.0, 11.8)], accent);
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
        Icon::Level => {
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
        Icon::Minimap => {
            g.rect(1.0, 2.0, 14.0, 12.0, 1.0, None, Some(c));
            g.rect(8.0, 8.5, 6.0, 4.5, 0.5, Some(accent.gamma_multiply(0.3)), Some(accent));
        }
        Icon::Selection => {
            for (a, b) in [((1.0, 1.0), (5.0, 1.0)), ((11.0, 1.0), (15.0, 1.0)), ((1.0, 15.0), (5.0, 15.0)), ((11.0, 15.0), (15.0, 15.0))] {
                g.line(&[a, b], c, 1.2);
            }
            g.rect(4.0, 5.5, 8.0, 5.0, 1.5, Some(accent), None);
        }
        Icon::LinkNode => {
            g.rect(0.5, 9.5, 6.0, 4.0, 1.0, Some(c), None);
            g.rect(9.5, 2.5, 6.0, 4.0, 1.0, None, Some(accent));
            g.line(&[(4.0, 9.5), (4.0, 4.5), (9.5, 4.5)], accent, 1.2);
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
    }
}

/// Name des Fluent-Symbols, das dem Word-Befehl entspricht, und die Farbebene darüber
/// (Schriftfarbe, Texthervorhebung: farbiger Balken wie in Word).
pub(super) fn fluent_name(icon: Icon) -> Option<(&'static str, Option<&'static str>)> {
    Some(match icon {
        Icon::Underline => ("text_underline", None),
        Icon::Strike => ("text_strikethrough", None),
        Icon::AlignLeft => ("text_align_left", None),
        Icon::AlignCenter => ("text_align_center", None),
        Icon::AlignRight => ("text_align_right", None),
        Icon::ClearFormat => ("text_clear_formatting", None),
        Icon::Highlight => ("highlight", Some("highlight_accent")),
        Icon::Settings => ("settings", None),
        Icon::New => ("document_add", None),
        Icon::Open => ("folder_open", None),
        Icon::Save => ("save", None),
        Icon::Export => ("arrow_export_ltr", None),
        Icon::Child => ("text_indent_increase_ltr", None),
        Icon::Sibling => ("text_bullet_list_add", None),
        Icon::MainBranch => ("branch_fork", None),
        Icon::Edit => ("edit", None),
        Icon::Delete => ("delete", None),
        Icon::Undo => ("arrow_undo", None),
        Icon::Redo => ("arrow_redo", None),
        Icon::Up => ("arrow_up", None),
        Icon::Down => ("arrow_down", None),
        Icon::Fold => ("chevron_up_down", None),
        Icon::Bold => ("text_bold", None),
        Icon::Note => ("note", None),
        Icon::Link => ("link", None),
        Icon::LayoutMind => ("organization_horizontal", None),
        Icon::LayoutLogic => ("text_bullet_list_tree", None),
        Icon::LayoutOrg => ("organization", None),
        Icon::Fit => ("zoom_fit", None),
        Icon::ZoomIn => ("zoom_in", None),
        Icon::ZoomOut => ("zoom_out", None),
        Icon::Zoom100 => ("ratio_one_to_one", None),
        Icon::CollapseAll => ("arrow_collapse_all", None),
        Icon::ExpandAll => ("arrow_expand_all", None),
        Icon::Panel => ("panel_right", None),
        Icon::Ribbon => ("chevron_up", None),
        Icon::Search => ("search", None),
        Icon::Next => ("chevron_right", None),
        Icon::Keyboard => ("keyboard", None),
        Icon::Info => ("info", None),
        Icon::Marker => ("paint_bucket", None),
        Icon::Back => ("arrow_left", None),
        Icon::Home => ("home", None),
        Icon::Close => ("dismiss", None),
        Icon::Chevron => ("chevron_down", None),
        Icon::More => ("more_horizontal", None),
        Icon::Plus => ("add", None),
        Icon::Minus => ("subtract", None),
        Icon::Share => ("share", None),
        Icon::Moon => ("dark_theme", None),
        Icon::Command => ("search", None),
        Icon::Lock => ("lock_closed", None),
        Icon::Paste => ("clipboard_paste", None),
        Icon::Cut => ("cut", None),
        Icon::Copy => ("copy", None),
        Icon::Duplicate => ("copy_add", None),
        Icon::Floating => ("textbox", None),
        Icon::Relation => ("connector", None),
        Icon::Boundary => ("border_outside", None),
        Icon::Summary => ("braces", None),
        Icon::Task => ("task_list_ltr", None),
        Icon::Tag => ("tag", None),
        Icon::Smiley => ("emoji", None),
        Icon::Numbering => ("text_number_list_ltr", None),
        Icon::Rainbow => ("color", None),
        Icon::Outline => ("document_bullet_list", None),
        Icon::Gantt => ("gantt_chart", None),
        Icon::Present => ("slide_play", None),
        Icon::Focus => ("target", None),
        Icon::Sort => ("text_sort_ascending", None),
        Icon::Replace => ("text_replace", None),
        Icon::Import => ("arrow_import", None),
        Icon::Balance => ("scales", None),
        Icon::Level => ("layer", None),
        Icon::Image => ("image", None),
        Icon::Comment => ("comment", None),
        Icon::Callout => ("chat", None),
        Icon::Brush => ("paint_brush", None),
        Icon::Italic => ("text_italic", None),
        Icon::FontBigger => ("font_increase", None),
        Icon::FontSmaller => ("font_decrease", None),
        Icon::TextColor => ("text_color", Some("text_color_accent")),
        Icon::Spacing => ("auto_fit_width", None),
        Icon::Grid => ("grid_dots", None),
        Icon::Zen => ("full_screen_maximize", None),
        Icon::Minimap => ("map", None),
        Icon::Selection => ("select_all_on", None),
        Icon::LinkNode => ("link_square", None),
        Icon::Print => ("print", None),
        Icon::Formula => ("math_formula", None),
        Icon::Table => ("table", None),
        Icon::Clipart => ("icons", None),
        Icon::Brainstorm => ("lightbulb", None),
        Icon::Kanban => ("board", None),
        Icon::Embed => ("image_add", None),
        Icon::Update => ("arrow_sync", None),
        Icon::Paper => ("document_one_page", None),
        Icon::Portrait => ("document", None),
        Icon::Landscape => ("document_landscape", None),
        Icon::ChangeCase => ("text_change_case", None),
        _ => return None,
    })
}

/// Farbe der gefüllten Fläche, wie bei den farbigen Symbolen in Word (Office-Farben).
/// Text- und Steuersymbole (Fett, Ausrichten, Pfeile, Schließen …) bleiben einfarbig wie dort.
pub(super) fn office_tint(icon: Icon) -> Option<Color32> {
    const B: Color32 = Color32::from_rgb(0x2b, 0x7c, 0xd3);
    const Y: Color32 = Color32::from_rgb(0xf2, 0xb5, 0x2e);
    const G: Color32 = Color32::from_rgb(0x3a, 0x9b, 0x4c);
    const R: Color32 = Color32::from_rgb(0xd9, 0x46, 0x3b);
    const O: Color32 = Color32::from_rgb(0xe8, 0x84, 0x2c);
    const P: Color32 = Color32::from_rgb(0x8a, 0x5c, 0xd1);
    const T: Color32 = Color32::from_rgb(0x1f, 0x9e, 0x99);
    Some(match icon {
        Icon::New | Icon::Save | Icon::Export | Icon::Import | Icon::Print | Icon::Home | Icon::Undo | Icon::Redo | Icon::Cut | Icon::Copy | Icon::Duplicate | Icon::Child | Icon::Sibling | Icon::Edit | Icon::Replace | Icon::Selection | Icon::Link | Icon::LinkNode | Icon::Callout | Icon::Table | Icon::Formula | Icon::Floating | Icon::LayoutMind | Icon::Level | Icon::Outline | Icon::Zen | Icon::Panel | Icon::Fit | Icon::ZoomIn | Icon::ZoomOut | Icon::Zoom100 | Icon::CollapseAll | Icon::ExpandAll | Icon::Sort | Icon::Info | Icon::Share | Icon::Paper | Icon::Portrait | Icon::Landscape | Icon::Moon => B,
        Icon::Open | Icon::Paste | Icon::Brush | Icon::Note | Icon::Comment | Icon::Smiley | Icon::Marker | Icon::Brainstorm | Icon::Lock => Y,
        Icon::Task | Icon::Image | Icon::Embed | Icon::LayoutOrg | Icon::Gantt | Icon::Minimap | Icon::Update => G,
        Icon::ClearFormat | Icon::Delete | Icon::Focus => R,
        Icon::Tag | Icon::Relation | Icon::Present => O,
        Icon::Clipart | Icon::Boundary | Icon::Summary | Icon::Rainbow => P,
        Icon::MainBranch | Icon::Spacing | Icon::Balance | Icon::LayoutLogic | Icon::Kanban | Icon::Settings => T,
        _ => return None,
    })
}

#[cfg(not(target_arch = "wasm32"))]
mod fluent {
    use super::{fluent_name, office_tint, Icon};
    use egui::{pos2, Color32, Painter, Rect, TextureHandle, TextureOptions};
    use std::collections::HashMap;

    include!("fluent_svgs.rs");

    /// Gelb der Texthervorhebung (wie in Word).
    const HIGHLIGHT: Color32 = Color32::from_rgb(0xf2, 0xc9, 0x4c);

    #[derive(Default, Clone)]
    struct Cache(HashMap<(&'static str, u32), Option<TextureHandle>>);

    /// Passende Entwurfsgröße (16, 20 oder 24) für eine Anzeige von `side` Punkten.
    fn source(name: &str, side: f32) -> Option<&'static str> {
        let want = if side <= 18.0 { 16 } else if side <= 22.0 { 20 } else { 24 };
        let all: Vec<(u32, &'static str)> = SVGS.iter().filter(|(n, _, _)| *n == name).map(|&(_, s, d)| (s, d)).collect();
        all.iter().find(|(s, _)| *s == want).or_else(|| all.iter().filter(|(s, _)| *s > want).min_by_key(|(s, _)| *s)).or_else(|| all.iter().max_by_key(|(s, _)| *s)).map(|&(_, d)| d)
    }

    /// Rastert das SVG als weiße Maske (Deckkraft = Form) in `px`×`px` Bildpunkten.
    fn raster(svg: &str, px: u32) -> Option<egui::ColorImage> {
        let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).ok()?;
        let mut pm = resvg::tiny_skia::Pixmap::new(px, px)?;
        let sz = tree.size();
        let t = resvg::tiny_skia::Transform::from_scale(px as f32 / sz.width(), px as f32 / sz.height());
        resvg::render(&tree, t, &mut pm.as_mut());
        let rgba: Vec<u8> = pm.pixels().iter().flat_map(|q| {
            let a = q.alpha();
            [a, a, a, a]
        }).collect();
        Some(egui::ColorImage::from_rgba_premultiplied([px as usize, px as usize], &rgba))
    }

    fn texture(p: &Painter, name: &'static str, side: f32, px: u32) -> Option<TextureHandle> {
        let ctx = p.ctx();
        let id = egui::Id::unique("fluent-icons");
        if let Some(t) = ctx.data(|d| d.get_temp::<Cache>(id).and_then(|c| c.0.get(&(name, px)).cloned())) {
            return t;
        }
        let tex = source(name, side).and_then(|svg| raster(svg, px)).map(|img| ctx.load_texture(format!("fluent-{name}-{px}"), img, TextureOptions::LINEAR));
        ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<Cache>(id).0.insert((name, px), tex.clone());
        });
        tex
    }

    /// Zeichnet das Fluent-Symbol; `false`, wenn es keins gibt.
    pub(super) fn paint(p: &Painter, r: Rect, icon: Icon, c: Color32, accent: Color32) -> bool {
        let Some((name, layer)) = fluent_name(icon) else { return false };
        let ppp = p.ctx().pixels_per_point();
        let px = (r.width() * ppp).round().max(1.0) as u32;
        // auf ganze Bildpunkte legen, damit die Linien scharf bleiben
        let min = pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp);
        let rr = Rect::from_min_size(min, egui::vec2(px as f32 / ppp, px as f32 / ppp));
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        let Some(base) = texture(p, name, r.width(), px) else { return false };
        // farbig wie in Word: gefüllte Form in der Office-Farbe, Umriss in der Textfarbe darüber
        // (deaktiviert: Aufrufer gibt Text- und Akzentfarbe gleich, dann einfarbig blass)
        if let Some(tint) = office_tint(icon).filter(|_| c != accent) {
            let filled: &'static str = SVGS.iter().map(|(n, _, _)| *n).find(|n| n.strip_suffix("_filled") == Some(name)).unwrap_or("");
            if let Some(f) = texture(p, filled, r.width(), px) {
                p.image(f.id(), rr, uv, tint);
            }
        }
        p.image(base.id(), rr, uv, c);
        if let Some(l) = layer {
            if let Some(t) = texture(p, l, r.width(), px) {
                let lc = if icon == Icon::Highlight { HIGHLIGHT } else { accent };
                // deaktiviert: Balken so blass wie das Symbol
                let lc = if c == accent { c } else { lc };
                p.image(t.id(), rr, uv, lc);
            }
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_mapped_icon_has_svgs() {
            for &(name, size, svg) in SVGS {
                assert!(raster(svg, size).is_some(), "{name}_{size} lässt sich nicht rastern");
            }
            for name in SVGS.iter().map(|(n, _, _)| *n) {
                for side in [14.0, 16.0, 20.0, 28.0] {
                    assert!(source(name, side).is_some());
                }
            }
        }
    }
}
