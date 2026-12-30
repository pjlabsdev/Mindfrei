//! Motive an den Punkten: Auswahl je Punkt und Zeichnung nach den Vorgaben im Kern
//! ([`mindfrei_core::edraw::things`]).

use super::*;
use mindfrei_core::edraw::things::{Op, Thing};

/// Weiche Linie durch alle Punkte (Catmull-Rom).
fn smooth(v: &[Pos2], ring: bool) -> Vec<Pos2> {
    let n = v.len() as i32;
    let at = |i: i32| if ring { v[i.rem_euclid(n) as usize] } else { v[i.clamp(0, n - 1) as usize] };
    let spans = if ring { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans as usize * 6 + 1);
    for i in 0..spans {
        let (a, b, c, d) = (at(i - 1).to_vec2(), at(i).to_vec2(), at(i + 1).to_vec2(), at(i + 2).to_vec2());
        for k in 0..6 {
            let t = k as f32 / 6.0;
            let p = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            out.push(p.to_pos2());
        }
    }
    if !ring {
        out.extend(v.last().copied());
    }
    out
}

fn shape(i: &mut Ink, o: &Op, flip: bool, tint: Color32) {
    let col = o.color.map_or(tint, h);
    let m = if flip { -1.0 } else { 1.0 };
    let v: Vec<f32> = o.v.iter().map(|x| x / 100.0).collect();
    let pts = |v: &[f32]| -> Vec<(f32, f32)> { v.as_chunks::<2>().0.iter().map(|p| (p[0] * m, p[1])).collect() };
    match (o.kind, v.as_slice()) {
        (b'o', [x, y, r]) => i.dot(col, x * m, *y, *r),
        (b'o', [x, y, a, b]) => i.oval(col, x * m, *y, *a, *b),
        (b'o', [x, y, a, b, _]) => i.tilt(col, x * m, *y, *a, *b, o.v[4] * m),
        (b'p', _) => i.poly(col, &pts(&v)),
        (b'q', [k, rest @ ..]) => i.soft(col, *k, &pts(rest)),
        (b'b', _) => {
            let ring = smooth(&around(i.c, i.r, &pts(&v)), true);
            i.pen.fill_shape(&ring, col);
        }
        (b'l', [w, rest @ ..]) => i.line(col, *w, &pts(rest)),
        (b's', [w, rest @ ..]) => {
            let line = smooth(&around(i.c, i.r, &pts(rest)), false);
            i.pen.polyline(&line, w * i.r, col, false);
        }
        (b'r', [a, b, c, d, k]) => i.bar(col, (a * m, *b), (c * m, *d), *k),
        (b'f', [a, b, c, d, w]) => i.leaf(col, (a * m, *b), (c * m, *d), *w),
        (b't', [x, y, r, _, n]) => i.star(col, x * m, *y, *r, (o.v[3] as usize).clamp(2, 40), *n),
        (b'a', [w, x, y, r, ..]) => i.arc(col, *w, x * m, *y, *r, span(o.v[4], o.v[5], flip)),
        (b'u', [x, y, r, ..]) => i.cap(col, x * m, *y, *r, span(o.v[3], o.v[4], flip)),
        (b'e', [x, y, d, r]) => {
            let c = i.at(x * m, *y);
            animals::heads::eyes(i.pen, c, d * i.r, r * i.r);
        },
        _ => {}
    }
}

/// Winkel eines Bogens, wahlweise an der Senkrechten gespiegelt.
fn span(from: f32, to: f32, flip: bool) -> (f32, f32) {
    if flip { (180.0 - to, 180.0 - from) } else { (from, to) }
}

/// Zeichnet ein Motiv um `c` mit Halbmesser `r`; `tint` ist die Farbe des Asts, `out` zeigt vom Punkt
/// zur Mitte der Map (−1 nach links, 1 nach rechts).
pub(in crate::app) fn draw_thing(pen: &mut dyn Pen, t: &Thing, c: Pos2, r: f32, tint: Color32, out: f32) {
    if let Some((design, k)) = t.code {
        if let Some(m) = mindfrei_core::edraw::own::motif(design) {
            own_picture(&mut Ink { pen, c, r }, m, k, tint, out);
        }
        return;
    }
    let i = &mut Ink { pen, c, r };
    for o in &t.ops {
        if o.mirror {
            shape(i, o, true, tint);
        }
        shape(i, o, false, tint);
    }
}

/// Bild Nr. `k`, das für das Design `m` gezeichnet ist.
pub(super) fn own_picture(i: &mut Ink, m: Motif, k: usize, tint: Color32, out: f32) {
    match m {
        Motif::Food(_) => food::things::slice(i.pen, i.c, i.r * 0.92, tint, 9, 0.35),
        Motif::Animals(o) => animals::animal_thing(i, o, k, tint),
        Motif::Snack(o) => snacks::snack_thing(i, o, k, tint, out),
        Motif::Season(o) => seasons::season_thing(i, o, k),
        Motif::Idea(o) => ideas::idea_thing(i, o, k),
        Motif::World(o) => worlds::world_thing(i, o, k),
        _ => {}
    }
}

/// Haben die Hauptäste dieses Designs von sich aus ein Bild?
fn marked(m: Motif) -> bool {
    matches!(m, Motif::Food(_) | Motif::Animals(_) | Motif::Snack(_) | Motif::Season(_) | Motif::Idea(_) | Motif::World(_) | Motif::School(_))
}

/// Linienzug ohne sein letztes Stück der Länge `d`.
fn shorter(pts: &[Pos2], mut d: f32) -> Vec<Pos2> {
    let mut v = pts.to_vec();
    while let [.., a, b] = v.as_slice() {
        let (a, b) = (*a, *b);
        let l = a.distance(b);
        v.pop();
        if l > d {
            v.push(b.lerp(a, d / l));
            break;
        }
        d -= l;
    }
    v
}

impl Scene<'_> {
    /// Linie zu einem Punkt; trägt er vor dem Text ein Bild, endet sie dahinter.
    pub(in super::super) fn motif_line(&self, pen: &mut dyn Pen, m: Motif, pts: &[Pos2], w: f32, col: Color32, p: &Placed) {
        let pick = mindfrei_core::edraw::things::pick(self.map, p.id);
        if p.depth > 1 && pick.own && pick.thing.is_some() {
            let hidden = self.r(&p.rect).height().min(46.0 * self.z) * 0.5;
            return self.motif_edge(pen, m, &shorter(pts, hidden), w, col, p.depth);
        }
        self.motif_edge(pen, m, pts, w, col, p.depth);
    }

    pub(super) fn badge(&self, pen: &mut dyn Pen, m: Motif, p: &Plate, r: f32, back: f32) {
        let (c, tint) = (p.stem(-r * back), p.fill.unwrap_or(self.theme.background));
        let out = if p.left { 1.0 } else { -1.0 };
        match (p.pick.thing, p.pick.own) {
            (Some(t), _) => draw_thing(pen, t, c, r, tint, out),
            (None, true) => {}
            (None, false) => own_picture(&mut Ink { pen, c, r }, m, self.nearest(p.fill, 6), tint, out),
        }
    }

    /// Bild an einem Punkt, dessen Design dort von sich aus keines zeichnet.
    pub(super) fn small_badge(&self, pen: &mut dyn Pen, m: Motif, p: &Plate) {
        let (Some(t), true) = (p.pick.thing, p.pick.own && (p.is_text() || p.depth > 1 || !marked(m))) else { return };
        let out = if p.left { 1.0 } else { -1.0 };
        let r = p.r.height().min(46.0 * self.z) * 0.6;
        let c = p.stem(if p.is_text() { -r * 0.9 } else { -r * 0.4 });
        draw_thing(pen, t, c, r, p.color().unwrap_or(self.theme.text), out);
    }
}
