//! Rahmenlinien aus Word: Vorlage der Tabelle, Angaben der Tabelle, Angaben der Zelle.

use super::tables::Reach;
use super::*;
use crate::table::{Line, LineKind, Sides};

/// `w:top`, `w:insideH` … als Linie.
fn line(e: &El) -> Option<Line> {
    let kind = match e.attr("val")? {
        "nil" | "none" => return Some(Line::none()),
        "dotted" => LineKind::Dotted,
        "dashed" | "dashSmallGap" | "dotDash" | "dotDotDash" => LineKind::Dashed,
        v if v.starts_with("double") || v.starts_with("triple") || v.starts_with("thinThick") || v.starts_with("thickThin") => LineKind::Double,
        _ => LineKind::Solid,
    };
    let eighths = e.attr("sz").and_then(|v| v.parse::<f32>().ok()).unwrap_or(4.0);
    let color = e.attr("color").filter(|c| c.len() == 6 && c.bytes().all(|b| b.is_ascii_hexdigit())).unwrap_or("000000");
    Some(Line::new(kind, eighths / 8.0, &format!("#{color}")))
}

/// Seiten einer Zelle aus einer Liste von Linien. `ends`: ob die Zelle oben, unten, links, rechts am Rand dessen liegt,
/// wofür die Liste gilt; sonst zählen die inneren Linien.
fn sides(b: &El, ends: [bool; 4]) -> Sides {
    let names = [["top", "top"], ["bottom", "bottom"], ["left", "start"], ["right", "end"]];
    std::array::from_fn(|k| {
        let inner = if k < 2 { ["insideH"; 2] } else { ["insideV"; 2] };
        (if ends[k] { names[k] } else { inner }).iter().find_map(|n| b.child(n)).and_then(line)
    })
}

fn over(under: &mut Sides, top: Sides) {
    for (u, t) in under.iter_mut().zip(top) {
        *u = t.or(u.take());
    }
}

/// Was Vorlage und Tabelle einer Zelle geben. `ends`: ob sie oben, unten, links, rechts am Rand der Tabelle liegt.
pub(super) fn given(layers: &[(&El, Reach)], table: Option<&El>, ends: [bool; 4]) -> Sides {
    let mut out = Sides::default();
    for (e, reach) in layers {
        let whole = e.child("tblPr").and_then(|p| p.child("tblBorders")).filter(|_| *reach == Reach::All);
        if let Some(b) = whole.or_else(|| e.child("tcPr")?.child("tcBorders")) {
            let ends = match reach {
                Reach::All => ends,
                Reach::Row => [true, true, ends[2], ends[3]],
                Reach::Col => [ends[0], ends[1], true, true],
            };
            over(&mut out, sides(b, ends));
        }
    }
    if let Some(b) = table.and_then(|p| p.child("tblBorders")) {
        over(&mut out, sides(b, ends));
    }
    out
}

/// Was der Zelle selbst gegeben wurde.
pub(super) fn own(pr: Option<&El>) -> Option<Sides> {
    Some(sides(pr?.child("tcBorders")?, [true; 4]))
}
