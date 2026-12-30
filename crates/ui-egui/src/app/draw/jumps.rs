//! Liniensprung: Eine Beziehung geht mit einem kleinen Bogen oder einer Lücke über eine andere
//! hinweg, die sie kreuzt.

use super::*;
use mindfrei_core::look::Jump;

/// Die Stücke des Linienzugs `pts` mit Sprüngen (Halbmesser `r`) über die Linienzüge `others`.
pub(super) fn hop(pts: &[Pos2], others: &[Vec<Pos2>], r: f32, kind: Jump) -> Vec<Vec<Pos2>> {
    // Länge bis zu jedem Punkt
    let mut run = vec![0.0];
    for w in pts.windows(2) {
        run.push(run[run.len() - 1] + w[0].distance(w[1]));
    }
    let total = run[run.len() - 1];
    let mut at: Vec<f32> = pts.windows(2).enumerate().flat_map(|(k, w)| others.iter().flat_map(|o| o.windows(2)).filter_map(|v| cross(w[0], w[1], v[0], v[1])).map(|t| run[k] + t * w[0].distance(w[1])).collect::<Vec<_>>()).collect();
    at.sort_by(f32::total_cmp);
    // nicht an den Enden (Pfeilspitzen), und zwei dicht beieinander sind ein Sprung
    let mut spans: Vec<(f32, f32)> = Vec::new();
    for s in at.into_iter().filter(|&s| s > 2.0 * r && s < total - 2.0 * r) {
        match spans.last_mut() {
            Some(last) if s - r <= last.1 + r => last.1 = s + r,
            _ => spans.push((s - r, s + r)),
        }
    }
    if spans.is_empty() || kind == Jump::None {
        return vec![pts.to_vec()];
    }
    let point = |s: f32| {
        let k = run.partition_point(|&x| x < s).clamp(1, pts.len() - 1);
        let len = run[k] - run[k - 1];
        pts[k - 1] + (pts[k] - pts[k - 1]) * if len > 0.0 { (s - run[k - 1]) / len } else { 0.0 }
    };
    let between = |a: f32, b: f32| pts.iter().zip(&run).filter(move |(_, &s)| s > a && s < b).map(|(p, _)| *p);
    let mut pieces = Vec::new();
    let mut line = vec![pts[0]];
    let mut done = 0.0;
    for (a, b) in spans {
        line.extend(between(done, a));
        let (p, q) = (point(a), point(b));
        line.push(p);
        if kind == Jump::Gap {
            pieces.push(std::mem::replace(&mut line, vec![q]));
        } else {
            // Halbkreis über die Kreuzung, nach oben bzw. bei senkrechten Linien nach links
            let (c, d) = (p + (q - p) * 0.5, (q - p) * 0.5);
            let mut n = vec2(-d.y, d.x);
            if n.y > 0.0 || (n.y == 0.0 && n.x > 0.0) {
                n = -n;
            }
            line.extend((1..8).map(|k| {
                let (sin, cos) = (std::f32::consts::PI * k as f32 / 8.0).sin_cos();
                c - d * cos + n * sin
            }));
            line.push(q);
        }
        done = b;
    }
    line.extend(between(done, f32::INFINITY));
    pieces.push(line);
    pieces
}

/// Anteil auf a–b, an dem sich die Strecken a–b und c–d schneiden.
fn cross(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> Option<f32> {
    let (u, v, w) = (b - a, d - c, c - a);
    let den = u.x * v.y - u.y * v.x;
    if den.abs() < 1e-6 {
        return None;
    }
    let (t, s) = ((w.x * v.y - w.y * v.x) / den, (w.x * u.y - w.y * u.x) / den);
    ((0.0..1.0).contains(&t) && (0.0..1.0).contains(&s)).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_hops_over_a_crossing() {
        let line = [pos2(0.0, 0.0), pos2(100.0, 0.0)];
        let other = vec![vec![pos2(50.0, -30.0), pos2(50.0, 30.0)]];
        let arc = hop(&line, &other, 6.0, Jump::Arc);
        assert_eq!(arc.len(), 1);
        assert!(arc[0].iter().any(|p| (p.y + 6.0).abs() < 0.01), "{arc:?}");
        let gap = hop(&line, &other, 6.0, Jump::Gap);
        assert_eq!((gap.len(), gap[0].last(), gap[1].first()), (2, Some(&pos2(44.0, 0.0)), Some(&pos2(56.0, 0.0))));
        assert_eq!(hop(&line, &other, 6.0, Jump::None), vec![line.to_vec()]);
        assert_eq!(hop(&line, &[], 6.0, Jump::Arc), vec![line.to_vec()]);
    }
}
