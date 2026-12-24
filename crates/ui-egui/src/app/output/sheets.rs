//! Fertige Blätter: einzeln herausschneiden, auswählen und zu mehreren auf ein Blatt setzen.

use super::*;
use crate::export::{sheet_grid, SheetPick};
use crate::page::{Sheets, MM_TO_PT};

/// Rand des Blatts und halber Abstand der Seiten, wenn mehrere darauf stehen (mm)
const EDGE_MM: f32 = 5.0;
const GAP_MM: f32 = 2.0;

/// So viele Bytes SVG dürfen die einzelnen Blätter einer Ausgabe zusammen haben. Jedes enthält die
/// ganze Zeichnung: Darüber liefe der Speicher voll, oder es dauerte Stunden.
const MOST: u64 = 2 << 30;

/// Ein Blatt aus einer Zeichnung, die über mehrere reicht, oder ein Bild. Ausgeschnitten wird erst,
/// wenn es gebraucht wird: Fertig enthält jedes Blatt die ganze Zeichnung, bei Hunderten Blättern
/// wäre der Speicher voll.
#[derive(Clone)]
pub(crate) struct Cut {
    whole: std::sync::Arc<str>,
    sheets: Option<Sheets>,
    /// Spalte und Zeile unter mehreren Blättern
    at: Option<(u32, u32)>,
}

impl Cut {
    /// Das Blatt als eigenes SVG (nur der sichtbare Ausschnitt wechselt).
    pub(crate) fn svg(&self) -> String {
        let (Some(sh), Some((c, r)), Some(end)) = (self.sheets, self.at, self.whole.find('>')) else { return self.whole.to_string() };
        let (pw, ph) = sh.page;
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{pw:.2}\" height=\"{ph:.2}\" viewBox=\"{:.2} {:.2} {pw:.2} {ph:.2}\"><svg width=\"{:.2}\" height=\"{:.2}\"{}</svg>",
            c as f32 * pw,
            r as f32 * ph,
            sh.cols as f32 * pw,
            sh.rows as f32 * ph,
            &self.whole[end..]
        )
    }

    /// Größe in Einheiten des SVG; `None`, wenn sie nicht im Kopf steht.
    pub(crate) fn size(&self) -> Option<(f32, f32)> {
        if let (Some(sh), Some(_)) = (self.sheets, self.at) {
            return Some(sh.page);
        }
        let num = |k: &str| self.whole.split(k).nth(1)?.split('"').next()?.parse::<f32>().ok().filter(|v| *v > 0.0);
        Some((num("width=\"")?, num("height=\"")?))
    }

    /// Halten beide denselben Text, statt jeder eine Kopie?
    #[cfg(test)]
    pub(crate) fn shares(&self, other: &Cut) -> bool {
        std::sync::Arc::ptr_eq(&self.whole, &other.whole)
    }

    fn drawn(&self) -> Drawn {
        (self.svg(), self.sheets.map(|sh| if self.at.is_some() { Sheets { cols: 1, rows: 1, ..sh } } else { sh }))
    }
}

/// Die einzelnen Blätter einer Zeichnung, zeilenweise; ein Bild bleibt ganz.
pub(crate) fn cuts((svg, sheets): Drawn) -> impl Iterator<Item = Cut> {
    let whole: std::sync::Arc<str> = svg.into();
    let n = sheets.map_or(1, |sh| sh.count().max(1));
    (0..n).map(move |i| Cut { whole: whole.clone(), sheets, at: sheets.filter(|_| n > 1).map(|sh| (i % sh.cols, i / sh.cols)) })
}

/// Einzelne Blätter für eine Ausgabe, wenn es nicht zu viele auf einmal sind.
pub(super) fn affordable(list: Vec<Cut>) -> Result<Vec<Cut>, String> {
    let bytes: u64 = list.iter().map(|c| c.whole.len() as u64).sum();
    if list.len() > 1 && bytes > MOST {
        return Err(crate::i18n::trf("Das wären {} Blätter, zu viele auf einmal. Bitte weniger auswählen oder „Auf eine Seite einpassen“ nehmen.", &[&list.len()]));
    }
    Ok(list)
}

/// Nur die gewählten Blätter, auf Wunsch mehrere auf einem.
pub(super) fn arrange(all: Vec<Drawn>, pick: &SheetPick, per_sheet: u8) -> Result<Vec<Drawn>, String> {
    if *pick == SheetPick::All && per_sheet <= 1 {
        return Ok(all);
    }
    let list: Vec<Cut> = all.into_iter().flat_map(cuts).zip(1u32..).filter(|(_, n)| pick.has(*n)).map(|(c, _)| c).collect();
    if list.is_empty() {
        return Err(crate::i18n::tr("Diese Blätter gibt es nicht").into());
    }
    let list = affordable(list)?;
    if per_sheet <= 1 {
        return Ok(list.iter().map(Cut::drawn).collect());
    }
    Ok(list.chunks(per_sheet.into()).filter_map(|c| together(&c.iter().map(Cut::drawn).collect::<Vec<_>>(), per_sheet)).collect())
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
