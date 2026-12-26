//! Getönte Flächen der Anordnung: Kacheln, Tabellenzellen und Ringabschnitte.

use super::*;
use crate::layout::{Panel, Tone};

/// Luft zwischen zwei Ringabschnitten
const RING_GAP: f32 = 3.0;

/// Umriss eines Ringabschnitts um (0, 0), an allen Seiten um `inset` eingerückt.
pub(crate) fn ring_outline([r0, r1, a0, a1]: [f32; 4], inset: f32) -> Vec<(f32, f32)> {
    let (r0, r1) = (if r0 > 0.0 { r0 + inset } else { 0.0 }, r1 - inset);
    let full = a1 - a0 > std::f32::consts::TAU - 1e-3;
    let arc = |r: f32| {
        let cut = if full && r0 <= 0.0 { 0.0 } else { (inset / r.max(1.0)).min((a1 - a0) / 2.0) };
        let n = (((a1 - a0) * 16.0).ceil() as usize).clamp(3, 96);
        (0..=n).map(move |k| a0 + cut + (a1 - a0 - 2.0 * cut) * k as f32 / n as f32).map(move |a| (r * a.cos(), r * a.sin()))
    };
    if r1 <= r0 {
        return Vec::new();
    }
    let mut pts: Vec<(f32, f32)> = arc(r1).collect();
    if r0 > 0.0 {
        let inner: Vec<_> = arc(r0).collect();
        pts.extend(inner.into_iter().rev());
    } else if full {
        pts.pop();
    } else {
        pts.push((0.0, 0.0));
    }
    pts
}

impl Scene<'_> {
    fn panel_color(&self, p: &Panel) -> Color32 {
        let root = p.id == self.layout.root;
        let col = if root { self.theme.root_fill } else { self.line_color(p.id) };
        let col = if col.a() == 0 { self.theme.muted } else { col.to_opaque() };
        let share = match p.tone {
            Tone::Strong => 0.24,
            Tone::Soft if root => 0.07,
            Tone::Soft => 0.12,
            Tone::Faint => 0.055,
        };
        mix(self.theme.background, col, if self.theme.dark { share * 1.4 } else { share })
    }

    pub(super) fn panels(&self, pen: &mut dyn Pen) {
        for p in self.layout.panels.iter().filter(|p| self.show.part.has(p.id)) {
            let r = self.r(&p.rect);
            if self.clip.is_some_and(|c| !c.intersects(r)) {
                continue;
            }
            pen.fade(self.show.seen(p.id));
            let fill = self.panel_color(p);
            match p.ring {
                Some(ring) => {
                    let pts: Vec<Pos2> = ring_outline(ring, RING_GAP / 2.0).into_iter().map(|(x, y)| r.center() + vec2(x, y) * self.z).collect();
                    if pts.len() > 2 {
                        pen.fill_shape(&pts, fill);
                    }
                }
                None => pen.rect(r, if self.layout.kind == LayoutKind::Grid { 12.0 } else { 6.0 } * self.z, fill, None),
            }
        }
    }
}
