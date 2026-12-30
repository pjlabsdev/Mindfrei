//! Platz der Beschriftung einer Beziehung: Ohne eigene Wahl sucht sie sich ein freies Stück ihrer
//! Linie, das weder einen Punkt noch eine andere Beziehung verdeckt.

use super::*;
use mindfrei_core::look::ArrowLook;

/// Anteile der Länge, der Reihe nach: von der Mitte nach außen.
const SPOTS: [f32; 9] = [0.5, 0.41, 0.59, 0.32, 0.68, 0.24, 0.76, 0.16, 0.84];

impl Scene<'_> {
    /// Mitte der Beschriftung (Größe `size`) der Beziehung `i` auf ihrem Linienzug `pts`. Wurde sie
    /// verschoben, bleibt sie dort.
    pub(super) fn label_center(&self, i: usize, pts: &[Pos2], size: egui::Vec2) -> Pos2 {
        let at = self.map.arrows.get(i).map(|a| ArrowLook::of(a).label_at).unwrap_or(0.5);
        if at != ArrowLook::default().label_at {
            return polyline_at(pts, at);
        }
        let mid = polyline_at(pts, at);
        // alles, was in die Nähe der Linie reicht
        let around = Rect::from_points(pts).expand(size.x.max(size.y));
        let topics: Vec<Rect> = self.layout.placed.iter().map(|p| self.r(&p.rect)).filter(|r| r.intersects(around)).collect();
        let others: Vec<Vec<Pos2>> = (0..self.map.arrows.len())
            .filter(|&j| j != i)
            .filter_map(|j| Some(arrow_points(&self.arrow_path(j)?, &ArrowLook::of(&self.map.arrows[j]), self.z)))
            .filter(|o| Rect::from_points(o).intersects(around))
            .collect();
        free_spot(pts, size, &topics, &others, mid)
    }
}

/// Erste Stelle, an der die Beschriftung nichts verdeckt, sonst die mit dem wenigsten darunter.
/// Ein verdeckter Punkt wiegt doppelt so schwer wie eine Linie.
fn free_spot(pts: &[Pos2], size: egui::Vec2, topics: &[Rect], others: &[Vec<Pos2>], mid: Pos2) -> Pos2 {
    let mut best = (usize::MAX, mid);
    for t in SPOTS {
        let c = polyline_at(pts, t);
        let r = Rect::from_center_size(c, size);
        let covered = topics.iter().filter(|o| o.intersects(r)).count() * 2 + others.iter().filter(|o| o.windows(2).any(|w| crosses(r, w[0], w[1]))).count();
        if covered < best.0 {
            best = (covered, c);
        }
        if covered == 0 {
            break;
        }
    }
    best.1
}

/// Berührt die Strecke a–b das Rechteck?
fn crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    if !r.intersects(Rect::from_two_pos(a, b)) {
        return false;
    }
    if r.contains(a) || r.contains(b) {
        return true;
    }
    // die Ecken liegen nicht alle auf derselben Seite der Strecke
    let side = |p: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x) > 0.0;
    let first = side(r.left_top());
    [r.right_top(), r.left_bottom(), r.right_bottom()].into_iter().any(|p| side(p) != first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_keeps_clear_of_topics_and_lines() {
        let pts = [pos2(0.0, 0.0), pos2(400.0, 0.0)];
        let size = vec2(60.0, 18.0);
        let mid = pos2(200.0, 0.0);
        assert_eq!(free_spot(&pts, size, &[], &[], mid), mid);
        // ein Punkt auf der Mitte, eine Linie quer durch die nächste Stelle
        let topic = Rect::from_center_size(mid, vec2(40.0, 30.0));
        let line = vec![pos2(164.0, -40.0), pos2(164.0, 40.0)];
        let at = free_spot(&pts, size, &[topic], std::slice::from_ref(&line), mid);
        let r = Rect::from_center_size(at, size);
        assert!(!r.intersects(topic) && !crosses(r, line[0], line[1]), "{at:?}");
    }
}
