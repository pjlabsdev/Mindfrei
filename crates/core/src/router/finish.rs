//! Fertigstellen eines Wegs, Linienindex und Bewertung.

use super::*;

/// Länge des geraden Endstücks vor einer Pfeilspitze.
pub(super) const ARROW_LEAD: f32 = 26.0;

/// Glättet die Wegmarken (Catmull-Rom). Berührt ein Teilstück einen Punkt, werden nur dessen
/// Ziehpunkte zu den Enden hin gestrafft (Richtung bleibt, die Linie bleibt also glatt) – so wie
/// Spline-Anpassung zwischen Hindernissen in Diagramm-Werkzeugen arbeitet.
pub(super) fn finish(all: &[P], d0: Option<P>, d1: Option<P>, rects: &[Rect], lines: &[(P, P)], force_inner: bool) -> Path {
    let grown: Vec<Rect> = rects.iter().map(|r| grow(*r, 2.0)).collect();
    let hit = |c: &Curve| {
        let pts = crate::route::sample(c, 20);
        let bb = bounds_of(&pts);
        // nur Punkte, die die Kurve überhaupt erreichen kann
        grown.iter().filter(|r| r.x <= bb.right() && r.right() >= bb.x && r.y <= bb.bottom() && r.bottom() >= bb.y).any(|r| pts.iter().any(|&(x, y)| r.contains(x, y)))
    };
    // Kreuzungen mit vorhandenen Linien – die Kurve darf keine neuen erzeugen
    let index = LineIndex::new(lines);
    let crossings = |pts: &[P]| index.crossings(pts);
    // Kreuzungen des gefundenen Wegs: für alle Bögen einer Anpassung dieselben, nur einmal zählen
    let poly_memo: std::cell::Cell<(usize, usize, usize)> = std::cell::Cell::new((0, 0, 0));
    let poly_crossings = |poly: &[P]| {
        let key = (poly.as_ptr() as usize, poly.len());
        let (p, l, n) = poly_memo.get();
        if (p, l) == key && l > 0 {
            return n;
        }
        let n = crossings(poly);
        poly_memo.set((key.0, key.1, n));
        n
    };
    // 1. Wahl: wenige weite Bögen, die nur so oft geteilt werden, wie die Hindernisse es verlangen
    let n = all.len();
    if n >= 2 {
        // Anlaufpunkte der Äste nur für die Suche – die Richtungen tragen sie schon
        // (bei Beziehungen sind es die Ring-Stellen rund um Anfang und Ziel)
        let core: Vec<P> = if n >= 4 { [&all[..1], &all[2..n - 2], &all[n - 1..]].concat() } else { all.to_vec() };
        // Kurve bleibt in einem Schlauch um den gefundenen Weg: keine weit ausholenden Bögen
        let near_poly = |c: &Curve, poly: &[P]| {
            let chord = len(sub(poly[poly.len() - 1], poly[0]));
            let tube = (24.0 + chord * 0.12).min(70.0);
            crate::route::sample(c, 20).iter().all(|&q| poly.windows(2).map(|w| seg_dist(q, w[0], w[1])).fold(f32::INFINITY, f32::min) <= tube)
        };
        let ok = |c: &Curve, poly: &[P]| !hit(c) && near_poly(c, poly) && crossings(&crate::route::sample(c, 20)) <= poly_crossings(poly);
        let allowed_total = crossings(all);
        let mut best: Option<(f32, Path)> = None;
        for pts in [&core[..], all] {
            let m = pts.len();
            if m < 2 {
                continue;
            }
            let own0 = unit(sub(pts[1], pts[0]));
            let own1 = unit(sub(pts[m - 1], pts[m - 2]));
            // Richtung an den Enden fest: senkrecht aus der Seite heraus und senkrecht hinein
            let t0s: Vec<P> = vec![d0.unwrap_or(own0)];
            let t1s: Vec<P> = vec![d1.unwrap_or(own1)];
            for &t0 in &t0s {
                for &t1 in &t1s {
                    // Beziehungen: gerades Endstück vor der Pfeilspitze, in das der Bogen ruhig einläuft
                    let b = pts[m - 1];
                    let lead = if force_inner {
                        None
                    } else {
                        [ARROW_LEAD, ARROW_LEAD * 0.6].into_iter().find_map(|l| {
                            let e = sub(b, mul(t1, l));
                            let straight = [e, sub(b, mul(t1, l * 2.0 / 3.0)), sub(b, mul(t1, l / 3.0)), b];
                            (!hit(&straight) && len(sub(e, pts[0])) > l * 1.5).then_some((e, straight))
                        })
                    };
                    let mut body = pts.to_vec();
                    if let Some((e, _)) = lead {
                        body[m - 1] = e;
                    }
                    // neuer Weg: gemerkte Kreuzungszahl gilt nicht mehr (Speicher kann wiederverwendet sein)
                    poly_memo.set((0, 0, 0));
                    if let Some(mut p) = fit(&body, 0, m - 1, t0, t1, &ok, 0) {
                        if let Some((_, straight)) = lead {
                            p.push(straight);
                        }
                        // insgesamt nicht mehr Kreuzungen als der gefundene Weg
                        let sampled: Vec<P> = p.iter().flat_map(|c| crate::route::sample(c, 20)).collect();
                        if crossings(&sampled) > allowed_total {
                            continue;
                        }
                        // knapp an Linienenden vorbeischrammen wirkt wie eine Berührung
                        let graze = lines.iter().flat_map(|&(c, d)| [c, d]).filter(|&q| sampled.windows(2).any(|w| seg_dist(q, w[0], w[1]) < 8.0)).count();
                        let score = ugliness(&p) + graze as f32 * 20.0;
                        if best.as_ref().is_none_or(|(b, _)| score < *b) {
                            best = Some((score, p));
                        }
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return p;
        }
    }
    // Rückfall: Catmull-Rom durch alle Wegmarken, berührende Teilstücke gestrafft
    let mut path = smooth(all, d0, d1, 1.0, force_inner);
    for c in path.iter_mut() {
        let base = *c;
        let allowed = crossings(&[base[0], base[3]]);
        let bad = |c: &Curve| hit(c) || crossings(&crate::route::sample(c, 16)) > allowed;
        for k in [0.6, 0.3, 0.12, 0.0] {
            if !bad(c) {
                break;
            }
            *c = [base[0], add(base[0], mul(sub(base[1], base[0]), k)), add(base[3], mul(sub(base[2], base[3]), k)), base[3]];
        }
    }
    path
}

/// Umgebendes Rechteck einiger Punkte.
pub(super) fn bounds_of(pts: &[P]) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for &(x, y) in pts {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    }
    Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
}

/// Raster über den vorhandenen Linienstücken: zählt Kreuzungen, ohne jedes Stück jedes Mal zu prüfen.
/// Gleiches Ergebnis wie der Vergleich mit allen Stücken (jedes Stück zählt je Strecke höchstens einmal).
pub(super) struct LineIndex<'a> {
    pub(super) lines: &'a [(P, P)],
    pub(super) x0: f32,
    pub(super) y0: f32,
    pub(super) inv: f32,
    pub(super) cols: usize,
    pub(super) rows: usize,
    pub(super) cells: Vec<Vec<u32>>,
    /// zuletzt gezählte Strecke je Linienstück (gegen doppeltes Zählen über mehrere Zellen)
    pub(super) seen: std::cell::RefCell<(u32, Vec<u32>)>,
}

impl<'a> LineIndex<'a> {
    pub(super) const CELLS: usize = 64;

    pub(super) fn new(lines: &'a [(P, P)]) -> Self {
        let bb = bounds_of(&lines.iter().flat_map(|&(a, b)| [a, b]).collect::<Vec<P>>());
        let size = (bb.w.max(bb.h) / Self::CELLS as f32).max(8.0);
        let ok = lines.len() >= 32 && bb.w.is_finite() && bb.h.is_finite();
        let (cols, rows) = if ok { ((bb.w / size) as usize + 1, (bb.h / size) as usize + 1) } else { (0, 0) };
        let mut index = Self { lines, x0: bb.x, y0: bb.y, inv: 1.0 / size, cols, rows, cells: vec![Vec::new(); cols * rows], seen: Default::default() };
        if ok {
            for (k, &(a, b)) in lines.iter().enumerate() {
                if let Some((c0, c1, r0, r1)) = index.span(a, b) {
                    for r in r0..=r1 {
                        for c in c0..=c1 {
                            index.cells[r * cols + c].push(k as u32);
                        }
                    }
                }
            }
            index.seen.borrow_mut().1 = vec![0; lines.len()];
        }
        index
    }

    /// Zellbereich (Spalten, Zeilen) der Strecke a–b, auf das Raster beschnitten.
    pub(super) fn span(&self, a: P, b: P) -> Option<(usize, usize, usize, usize)> {
        let key = |v: f32, o: f32| floor((v - o) * self.inv);
        let (c0, c1) = (key(a.0.min(b.0), self.x0), key(a.0.max(b.0), self.x0));
        let (r0, r1) = (key(a.1.min(b.1), self.y0), key(a.1.max(b.1), self.y0));
        let (cols, rows) = (self.cols as f32, self.rows as f32);
        if !(c1 >= 0.0 && r1 >= 0.0 && c0 < cols && r0 < rows) {
            return None;
        }
        let clamp = |v: f32, n: f32| v.clamp(0.0, n - 1.0) as usize;
        Some((clamp(c0, cols), clamp(c1, cols), clamp(r0, rows), clamp(r1, rows)))
    }

    /// Zahl der Kreuzungen der Streckenzüge durch `pts` mit allen Linienstücken.
    pub(super) fn crossings(&self, pts: &[P]) -> usize {
        if self.cells.is_empty() {
            return pts.windows(2).map(|w| self.lines.iter().filter(|&&(c, d)| crate::route::seg_cross(w[0], w[1], c, d)).count()).sum();
        }
        let mut seen = self.seen.borrow_mut();
        let (stamp, marks) = &mut *seen;
        let mut n = 0;
        for w in pts.windows(2) {
            let Some((c0, c1, r0, r1)) = self.span(w[0], w[1]) else { continue };
            *stamp = stamp.wrapping_add(1);
            if *stamp == 0 {
                marks.iter_mut().for_each(|m| *m = 0);
                *stamp = 1;
            }
            for r in r0..=r1 {
                for c in c0..=c1 {
                    for &k in &self.cells[r * self.cols + c] {
                        let m = &mut marks[k as usize];
                        if *m == *stamp {
                            continue;
                        }
                        *m = *stamp;
                        let (p, q) = self.lines[k as usize];
                        if crate::route::seg_cross(w[0], w[1], p, q) {
                            n += 1;
                        }
                    }
                }
            }
        }
        n
    }
}

/// Kurvenanpassung zwischen den Wegmarken `i` und `j` mit festen Richtungen an beiden Enden:
/// erst ein einziger Bogen; passt er nicht, wird an der Wegmarke geteilt, die am weitesten von der
/// Sehne abliegt, mit glattem Übergang (gleiche Richtung auf beiden Seiten).
pub(super) fn fit(pts: &[P], i: usize, j: usize, ti: P, tj: P, ok: &dyn Fn(&Curve, &[P]) -> bool, depth: usize) -> Option<Path> {
    let (a, b) = (pts[i], pts[j]);
    let l = len(sub(b, a));
    let poly = &pts[i..=j];
    // alle Bogenweiten (auch ungleich an beiden Enden) prüfen, den ruhigsten freien Bogen nehmen
    const LAMS: [f32; 6] = [0.18, 0.25, 0.33, 0.42, 0.52, 0.65];
    let best = LAMS
        .iter()
        .flat_map(|&p| LAMS.iter().map(move |&q| (p, q)))
        .map(|(p, q)| [a, add(a, mul(ti, l * p)), sub(b, mul(tj, l * q)), b])
        .filter(|c| ok(c, poly))
        .map(|c| (ugliness(&vec![c]), c))
        .min_by(|x, y| x.0.total_cmp(&y.0));
    if let Some((_, c)) = best {
        return Some(vec![c]);
    }
    if j <= i + 1 || depth > 8 {
        return None;
    }
    // Teilungspunkt: am weitesten von der Sehne entfernt
    let k = (i + 1..j).max_by(|&x, &y| seg_dist(pts[x], a, b).total_cmp(&seg_dist(pts[y], a, b)))?;
    let tk = unit(sub(pts[k + 1], pts[k - 1]));
    let mut left = fit(pts, i, k, ti, tk, ok, depth + 1)?;
    let right = fit(pts, k, j, tk, tj, ok, depth + 1)?;
    left.extend(right);
    Some(left)
}

/// Wie unruhig eine Linie wirkt: Summe der Richtungsänderungen (scharfe Knicke zählen
/// überproportional), dazu etwas Länge und je Teilstück ein Aufschlag.
pub(crate) fn ugliness(p: &Path) -> f32 {
    let pts: Vec<P> = p.iter().enumerate().flat_map(|(k, c)| crate::route::sample(c, 16).into_iter().skip(usize::from(k > 0))).collect();
    let mut turn = 0.0;
    let mut length = 0.0;
    for w in pts.windows(3) {
        let (u, v) = (sub(w[1], w[0]), sub(w[2], w[1]));
        let (lu, lv) = (len(u), len(v));
        length += lu;
        if lu < 1e-3 || lv < 1e-3 {
            continue;
        }
        let cos = ((u.0 * v.0 + u.1 * v.1) / (lu * lv)).clamp(-1.0, 1.0);
        let a = cos.acos();
        // Krümmung je Länge: enge Bögen auf kurzer Strecke sind Haken
        turn += a * a / (lu.min(lv) / 10.0).max(0.2);
    }
    turn * 20.0 + length * 0.12 + p.len() as f32 * 2.0
}
