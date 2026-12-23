//! Seiten für den Drucker vorbereiten: jede hochkant auf ein Blatt derselben Größe.

use super::Fit;
use crate::page::{Paper, MM_TO_PT, PAPERS};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};

/// So viel darf eine Seite vom Papier abweichen und gilt noch als dieselbe Größe (Punkte).
const SAME: f32 = 2.0;
/// Rand, wenn eine Seite verkleinert wird: Den äußersten Streifen bedruckt kaum ein Drucker (mm).
const EDGE_MM: f32 = 5.0;

/// Papier im Drucker, hochkant.
#[derive(Clone, Debug, PartialEq)]
pub struct Media {
    /// Kennung aus `PAPERS`; `None` = eigenes Maß
    pub id: Option<&'static str>,
    pub w_mm: f32,
    pub h_mm: f32,
}

impl Media {
    fn of(p: &'static Paper) -> Media {
        Media { id: Some(p.id), w_mm: p.w, h_mm: p.h }
    }
}

/// Papier mit dieser Größe in Punkten, egal wie herum.
fn known(w: f32, h: f32) -> Option<&'static Paper> {
    let (s, l) = (w.min(h), w.max(h));
    PAPERS.iter().find(|p| (p.w * MM_TO_PT - s).abs() < SAME && (p.h * MM_TO_PT - l).abs() < SAME)
}

/// Legt alle Seiten auf Blätter des Papiers `paper`. Ohne Angabe gilt das Papier der ersten Seite;
/// ist sie kein übliches Format (Map ohne Blatt), kommt sie auf A4. `fit` sagt, ob
/// Seiten anderer Größe verkleinert oder vergrößert werden.
pub fn prepare(pdf: &[u8], paper: Option<&str>, fit: Fit) -> Result<(Vec<u8>, Media), String> {
    let bad = |e: lopdf::Error| format!("PDF nicht lesbar: {e}");
    let mut doc = Document::load_mem(pdf).map_err(bad)?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let boxes = pages.iter().map(|&p| media_box(&doc, p).ok_or_else(|| "PDF-Seite ohne Größe".to_string())).collect::<Result<Vec<_>, _>>()?;
    let first = boxes.first().ok_or("nichts zu drucken")?;
    let media = match paper.and_then(|id| PAPERS.iter().find(|p| p.id == id)).or_else(|| known(first[2], first[3])) {
        Some(p) => Media::of(p),
        None => Media::of(PAPERS.iter().find(|p| p.id == "A4").ok_or("A4 fehlt")?),
    };
    let (w, h) = (media.w_mm * MM_TO_PT, media.h_mm * MM_TO_PT);
    for (&page, &b) in pages.iter().zip(&boxes) {
        let m = placement(b, (w, h), fit);
        let before = doc.add_object(Stream::new(dictionary! {}, format!("q {} {} {} {} {} {} cm\n", m[0], m[1], m[2], m[3], m[4], m[5]).into_bytes()));
        let after = doc.add_object(Stream::new(dictionary! {}, b"\nQ".to_vec()));
        let mut contents: Vec<Object> = vec![before.into()];
        contents.extend(doc.get_page_contents(page).into_iter().map(Object::from));
        contents.push(after.into());
        let dict = doc.get_object_mut(page).and_then(Object::as_dict_mut).map_err(bad)?;
        dict.set("Contents", contents);
        dict.set("MediaBox", vec![Object::Real(0.0), Object::Real(0.0), Object::Real(w.into()), Object::Real(h.into())]);
        for key in ["CropBox", "TrimBox", "BleedBox", "ArtBox", "Rotate", "Annots"] {
            dict.remove(key.as_bytes());
        }
    }
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|e| e.to_string())?;
    Ok((out, media))
}

/// Abbildung einer Seite `[x, y, Breite, Höhe]` auf ein hochkant liegendes Blatt, mittig; quer
/// liegende Seiten werden um 90° gegen den Uhrzeigersinn gedreht.
pub(super) fn placement([x, y, pw, ph]: [f32; 4], (w, h): (f32, f32), fit: Fit) -> [f32; 6] {
    let turned = pw > ph;
    let (sw, sh) = if turned { (ph, pw) } else { (pw, ph) };
    let same = (sw - w).abs() < SAME && (sh - h).abs() < SAME;
    let edge = EDGE_MM * MM_TO_PT;
    let fits = sw <= w + SAME && sh <= h + SAME;
    let s = if same || fit == Fit::Actual || (fits && fit == Fit::Shrink) { 1.0 } else { ((w - 2.0 * edge) / sw).min((h - 2.0 * edge) / sh) };
    let (dx, dy) = ((w - s * sw) / 2.0, (h - s * sh) / 2.0);
    if turned {
        // (x, y) → (-y, x), danach um die Höhe der Seite nach rechts
        [0.0, s, -s, 0.0, dx + s * (ph + y), dy - s * x]
    } else {
        [s, 0.0, 0.0, s, dx - s * x, dy - s * y]
    }
}

/// `[x, y, Breite, Höhe]` der Seite; die Angabe kann von einem übergeordneten Knoten stammen.
fn media_box(doc: &Document, page: ObjectId) -> Option<[f32; 4]> {
    let mut id = page;
    for _ in 0..32 {
        let dict = doc.get_dictionary(id).ok()?;
        if let Ok(b) = dict.get(b"MediaBox") {
            let b = doc.dereference(b).ok()?.1.as_array().ok()?;
            let v: Vec<f32> = b.iter().filter_map(|n| n.as_float().ok()).collect();
            let [x0, y0, x1, y1] = v.try_into().ok()?;
            let r = [x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()];
            return (r[2] > 0.0 && r[3] > 0.0).then_some(r);
        }
        id = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}
