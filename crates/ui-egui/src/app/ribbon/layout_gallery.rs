//! Galerie der Anordnungen: Karten mit kleiner Beispiel-Map, nach Art geordnet.

use super::*;
use crate::layout::{self, Dir, Tone};

/// Anordnungen nach Art, in der Reihenfolge der Galerie.
pub(super) fn layout_groups() -> Vec<(&'static str, Vec<LayoutKind>)> {
    use LayoutKind::*;
    vec![
        ("Mindmap und Klammern", vec![Mindmap, Clockwise, Radial, FourCorners, UpDown, Logic, Left, BracketRight, BracketLeft, Bracket]),
        ("Organigramm und Baum", vec![OrgChart, OrgUp, Tree, TreeUp, Outline]),
        ("Zeitachse", vec![Timeline, TimelineLeft, TimelineBelow, TimelineWave, TimelineVertical]),
        ("Tabellen und Kacheln", vec![Rows, Grid, Matrix, MatrixColumns, TreeTable]),
        ("Fischgräte und Kreise", vec![Fishbone, FishboneLeft, FishboneTop, FishboneBottom, Sunburst, Bubble]),
    ]
}

/// Große Schaltfläche mit Vorschau der aktuellen Anordnung; öffnet alle Anordnungen.
pub(super) fn layout_button(ui: &mut Ui, k: &Tok, cur: LayoutKind) -> egui::Response {
    if let Some(r) = quick::solo(ui, k, "Alle 31 Anordnungen zeigen", false, &Gate::OPEN) {
        return r;
    }
    // ohne die drei Anordnungen daneben gibt es nichts, wozu es „Weitere“ wären
    let label = crate::i18n::tr(if icons_only(ui) { "Anordnung" } else { "Weitere" });
    let (rect, resp) = ui.allocate_exact_size(vec2(74.0, BIG_H), Sense::click());
    keytips::register(ui.ctx(), label, rect);
    quick::named(ui, "menu.layouts", rect);
    paint_fill(ui, rect, 5.0, &resp, k, false, true);
    let p = ui.painter();
    layout_thumb(p, Rect::from_center_size(pos2(rect.center().x - 6.0, rect.top() + 20.0), vec2(46.0, 30.0)), cur, k.accent, k.text);
    p.text(pos2(rect.center().x, rect.top() + 39.0), Align2::CENTER_TOP, label, FontId::proportional(12.5), k.text);
    syslook::chevron(p, pos2(rect.center().x + 26.0, rect.top() + 20.0), k.text);
    resp.tip(crate::i18n::tr("Alle 31 Anordnungen zeigen"))
}

/// Karte mit Vorschau und Name.
fn card(ui: &mut Ui, k: &Tok, kind: LayoutKind, name: &str, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(112.0, 86.0), Sense::click());
    if ui.is_rect_visible(rect) {
        paint_fill(ui, rect, 6.0, &resp, k, on, true);
        let p = ui.painter();
        p.rect_stroke(rect, 6.0, Stroke::new(1.0, if on { k.accent } else { k.border }), StrokeKind::Inside);
        layout_thumb(p, Rect::from_min_size(rect.min + vec2(9.0, 8.0), vec2(94.0, 54.0)), kind, k.accent, k.text);
        crate::app::syslook::tile_label(p, pos2(rect.center().x, rect.bottom() - 12.0), rect.width() - 6.0, crate::i18n::tr(name), 11.0, k.text);
    }
    resp.tip(crate::i18n::tr(name))
}

pub(super) fn layout_card(ui: &mut Ui, k: &Tok, kind: LayoutKind, on: bool) -> egui::Response {
    card(ui, k, kind, kind.label(), on)
}

/// Name einer Ausrichtung; bei der Fischgräte zählt, wo der Kopf liegt.
fn direction_label(dir: crate::model::Direction, kind: LayoutKind) -> &'static str {
    match kind {
        LayoutKind::Fishbone => "Kopf rechts",
        LayoutKind::FishboneLeft => "Kopf links",
        LayoutKind::FishboneTop => "Kopf oben",
        LayoutKind::FishboneBottom => "Kopf unten",
        _ => dir.label(),
    }
}

pub(super) fn direction_card(ui: &mut Ui, k: &Tok, dir: crate::model::Direction, kind: LayoutKind, on: bool) -> egui::Response {
    card(ui, k, kind, direction_label(dir, kind), on)
}

/// Beispiel-Map der Vorschau: so viele Äste und Unterpunkte, dass die Form auf einen Blick klar ist.
fn sample(kind: LayoutKind) -> crate::model::Map {
    use LayoutKind::*;
    let (branches, leaves) = match kind {
        OrgChart | OrgUp | Tree | TreeUp | Rows | Matrix | MatrixColumns | TreeTable | Outline => (3, 2),
        Timeline | TimelineLeft | TimelineBelow | TimelineVertical | Grid => (4, 2),
        TimelineWave => (6, 1),
        Sunburst | Bubble => (5, 2),
        Logic | Left | BracketRight | BracketLeft => (3, 2),
        Mindmap | Clockwise | Radial | Bracket => (6, 2),
        _ => (4, 2),
    };
    let mut m = crate::model::Map::new("");
    m.style.layout = kind;
    // in Zeilen stehen die Punkte auf der Achse, sonst laufen die Linien zur Mitte der Kästen
    m.style.shape = if kind == Rows { crate::model::Shape::Underline } else { crate::model::Shape::Rounded };
    m.style.spacing = 0.6;
    for i in 0..branches {
        let b = m.add_child(m.root, "");
        if i % 2 == 1 {
            m.nodes[b].side = crate::model::Side::Left;
        }
        for _ in 0..leaves {
            m.add_child(b, "");
        }
    }
    m
}

/// Vorschau einer Anordnung: dieselbe Berechnung wie die Map, an einer kleinen Beispiel-Map.
pub fn layout_thumb(p: &egui::Painter, r: Rect, kind: LayoutKind, accent: Color32, line: Color32) {
    let m = sample(kind);
    let l = layout::compute(&m, kind, &|_, d| match d {
        0 => (48.0, 24.0),
        1 => (32.0, 16.0),
        _ => (24.0, 9.0),
    });
    let b = l.bounds;
    let s = (r.width() / b.w.max(1.0)).min(r.height() / b.h.max(1.0));
    let off = r.center() - vec2((b.x + b.w / 2.0) * s, (b.y + b.h / 2.0) * s);
    let tp = |x: f32, y: f32| pos2(off.x + x * s, off.y + y * s);
    let area = |q: &layout::Rect| Rect::from_min_max(tp(q.x, q.y), tp(q.right(), q.bottom()));
    for q in &l.panels {
        let fill = accent.gamma_multiply(match q.tone {
            Tone::Strong => 0.30,
            Tone::Soft => 0.16,
            Tone::Faint => 0.09,
        });
        let r = area(&q.rect);
        match q.ring {
            Some(ring) => {
                let pts: Vec<Pos2> = draw::ring_outline(ring, 2.5).into_iter().map(|(x, y)| r.center() + vec2(x, y) * s).collect();
                draw::Pen::fill_shape(&mut draw::EguiPen { painter: p }, &pts, fill);
            }
            None => {
                p.rect_filled(r, 1.5, fill);
            }
        }
    }
    let thin = Stroke::new(1.0, line.gamma_multiply(0.55));
    let main = Stroke::new(1.3, accent.gamma_multiply(0.8));
    let path = |pts: &[(f32, f32)], round: f32, st: Stroke| {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| tp(x, y)).collect();
        p.add(egui::Shape::line(draw::round_corners(&pts, round * s), st));
    };
    for a in &l.axes {
        path(a, 22.0, Stroke::new(1.6, accent));
        if let ([.., from, to], false) = (a.as_slice(), kind == LayoutKind::Rows) {
            let (from, to) = (tp(from.0, from.1), tp(to.0, to.1));
            let d = (to - from).normalized() * 4.5;
            let n = vec2(-d.y, d.x) * 0.6;
            p.add(egui::Shape::convex_polygon(vec![to + d * 0.4, to - d * 0.6 + n, to - d * 0.6 - n], accent, Stroke::NONE));
        }
    }
    if kind.brackets() {
        for q in &l.placed {
            for side in [Dir::Right, Dir::Left] {
                let kids: Vec<&layout::Placed> = m.nodes[q.id].children.iter().filter_map(|&c| l.get(c)).filter(|c| c.dir == side).collect();
                let (Some(first), Some(last)) = (kids.first(), kids.last()) else { continue };
                let (k, px, cx) = if side == Dir::Right { (1.0, q.rect.right(), first.rect.x) } else { (-1.0, q.rect.x, first.rect.right()) };
                let at = px + (cx - px) * 0.5;
                let (mid, bow) = (q.rect.center().1, 8.0 * k);
                let st = if q.depth == 0 { main } else { thin };
                let pts: Vec<(f32, f32)> = draw::brace(first.rect.center().1, last.rect.center().1, mid, 8.0).map(|(y, x)| (at - x * bow, y)).collect();
                path(&pts, 0.0, st);
                path(&[(px, mid), (at - bow, mid)], 0.0, st);
            }
        }
    }
    for q in &l.placed {
        let Some(pp) = m.nodes[q.id].parent.and_then(|par| l.get(par)) else { continue };
        let st = if q.depth == 1 { main } else { thin };
        if let Some(pts) = l.link(q.id) {
            path(pts, 10.0, st);
        } else if !kind.brackets() && q.dir != Dir::Spine {
            let Some((a, c)) = draw::edge_points(pp, q, m.style.shape) else { continue };
            if matches!(q.dir, Dir::List | Dir::ListUp) {
                path(&[a, (a.0, c.1), c], 6.0, st);
            } else {
                let c = l.curve(q.id).unwrap_or_else(|| crate::route::default_curve(a, c, matches!(q.dir, Dir::Down | Dir::Up)));
                p.add(egui::epaint::CubicBezierShape::from_points_stroke(c.map(|(x, y)| tp(x, y)), false, Color32::TRANSPARENT, st));
            }
        }
    }
    for q in &l.placed {
        let r = area(&q.rect);
        // sehr kleine Punkte bleiben als Strich erkennbar
        let r = Rect::from_center_size(r.center(), r.size().max(vec2(4.0, 1.8)));
        let (round, fill) = match q.depth {
            0 => (r.height() / 2.0, accent),
            1 => ((r.height() * 0.3).min(2.5), accent.gamma_multiply(0.7)),
            _ => (r.height() / 2.0, line.gamma_multiply(0.42)),
        };
        if kind == LayoutKind::Bubble {
            p.add(egui::Shape::ellipse_filled(r.center(), r.size() / 2.0, fill));
        } else {
            p.rect_filled(r, round, fill);
        }
    }
}
