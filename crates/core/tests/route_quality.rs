//! Güte der Linienführung über viele erzeugte Maps: Berührungen, Kreuzungen, aufeinanderliegende
//! Linien und unruhige Verläufe. `arrows_stay_clear` prüft einen kleinen Teil; Messung über alle:
//! `cargo test --release -p mindfrei-core --test route_quality -- --ignored --nocapture`
//! Mit `ROUTE_SVG=<Ordner>` entsteht zusätzlich ein Bild je Map.

use mindfrei_core::layout::{self, Dir, Layout, LayoutKind, Rect};
use mindfrei_core::model::{Arrow, Map, NodeId};
use mindfrei_core::route::{self, P};

#[path = "route_quality/extra.rs"]
mod extra;
use extra::*;

/// Kleiner, wiederholbarer Zufall.
struct Rnd(u64);
impl Rnd {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}

const KINDS: [LayoutKind; 14] = [
    LayoutKind::Mindmap,
    LayoutKind::Logic,
    LayoutKind::OrgChart,
    LayoutKind::Tree,
    LayoutKind::Radial,
    LayoutKind::UpDown,
    LayoutKind::Timeline,
    LayoutKind::TimelineVertical,
    LayoutKind::Outline,
    LayoutKind::Fishbone,
    LayoutKind::Rows,
    LayoutKind::Grid,
    LayoutKind::Bubble,
    LayoutKind::TreeTable,
];

fn scene(kind: LayoutKind, seed: u64) -> Map {
    let mut r = Rnd(seed * 7919 + 13);
    let mut m = Map::new("Zentrales Thema");
    m.style.layout = kind;
    let words = ["Ziele", "Budget klären", "Zeitplan", "Team", "Rückmeldung einholen", "Test", "Abnahme", "Risiken bewerten", "Schulung", "Übergabe an Betrieb"];
    let mut all = Vec::new();
    for i in 0..4 + r.below(3) {
        let a = m.add_child(m.root, words[(i + seed as usize) % words.len()]);
        all.push(a);
        for _ in 0..1 + r.below(4) {
            let b = m.add_child(a, words[r.below(words.len())]);
            all.push(b);
            for _ in 0..r.below(3) {
                all.push(m.add_child(b, words[r.below(words.len())]));
            }
        }
    }
    // jede zweite Map: verschobene Punkte, Umrandung und Zusammenfassung
    if seed % 2 == 1 {
        for _ in 0..3 {
            let n = all[r.below(all.len())];
            m.nodes[n].offset = Some((r.below(160) as f32 - 40.0, r.below(160) as f32 - 80.0));
        }
        let kids = m.nodes[m.root].children.clone();
        m.nodes[kids[1]].boundary = Some("Bereich".into());
        m.nodes[kids[2]].summary = Some("Zusammenfassung".into());
    }
    // die Hälfte der Beziehungen hängt an einem gemeinsamen Punkt
    let hub = all[r.below(all.len())];
    for k in 0..5 + r.below(4) {
        let (f, t) = (if k % 2 == 0 { hub } else { all[r.below(all.len())] }, all[r.below(all.len())]);
        let known = m.arrows.iter().any(|a| (a.from, a.to) == (f, t));
        if f != t && !known {
            m.arrows.push(Arrow { from: f, to: t, label: String::new(), color: None, bend: None, look: None });
        }
    }
    m
}

fn dist(a: P, b: P) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn cross(a: P, b: P, c: P, d: P) -> bool {
    let o = |p: P, q: P, r: P| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
    o(c, d, a) * o(c, d, b) < 0.0 && o(a, b, c) * o(a, b, d) < 0.0
}

fn crossings(a: &[P], b: &[P]) -> usize {
    a.windows(2).map(|u| b.windows(2).filter(|v| cross(u[0], u[1], v[0], v[1])).count()).sum()
}

fn seg_dist(p: P, a: P, b: P) -> f32 {
    let ab = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * ab.0 + (p.1 - a.1) * ab.1) / (ab.0 * ab.0 + ab.1 * ab.1).max(1e-6)).clamp(0.0, 1.0);
    dist(p, (a.0 + ab.0 * t, a.1 + ab.1 * t))
}

/// Länge von `a`, die dicht an `b` entlangläuft (Kreuzungen zählen kaum).
fn together(a: &[P], b: &[P], near: f32) -> f32 {
    a.windows(2)
        .filter(|w| {
            let m = ((w[0].0 + w[1].0) / 2.0, (w[0].1 + w[1].1) / 2.0);
            b.windows(2).any(|v| {
                let (du, dv) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (v[1].0 - v[0].0, v[1].1 - v[0].1));
                let cos = (du.0 * dv.0 + du.1 * dv.1).abs() / (du.0.hypot(du.1) * dv.0.hypot(dv.1)).max(1e-6);
                cos > 0.9 && seg_dist(m, v[0], v[1]) < near
            })
        })
        .map(|w| dist(w[0], w[1]))
        .sum()
}

/// Gleichmäßig dichte Punkte entlang eines Wegs.
fn points(path: &route::Path) -> Vec<P> {
    path.iter().enumerate().flat_map(|(k, c)| route::sample(c, 40).into_iter().skip(usize::from(k > 0))).collect()
}

/// Alle gezeichneten Astlinien mit ihren beiden Punkten.
fn branches(m: &Map, l: &Layout) -> Vec<(NodeId, NodeId, Vec<P>)> {
    let mut out = Vec::new();
    let mut trunk: Vec<(NodeId, bool, f32)> = Vec::new();
    for p in &l.placed {
        let Some(par) = m.nodes[p.id].parent else { continue };
        if let Some(pts) = l.link(p.id) {
            out.push((par, p.id, pts.to_vec()));
        } else if let Some(path) = l.path(p.id) {
            out.push((par, p.id, points(path)));
        } else if let (Dir::List | Dir::ListUp, Some(pp)) = (p.dir, l.get(par)) {
            if let Some((a, b)) = route::edge_points(pp, p, &m.style) {
                // gemeinsamer Stamm der Liste: je Unterpunkt nur das Stück ab dem vorigen
                let up = p.dir == Dir::ListUp;
                let from = trunk.iter().filter(|t| t.0 == par && t.1 == up).map(|t| t.2).fold(a.1, |m, y| if up { m.min(y) } else { m.max(y) });
                trunk.push((par, up, b.1));
                let start = if (from < b.1) != up { from } else { b.1 };
                out.push((par, p.id, vec![(a.0, start), (a.0, b.1), b]));
            }
        }
    }
    out
}

#[derive(Default, Debug, Clone, Copy)]
struct Score {
    arrows: usize,
    /// Beziehung läuft durch einen fremden Punkt oder eine Zusammenfassung
    through: usize,
    /// Beziehungen, deren Anfang oder Ende unter einem fremden Punkt liegt
    hidden: usize,
    /// Beziehung läuft durch ihren eigenen Anfangs- oder Zielpunkt
    own: usize,
    /// näher als 4 an einem fremden Punkt vorbei
    graze: usize,
    /// Ast läuft durch einen fremden Punkt
    branch_through: usize,
    arrow_arrow: usize,
    arrow_branch: usize,
    branch_branch: usize,
    /// Länge aufeinanderliegender Linien
    together: f32,
    /// zwei Beziehungen setzen an derselben Stelle an
    piled: usize,
    /// engster Bogen unter 12 Einheiten Radius
    tight: usize,
    /// Wechsel der Drehrichtung (Schlangenlinien) über den ersten hinaus
    wiggle: usize,
    /// Weglänge gegenüber der direkten Strecke, Summe
    detour: f32,
    /// wie `graze`, ohne Beziehungen, deren Ende verdeckt ist
    graze_free: usize,
    /// Kreuzung unter weniger als 30 Grad
    acute: usize,
    /// Nahtstelle, an der die Krümmung springt
    kink: usize,
    /// Länge, auf der Beziehungen näher als 6 gleich laufen
    close: f32,
    /// Beschriftung läge über einem Punkt oder auf einer anderen Beziehung
    label: usize,
    /// Beziehung springt, wenn ein Punkt um 5 rückt
    jumps: usize,
}

impl Score {
    fn add(&mut self, o: &Score) {
        self.arrows += o.arrows;
        self.through += o.through;
        self.hidden += o.hidden;
        self.own += o.own;
        self.graze += o.graze;
        self.branch_through += o.branch_through;
        self.arrow_arrow += o.arrow_arrow;
        self.arrow_branch += o.arrow_branch;
        self.branch_branch += o.branch_branch;
        self.together += o.together;
        self.piled += o.piled;
        self.tight += o.tight;
        self.wiggle += o.wiggle;
        self.detour += o.detour;
        self.graze_free += o.graze_free;
        self.acute += o.acute;
        self.kink += o.kink;
        self.close += o.close;
        self.label += o.label;
        self.jumps += o.jumps;
    }
}

fn grow(r: Rect, d: f32) -> Rect {
    Rect { x: r.x - d, y: r.y - d, w: r.w + 2.0 * d, h: r.h + 2.0 * d }
}

fn touches(pts: &[P], r: Rect) -> bool {
    r.w > 0.0 && r.h > 0.0 && pts.iter().any(|&(x, y)| r.contains(x, y))
}

fn judge(m: &Map, l: &Layout) -> Score {
    let mut s = Score::default();
    let lines = branches(m, l);
    let paths: Vec<Option<Vec<P>>> = (0..m.arrows.len()).map(|i| route::arrow_path(l, i).map(points)).collect();
    for (par, id, pts) in &lines {
        // Punkte, die auf einem der beiden Enden liegen, lassen sich nicht umgehen
        let ends: Vec<Rect> = [*par, *id].iter().filter_map(|n| l.get(*n)).map(|p| grow(p.rect, 14.0)).collect();
        let over = |r: &Rect| ends.iter().any(|e| e.x < r.right() && r.x < e.right() && e.y < r.bottom() && r.y < e.bottom());
        s.branch_through += l.placed.iter().filter(|p| p.id != *par && p.id != *id && !over(&p.rect) && touches(pts, grow(p.rect, -1.0))).count();
    }
    for (i, a) in lines.iter().enumerate() {
        for b in &lines[i + 1..] {
            // gemeinsamer Punkt: die Linien treffen sich dort ohnehin
            if a.0 != b.0 && a.1 != b.0 && a.0 != b.1 {
                s.branch_branch += crossings(&a.2, &b.2);
            }
        }
    }
    for (i, a) in m.arrows.iter().enumerate() {
        let Some(pts) = &paths[i] else { continue };
        let (Some(pf), Some(pt)) = (l.get(a.from), l.get(a.to)) else { continue };
        s.arrows += 1;
        let boxes: Vec<Rect> = l.placed.iter().filter(|p| p.id != a.from && p.id != a.to).map(|p| p.rect).chain(l.summaries.iter().map(|x| x.label)).collect();
        let hit = boxes.iter().filter(|r| touches(pts, grow(**r, -1.0))).count();
        // liegt nach freiem Verschieben ein fremder Punkt auf einem der Enden, gibt es keinen freien Weg dorthin
        let hidden = boxes.iter().any(|b| [pf.rect, pt.rect].iter().any(|e| e.x < b.right() && b.x < e.right() && e.y < b.bottom() && b.y < e.bottom()));
        s.through += if hidden { 0 } else { hit };
        s.hidden += usize::from(hidden);
        let grazed = boxes.iter().filter(|r| touches(pts, grow(**r, 4.0))).count() - hit;
        s.graze += grazed;
        s.graze_free += if hidden { 0 } else { grazed };
        s.kink += route::arrow_path(l, i).map_or(0, kinks);
        s.label += usize::from(label_clash(pts, l, &paths, i));
        s.own += usize::from(touches(pts, grow(pf.rect, -1.0)) || touches(pts, grow(pt.rect, -1.0)));
        for (_, _, b) in &lines {
            s.arrow_branch += crossings(pts, b);
            s.acute += acute(pts, b);
            s.together += together(pts, b, 5.0);
        }
        for q in paths[i + 1..].iter().flatten() {
            s.arrow_arrow += crossings(pts, q);
            s.acute += acute(pts, q);
            s.close += together(pts, q, 6.0);
            s.together += together(pts, q, 5.0);
            let ends = |v: &[P]| [v[0], v[v.len() - 1]];
            s.piled += ends(pts).iter().flat_map(|e| ends(q).map(|f| dist(*e, f))).filter(|d| *d < 5.0).count();
        }
        // Krümmung über gleich lange Stücke
        let mut even = vec![pts[0]];
        for &p in pts {
            if even.last().is_some_and(|q| dist(*q, p) >= 4.0) {
                even.push(p);
            }
        }
        let turns: Vec<f32> = even
            .windows(3)
            .map(|w| {
                let (u, v) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (w[2].0 - w[1].0, w[2].1 - w[1].1));
                (u.0 * v.1 - u.1 * v.0).atan2(u.0 * v.0 + u.1 * v.1) / dist(w[0], w[1]).max(1.0)
            })
            .collect();
        s.tight += usize::from(turns.iter().any(|t| t.abs() > 1.0 / 12.0));
        // Drehsinn zählt erst ab etwa 9 Grad je Bogen
        let (mut signs, mut run) = (Vec::new(), 0.0f32);
        for t in turns.iter().map(|t| t * 4.0).chain([0.0]) {
            if run != 0.0 && t * run < 0.0 {
                if run.abs() > 0.15 {
                    signs.push(run.signum());
                }
                run = 0.0;
            }
            run += t;
        }
        if run.abs() > 0.15 {
            signs.push(run.signum());
        }
        signs.dedup();
        s.wiggle += signs.len().saturating_sub(2);
        let total: f32 = pts.windows(2).map(|w| dist(w[0], w[1])).sum();
        s.detour += total / dist(pts[0], pts[pts.len() - 1]).max(40.0);
    }
    s
}

fn svg(m: &Map, l: &Layout) -> String {
    use std::fmt::Write;
    let mut b = l.placed.iter().fold(l.bounds, |b, p| layout::union(b, p.rect));
    let paths: Vec<Vec<P>> = (0..m.arrows.len()).filter_map(|i| route::arrow_path(l, i).map(points)).collect();
    for &(x, y) in paths.iter().flatten() {
        b = layout::union(b, Rect { x, y, w: 0.0, h: 0.0 });
    }
    let b = grow(b, 12.0);
    let mut o = String::new();
    let poly = |pts: &[P]| pts.iter().map(|p| format!("{:.1},{:.1}", p.0, p.1)).collect::<Vec<_>>().join(" ");
    let _ = write!(o, r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" width="{}" height="{}"><rect x="{}" y="{}" width="100%" height="100%" fill="#fff"/><g fill="none">"##, b.x, b.y, b.w, b.h, b.w, b.h, b.x, b.y);
    for f in &l.frames {
        let _ = write!(o, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="8" stroke="#c9b458" stroke-dasharray="5 4"/>"##, f.rect.x, f.rect.y, f.rect.w, f.rect.h);
    }
    for a in &l.axes {
        let _ = write!(o, r##"<polyline points="{}" stroke="#ccd3dc" stroke-width="2"/>"##, poly(a));
    }
    for (_, _, pts) in branches(m, l) {
        let _ = write!(o, r##"<polyline points="{}" stroke="#8fa3bb" stroke-width="1.8"/>"##, poly(&pts));
    }
    let _ = write!(o, "</g>");
    for r in l.placed.iter().map(|p| p.rect).chain(l.summaries.iter().map(|s| s.label)) {
        let _ = write!(o, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="5" fill="#e8eef6" stroke="#5b7291"/>"##, r.x, r.y, r.w, r.h);
    }
    for p in &l.placed {
        let _ = write!(o, r##"<text x="{}" y="{}" font-family="sans-serif" font-size="11" text-anchor="middle" fill="#223">{}</text>"##, p.rect.center().0, p.rect.center().1 + 4.0, m.nodes[p.id].text);
    }
    let colors = ["#d43d51", "#2a7f62", "#7b3fb5", "#d97706", "#0e7490", "#a21caf", "#4d7c0f", "#1d4ed8"];
    for (i, pts) in paths.iter().enumerate() {
        let c = colors[i % colors.len()];
        let _ = write!(o, r##"<polyline points="{}" fill="none" stroke="{c}" stroke-width="1.7"/>"##, poly(pts));
        let e = pts[pts.len() - 1];
        let q = pts.iter().rev().find(|q| dist(**q, e) > 7.0).copied().unwrap_or(pts[0]);
        let d = ((e.0 - q.0) / dist(q, e).max(0.1) * 9.0, (e.1 - q.1) / dist(q, e).max(0.1) * 9.0);
        let head = [e, (e.0 - d.0 - d.1 * 0.45, e.1 - d.1 + d.0 * 0.45), (e.0 - d.0 + d.1 * 0.45, e.1 - d.1 - d.0 * 0.45)];
        let _ = write!(o, r##"<polygon points="{}" fill="{c}"/>"##, poly(&head));
    }
    o + "</svg>"
}

fn arrange(m: &Map, kind: LayoutKind) -> Layout {
    let widths: Vec<f32> = m.nodes.iter().map(|n| layout::estimate_text_width(&n.text) + 18.0).collect();
    layout::compute(m, kind, &|id, d| (widths[id], [40.0, 32.0, 26.0][d.min(2)]))
}

/// Beziehungen laufen nicht durch Punkte und liegen kaum aufeinander.
#[test]
fn arrows_stay_clear() {
    let mut sum = Score::default();
    for kind in [LayoutKind::Mindmap, LayoutKind::Logic, LayoutKind::OrgChart, LayoutKind::Outline] {
        for seed in 0..4 {
            let m = scene(kind, seed);
            sum.add(&judge(&m, &arrange(&m, kind)));
        }
    }
    assert!(sum.arrows > 80);
    assert!(sum.hidden * 5 < sum.arrows, "{sum:#?}");
    assert_eq!((sum.through, sum.own), (0, 0), "{sum:#?}");
    assert!(sum.graze_free * 20 < sum.arrows && sum.kink * 10 < sum.arrows, "{sum:#?}");
    assert!(sum.piled * 20 < sum.arrows && sum.together < sum.arrows as f32 * 12.0, "{sum:#?}");
}

#[test]
#[ignore]
fn route_quality() {
    let dir = std::env::var("ROUTE_SVG").ok();
    let mut sum = Score::default();
    let t = std::time::Instant::now();
    for kind in KINDS {
        let mut part = Score::default();
        for seed in 0..12 {
            let m = scene(kind, seed);
            let l = arrange(&m, kind);
            let mut s = judge(&m, &l);
            s.jumps = jumps(&m, kind, &l);
            if let Some(d) = &dir {
                std::fs::write(format!("{d}/{kind:?}-{seed}.svg"), svg(&m, &l)).unwrap();
                eprintln!("  {kind:?}-{seed}: {s:?}");
            }
            part.add(&s);
        }
        eprintln!("{kind:?}: {part:?}");
        sum.add(&part);
    }
    eprintln!("Summe ({:.1} s): {sum:#?}", t.elapsed().as_secs_f32());
}
