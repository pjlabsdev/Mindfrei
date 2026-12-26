//! Geführte Linien (Listen, Stämme, Gräten): Ihr Weg liegt fest, die Linienform der Map zeigt sich
//! in den Ecken. Dazu die Frage, wo eine Anordnung überhaupt Linien mit wählbarer Form hat.

use super::*;

/// Kleinere Rundung bei „Winkel, abgerundet“, damit sie sich von der Kurve unterscheidet
const SMALL: f32 = 0.45;

/// Linienzug mit den Ecken der Linienform; dazu, ab welchem Punkt das letzte Stück beginnt
/// (es trägt die Farbe des Asts, davor liegt der gemeinsame Stamm).
pub(super) fn corners(pts: &[Pos2], style: LineStyle, radius: f32) -> (Vec<Pos2>, usize) {
    let n = pts.len();
    if n < 3 {
        return (pts.to_vec(), 0);
    }
    let mut out = vec![pts[0]];
    let mut last = 0;
    for k in 1..n - 1 {
        let (p, q, next) = (pts[k - 1], pts[k], pts[k + 1]);
        // eine Ecke teilt sich jede Strecke mit der nächsten; ganz außen gehört sie ihr allein
        let room = |len: f32, alone: bool| if alone && style == LineStyle::Arc { len } else { len / 2.0 };
        let most = room(p.distance(q), k == 1).min(room(q.distance(next), k + 2 == n));
        let rad = match style {
            LineStyle::Elbow => 0.0,
            LineStyle::RoundElbow => (radius * SMALL).min(most),
            LineStyle::Arc => most,
            _ => radius.min(most),
        };
        last = out.len();
        if rad < 0.5 {
            out.push(q);
            continue;
        }
        let a = q + (p - q).normalized() * rad;
        let b = q + (next - q).normalized() * rad;
        if style == LineStyle::Straight {
            // schräg abgeschnitten
            out.extend([a, b]);
        } else {
            // quadratische Bézierkurve mit der Ecke als Stützpunkt
            out.extend((0..=6).map(|i| a.lerp(q, i as f32 / 6.0).lerp(q.lerp(b, i as f32 / 6.0), i as f32 / 6.0)));
        }
        if style != LineStyle::Arc {
            last = out.len() - 1;
        }
    }
    out.push(pts[n - 1]);
    (out, last)
}

/// Linienzug, der zum Ende hin schmaler wird: bis zum Punkt `last` wie `trunk` (Stärke, Farbe),
/// danach wie `own`.
pub(super) fn tapered(pen: &mut dyn Pen, pts: &[Pos2], last: usize, trunk: (f32, Color32), own: (f32, Color32), step: f32) {
    let total: f32 = pts.windows(2).map(|v| v[0].distance(v[1])).sum::<f32>().max(1.0);
    let mut done = 0.0;
    for (k, v) in pts.windows(2).enumerate() {
        let len = v[0].distance(v[1]);
        let (w, col) = if k < last { trunk } else { own };
        let n = (len / step.max(1.0)).ceil().clamp(1.0, 40.0) as usize;
        let over = (v[1] - v[0]).normalized() * (step / 16.0);
        for i in 0..n {
            let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let left = 1.0 - (done + len * a) / total;
            // ein Stück über das Ende hinaus: sonst zeigen sich an den Nähten feine Lücken
            pen.polyline(&[v[0].lerp(v[1], a), v[0].lerp(v[1], b) + over], (w * (0.45 + 1.6 * left)).max(0.8), col, false);
        }
        done += len;
    }
}

/// Führt eine eigene Linie zu diesem Punkt? Klammern, Achsen, Zellen und Ringe haben keine.
pub fn own_line(map: &Map, l: &layout::Layout, p: &Placed) -> bool {
    if map.nodes[p.id].parent.is_none_or(|q| l.get(q).is_none()) || map.nodes[p.id].free.is_some() {
        return false;
    }
    l.link(p.id).is_some() || !matches!(p.dir, Dir::Spine | Dir::Free) && !(l.kind.brackets() && matches!(p.dir, Dir::Right | Dir::Left))
}

/// Was die Linien einer fertigen Anordnung annehmen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineUse {
    /// Es gibt Themen, die am Elternthema hängen (sonst ist noch nichts zu entscheiden).
    pub any: bool,
    /// Mindestens eine Linie nimmt die gewählte Linienform an.
    pub form: bool,
    /// Mindestens eine Linie oder Fläche trägt die Farbe ihres Asts.
    pub color: bool,
}

/// Welche Schalter der Gruppe „Linie“ sind in dieser Anordnung zu sehen? Achsen, Klammern, Zellen
/// und gerade Speichen haben keine wählbare Form.
pub fn line_use(map: &Map, l: &layout::Layout) -> LineUse {
    let mut u = LineUse { color: !l.panels.is_empty() || !l.summaries.is_empty(), ..Default::default() };
    for p in &l.placed {
        let Some(pp) = map.nodes[p.id].parent.and_then(|q| l.get(q)) else { continue };
        if map.nodes[p.id].free.is_some() {
            continue;
        }
        u.any = true;
        if own_line(map, l, p) {
            u.color = true;
            u.form |= l.link(p.id).is_none_or(|pts| pts.len() > 2);
        } else if l.kind.brackets() && matches!(p.dir, Dir::Right | Dir::Left) {
            // die Klammer der Mitte gehört allen Hauptästen einer Seite
            let alone = || map.nodes[pp.id].children.iter().filter(|&&c| l.get(c).is_some_and(|c| c.dir == p.dir)).count() == 1;
            u.color |= pp.depth > 0 || alone();
        } else if p.dir == Dir::Spine {
            // in Zeilen trägt jeder Hauptast seine eigene Achse
            u.color |= l.kind == LayoutKind::Rows && pp.depth > 0;
        }
    }
    u
}
