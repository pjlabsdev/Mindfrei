//! Linienführung der Verknüpfungen: vom Balken des Vorgängers zum Nachfolger, ohne durch einen Namen
//! neben den Balken zu laufen.

use super::*;

/// Mindestabstand einer Linie zu einem Namen
const CLEAR: f32 = 4.0;
/// Zwischen zwei Zeilen ist frei: Abstand dieser Bahn von der Mitte der Zeile des Vorgängers …
const LANE_OUT: f32 = 13.0;
/// … und des Nachfolgers, dort mit Platz für die Pfeilspitze
const LANE_IN: f32 = 15.0;

/// Linienzug vom Vorgänger `a` zum Nachfolger `b`, mit der Pfeilspitze am letzten Punkt. `own` ist der
/// Name neben `a`, `labels` sind alle Namen.
pub(super) fn path<'a>(a: Rect, b: Rect, own: Option<&Rect>, labels: impl Iterator<Item = &'a Rect>) -> Vec<Pos2> {
    let (ay, by) = (a.center().y, b.center().y);
    // Richtung zum Nachfolger: 1 nach unten, -1 nach oben
    let dir = if by >= ay { 1.0 } else { -1.0 };
    let into = b.left() + (b.width() / 2.0).min(7.0);
    // Nachfolger liegt rechts: von oben (oder unten) hinein, sonst außen herum von links
    let above = into >= a.right() + 2.0;
    let want = if above { into } else { b.left() - 10.0 };
    // nur Namen in den Zeilen zwischen beiden liegen dem senkrechten Stück im Weg
    let between = labels.filter(|l| (l.center().y - ay) * dir > ROW_H / 2.0 && (by - l.center().y) * dir > ROW_H / 2.0);
    let col = free_column(want, between.map(|l| (l.left() - CLEAR, l.right() + CLEAR)).collect());
    // trifft die freie Stelle den Balken auch, geht es dort gerade hinein
    let want = if above && col > b.left() + 4.0 && col < b.right() - 4.0 { col } else { want };
    let room = own.map_or(f32::INFINITY, |l| l.left() - CLEAR);
    let (lane_out, lane_in) = (ay + dir * LANE_OUT, by - dir * LANE_IN);
    let mut pts = Vec::with_capacity(8);
    if above && col > a.right() && col <= room {
        // vor dem eigenen Namen ist Platz: waagrecht hinaus und gleich abbiegen
        pts.extend([pos2(a.right(), ay), pos2(col, ay)]);
    } else {
        let side = a.right() + 7.0;
        if !above && side <= room {
            pts.extend([pos2(a.right(), ay), pos2(side, ay), pos2(side, lane_out)]);
        } else {
            // unter dem Balken hervor und zwischen den Zeilen am Namen vorbei
            let x = a.right() - (a.width() / 2.0).min(7.0);
            pts.extend([pos2(x, ay + dir * (a.height() / 2.0 - 2.0)), pos2(x, lane_out)]);
        }
        pts.push(pos2(col, lane_out));
    }
    if col != want {
        pts.extend([pos2(col, lane_in), pos2(want, lane_in)]);
    }
    if above {
        pts.push(pos2(want, by - dir * b.height() / 2.0));
    } else {
        pts.extend([pos2(want, by), pos2(b.left(), by)]);
    }
    pts
}

/// Nächste Stelle zu `want`, die in keinem der Bereiche liegt.
fn free_column(want: f32, mut taken: Vec<(f32, f32)>) -> f32 {
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut block: Option<(f32, f32)> = None;
    for (l, r) in taken {
        match &mut block {
            Some(b) if l <= b.1 => b.1 = b.1.max(r),
            // Bereiche ab hier liegen weiter rechts
            Some(b) if want < b.1 => break,
            _ => block = Some((l, r)),
        }
    }
    match block {
        Some((l, r)) if l < want && want < r => if want - l <= r - want { l } else { r },
        _ => want,
    }
}
