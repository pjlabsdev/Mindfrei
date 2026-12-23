//! Fertige Blätter: einzeln herausschneiden, auswählen und zu mehreren auf ein Blatt setzen.

use super::*;
use crate::export::{sheet_grid, SheetPick};
use crate::page::{Sheets, MM_TO_PT};

/// Rand des Blatts und halber Abstand der Seiten, wenn mehrere darauf stehen (mm)
const EDGE_MM: f32 = 5.0;
const GAP_MM: f32 = 2.0;

/// Ein SVG über mehrere Blätter in eines je Blatt teilen (nur der sichtbare Ausschnitt wechselt).
pub(crate) fn split(svg: String, sheets: Option<Sheets>) -> Vec<Drawn> {
    let Some(sh) = sheets else { return vec![(svg, None)] };
    let Some(end) = svg.find('>').filter(|_| sh.count() > 1) else { return vec![(svg, sheets)] };
    let (pw, ph) = sh.page;
    let mut out = Vec::new();
    for r in 0..sh.rows {
        for c in 0..sh.cols {
            let one = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw:.2}\" height=\"{ph:.2}\" viewBox=\"{:.2} {:.2} {pw:.2} {ph:.2}\"><svg width=\"{:.2}\" height=\"{:.2}\"{}</svg>",
                c as f32 * pw,
                r as f32 * ph,
                sh.cols as f32 * pw,
                sh.rows as f32 * ph,
                &svg[end..]
            );
            out.push((one, Some(Sheets { cols: 1, rows: 1, ..sh })));
        }
    }
    out
}

/// Nur die gewählten Blätter, auf Wunsch mehrere auf einem.
pub(super) fn arrange(all: Vec<Drawn>, pick: &SheetPick, per_sheet: u8) -> Result<Vec<Drawn>, String> {
    if *pick == SheetPick::All && per_sheet <= 1 {
        return Ok(all);
    }
    let list: Vec<Drawn> = all.into_iter().flat_map(|(s, sh)| split(s, sh)).zip(1u32..).filter(|(_, n)| pick.has(*n)).map(|(d, _)| d).collect();
    if list.is_empty() {
        return Err(crate::i18n::tr("Diese Blätter gibt es nicht").into());
    }
    if per_sheet <= 1 {
        return Ok(list);
    }
    Ok(list.chunks(per_sheet.into()).filter_map(|c| together(c, per_sheet)).collect())
}

/// Bis zu `n` Seiten verkleinert auf einem Blatt in der Größe der ersten.
fn together(pages: &[Drawn], n: u8) -> Option<Drawn> {
    let first = pages.first()?.1?;
    let ((w, h), cols, rows) = sheet_grid(first.page, n);
    let (edge, gap) = (EDGE_MM * MM_TO_PT, GAP_MM * MM_TO_PT);
    let cell = ((w - 2.0 * edge) / cols as f32, (h - 2.0 * edge) / rows as f32);
    let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w:.2}\" height=\"{h:.2}\" viewBox=\"0 0 {w:.2} {h:.2}\">\n<rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/>\n");
    for (i, (svg, sheets)) in pages.iter().enumerate() {
        let (pw, ph) = sheets.as_ref()?.page;
        let z = ((cell.0 - 2.0 * gap).max(1.0) / pw).min((cell.1 - 2.0 * gap).max(1.0) / ph);
        let (col, row) = (i as u32 % cols, i as u32 / cols);
        let x = edge + (col as f32 + 0.5) * cell.0 - pw * z / 2.0;
        let y = edge + (row as f32 + 0.5) * cell.1 - ph * z / 2.0;
        // Ausschnitte heißen auf jeder Seite gleich: je Seite eigene Namen
        let own = svg.replace("<clipPath id=\"", &format!("<clipPath id=\"s{i}")).replace("clip-path=\"url(#", &format!("clip-path=\"url(#s{i}"));
        out.push_str(&format!("<g transform=\"translate({x:.3} {y:.3}) scale({z:.5})\">{own}</g>\n"));
    }
    out.push_str("</svg>\n");
    Some((out, Some(Sheets { page: (w, h), cols: 1, rows: 1, scale: first.scale, origin: (0.0, 0.0) })))
}
