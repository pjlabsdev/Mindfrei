//! Wegsuche im Raster, Abkürzen und Glätten.

use super::*;

/// A* über das Raster. Zustand = Zelle × letzte Richtung, damit Knicke etwas kosten.
pub(super) fn search(f: &Field, starts: &[(usize, usize, Option<usize>)], goal: &dyn Fn(usize, usize, usize) -> bool, targets: &[P], effort: usize) -> Option<Vec<(usize, usize)>> {
    let n = f.w * f.h * 9;
    let mut g = vec![f32::INFINITY; n];
    let mut prev = vec![u32::MAX; n];
    let mut heap = BinaryHeap::new();
    let state = |x: usize, y: usize, d: usize| (y * f.w + x) * 9 + d;
    // Schätzung je Zelle nur einmal rechnen (jede Zelle wird aus bis zu acht Richtungen erreicht)
    let mut h_memo = vec![f32::NAN; f.w * f.h];
    let mut h = |x: usize, y: usize| {
        let m = &mut h_memo[y * f.w + x];
        if m.is_nan() {
            let c = f.center(x, y);
            // Abstand zum nächsten erlaubten Ziel (bei Beziehungen: die freien Seiten)
            *m = targets.iter().map(|t| ((c.0 - t.0).powi(2) + (c.1 - t.1).powi(2)).sqrt()).fold(f32::INFINITY, f32::min) / f.cell;
        }
        *m
    };
    for &(x, y, d) in starts {
        if !f.free(x, y) {
            continue;
        }
        let s = state(x, y, d.unwrap_or(8));
        g[s] = 0.0;
        heap.push(Open(h(x, y), s as u32, 0.0));
    }
    let mut budget = f.w * f.h * effort;
    while let Some(Open(_, s, gs)) = heap.pop() {
        let s = s as usize;
        let cell = s / 9;
        let d = s % 9;
        let (x, y) = (cell % f.w, cell / f.w);
        if goal(x, y, d) {
            let mut out = vec![(x, y)];
            let mut cur = s;
            while prev[cur] != u32::MAX {
                cur = prev[cur] as usize;
                out.push(((cur / 9) % f.w, (cur / 9) / f.w));
            }
            out.reverse();
            out.dedup();
            return Some(out);
        }
        budget = budget.checked_sub(1)?;
        // veralteter Eintrag (der Zustand wurde seitdem billiger erreicht und schon von dort
        // aus erweitert): erneutes Erweitern änderte nichts
        if gs > g[s] {
            continue;
        }
        for (k, &(dx, dy)) in DIRS.iter().enumerate() {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx as usize >= f.w || ny as usize >= f.h {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if !f.free(nx, ny) || (dx != 0 && dy != 0 && (!f.free(nx, y) || !f.free(x, ny))) {
                continue;
            }
            let len = if dx != 0 && dy != 0 { std::f32::consts::SQRT_2 } else { 1.0 };
            let turn = if d == 8 || d == k {
                0.0
            } else {
                let (px, py) = DIRS[d];
                // spitze Wendungen kosten viel mehr als sanfte: ruhige, weite Bögen
                match px * dx + py * dy {
                    d if d > 0 => 0.3,
                    0 => 1.5,
                    _ => 6.0,
                }
            };
            let ni = f.idx(nx, ny);
            let ng = g[s] + len * (1.0 + f.step_cost(ni)) + turn;
            let ns = state(nx, ny, k);
            if ng < g[ns] {
                g[ns] = ng;
                prev[ns] = s as u32;
                heap.push(Open(ng + h(nx, ny), ns as u32, ng));
            }
        }
    }
    None
}

/// Streicht Zwischenpunkte, solange die direkte Strecke frei bleibt und nicht mehr Linien quert.
pub(super) fn shortcut(f: &Field, pts: &[P]) -> Vec<P> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    // Linienzellen entlang des gefundenen Wegs bis zu jedem Punkt
    let mut acc = vec![0usize; pts.len()];
    for i in 1..pts.len() {
        acc[i] = acc[i - 1] + f.along(pts[i - 1], pts[i]).1;
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i < pts.len() - 1 {
        let mut j = pts.len() - 1;
        while j > i + 1 {
            let (blocked, lines) = f.along(pts[i], pts[j]);
            if !blocked && lines <= acc[j] - acc[i] {
                break;
            }
            j -= 1;
        }
        out.push(pts[j]);
        i = j;
    }
    out
}

pub(super) fn sub(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

pub(super) fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}

pub(super) fn mul(a: P, k: f32) -> P {
    (a.0 * k, a.1 * k)
}

pub(super) fn len(a: P) -> f32 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

pub(super) fn unit(a: P) -> P {
    let l = len(a);
    if l < 1e-4 { (0.0, 0.0) } else { mul(a, 1.0 / l) }
}

/// Weiche Kurve durch alle Punkte. `tension` 1 = Catmull-Rom, kleiner = straffer.
/// `d0`/`d1`: feste Richtung am Anfang bzw. Ende (Einheitsvektor), sonst frei.
pub fn smooth(pts: &[P], d0: Option<P>, d1: Option<P>, tension: f32, force_inner: bool) -> Path {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let tangent = |i: usize| -> P {
        if i == 0 {
            if let Some(d) = d0 {
                return mul(d, len(sub(pts[1], pts[0])));
            }
            return sub(pts[1], pts[0]);
        }
        if i == n - 1 {
            if let Some(d) = d1 {
                return mul(d, len(sub(pts[n - 1], pts[n - 2])));
            }
            return sub(pts[n - 1], pts[n - 2]);
        }
        // Richtung aus den Nachbarn, Länge nach der kürzeren Seite: keine Überschwinger an engen Stellen.
        // Gleich nach dem Anfang bzw. vor dem Ende gilt die feste Richtung.
        let d = match (i, d0.filter(|_| force_inner), d1.filter(|_| force_inner)) {
            (1, Some(d), _) => d,
            (k, _, Some(d)) if k == n - 2 => d,
            _ => unit(sub(pts[i + 1], pts[i - 1])),
        };
        let l = len(sub(pts[i], pts[i - 1])).min(len(sub(pts[i + 1], pts[i])));
        mul(d, l * 2.0)
    };
    (0..n - 1)
        .map(|i| {
            let (a, b) = (pts[i], pts[i + 1]);
            let seg = len(sub(b, a));
            let ta = tangent(i);
            let tb = tangent(i + 1);
            // Tangentenlänge auf das Teilstück begrenzen
            let k = tension / 3.0;
            let ta = mul(unit(ta), (len(ta) * k).min(seg * 0.75));
            let tb = mul(unit(tb), (len(tb) * k).min(seg * 0.75));
            [a, add(a, ta), sub(b, tb), b]
        })
        .collect()
}

/// Wo die Suche endet: an einer festen Stelle oder irgendwo rund um ein Rechteck.
pub(super) enum Goal {
    /// irgendwo auf der Strecke (nah, fern) – Anlauf vor einem festen Ende
    Ray(P, P),
    /// irgendwo rund um das Rechteck, nur nicht vor den belegten Seiten
    Around(Rect, [bool; 4]),
}

/// Abstand von `p` zur Strecke a–b und der nächste Punkt darauf.
pub(super) fn seg_near(p: P, a: P, b: P) -> (f32, P) {
    let ab = sub(b, a);
    let l2 = (ab.0 * ab.0 + ab.1 * ab.1).max(1e-6);
    let t = (((p.0 - a.0) * ab.0 + (p.1 - a.1) * ab.1) / l2).clamp(0.0, 1.0);
    let q = add(a, mul(ab, t));
    (len(sub(p, q)), q)
}

/// Sucht einen Weg und gibt die abgekürzten Wegmarken zurück (erste = Startstelle).
pub(super) fn find_points(scene: &Scene, area: Rect, start: &[P], d0: Option<P>, d1: Option<P>, goal: Goal) -> Option<Vec<P>> {
    let mut f = Field::new(area, scene, 10.0);
    let open = |f: &mut Field, p: P| {
        if let Some((x, y)) = f.cell_of(p) {
            let i = f.idx(x, y);
            f.cost[i] = 0.0;
        }
    };
    let starts: Vec<(usize, usize, Option<usize>)> = start
        .iter()
        .filter_map(|&p| {
            let (x, y) = f.cell_of(p)?;
            // Startzellen innerhalb fremder Punkte bleiben gesperrt; feste Starts werden geöffnet
            if start.len() == 1 {
                let i = f.idx(x, y);
                f.cost[i] = 0.0;
            }
            let d = d0.and_then(|d| DIRS.iter().position(|&(dx, dy)| (dx as f32 - d.0.round()).abs() < 0.5 && (dy as f32 - d.1.round()).abs() < 0.5));
            Some((x, y, d))
        })
        .collect();
    let (target, around, ray) = match goal {
        Goal::Ray(near, far) => {
            // Trichter: rund um das Ende gesperrt außer auf der Anlaufgeraden – so bleibt Platz
            // für einen Bogen, statt im letzten Moment abzuknicken
            const FUNNEL: f32 = 34.0;
            let dir = unit(sub(far, near));
            let (cell, w, h) = (f.cell, f.w, f.h);
            for y in 0..h {
                for x in 0..w {
                    let c = f.center(x, y);
                    if len(sub(c, near)) < FUNNEL && seg_near(c, near, far).0 > cell * 0.6 {
                        let i = f.idx(x, y);
                        f.cost[i] = BLOCKED;
                    }
                }
            }
            let start_on = add(near, mul(dir, FUNNEL));
            open(&mut f, start_on);
            (start_on, None, Some((start_on, far)))
        }
        Goal::Around(r, b) => (r.center(), Some((r, grow(r, CLEAR + f.cell * 1.6), b)), None),
    };
    let gc = f.cell_of(target);
    let (cell, fx0, fy0) = (f.cell, f.x0, f.y0);
    // Ankunft am festen Ziel nur aus der passenden Richtung (gerade oder schräg), sonst Haken am Ende
    let arrive = d1.map(|d| (d.0.round() as i32, d.1.round() as i32));
    let goal_fn = |x: usize, y: usize, dir: usize| -> bool {
        match around {
            Some((to, r, busy)) => {
                let p = (fx0 + x as f32 * cell, fy0 + y as f32 * cell);
                if !r.contains(p.0, p.1) || busy[side_index(to, p)] {
                    return false;
                }
                // Ankunft zur Seite hin (nicht an ihr entlang) und freier Anlauf vor der Spitze
                let q = mid_port(to, attach(to, p, 4.0), 4.0, busy);
                let n = side_normal(to, q);
                let toward = dir == 8 || {
                    let d = DIRS[dir];
                    -(d.0 as f32 * n.0 + d.1 as f32 * n.1) > 0.0
                };
                toward && (1..=8).all(|k| {
                    let t = add(q, mul(n, 3.5 * k as f32));
                    !scene.rects.iter().any(|o| !same(*o, to) && o.contains(t.0, t.1))
                })
            }
            None => {
                let on = match ray {
                    Some((n, fa)) => seg_near((fx0 + x as f32 * cell, fy0 + y as f32 * cell), n, fa).0 <= cell * 0.55,
                    None => gc == Some((x, y)),
                };
                on && arrive.is_none_or(|a| dir == 8 || DIRS[dir] == a)
            }
        }
    };
    let targets: Vec<P> = match around {
        Some((to, r, busy)) => {
            let c = to.center();
            let mids = [(r.x, c.1), (r.right(), c.1), (c.0, r.y), (c.0, r.bottom())];
            let free: Vec<P> = (0..4).filter(|&k| !busy[k]).map(|k| mids[k]).collect();
            if free.is_empty() { vec![target] } else { free }
        }
        None => vec![target],
    };
    // Beziehungen dürfen länger suchen: der Weg zu einer freien Seite führt oft weit herum
    let effort = if around.is_some() { 10 } else { 3 };
    let cells = search(&f, &starts, &goal_fn, &targets, effort)?;
    let mut pts: Vec<P> = cells.iter().map(|&(x, y)| f.center(x, y)).collect();
    // Startzelle auf die genaue Startstelle setzen
    if let Some(first) = pts.first_mut() {
        let c = *first;
        if let Some(&p) = start.iter().min_by(|a, b| len(sub(**a, c)).total_cmp(&len(sub(**b, c)))) {
            *first = p;
        }
    }
    if let (Some((n, fa)), Some(last)) = (ray, pts.last_mut()) {
        *last = seg_near(*last, n, fa).1;
    }
    // feste Ankunftsrichtung: die Zelle davor bleibt, damit der Weg gerade ankommt
    if d1.is_some() && pts.len() > 2 {
        let last = pts.pop()?;
        let approach = pts.pop()?;
        pts.push(approach);
        let mut out = shortcut(&f, &pts);
        // die Zelle davor nur behalten, wenn der Weg sonst von der falschen Seite käme
        let prev = out.len().checked_sub(2).map(|i| out[i]);
        if let (Some(p), Some(d)) = (prev, d1) {
            let v = sub(last, p);
            if v.0 * d.0 + v.1 * d.1 > 0.3 * len(v) {
                out.pop();
            }
        }
        out.push(last);
        return Some(out);
    }
    Some(shortcut(&f, &pts))
}
