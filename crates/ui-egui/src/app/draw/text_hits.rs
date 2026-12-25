//! Wo die Textzeilen der Punkte im letzten Bild standen: Ein Doppelklick findet damit das Wort unter
//! dem Zeiger.

use super::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Eine gezeichnete Zeile.
#[derive(Clone)]
struct Line {
    at: Rect,
    id: NodeId,
    lines: Rc<Vec<String>>,
    i: usize,
}

thread_local! {
    static LINES: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn clear() {
    LINES.with(|l| l.borrow_mut().clear());
}

pub(super) fn add(at: Rect, id: NodeId, lines: &Rc<Vec<String>>, i: usize) {
    LINES.with(|l| l.borrow_mut().push(Line { at, id, lines: lines.clone(), i }));
}

pub(super) fn shift(by: egui::emath::TSTransform) {
    LINES.with(|l| l.borrow_mut().iter_mut().for_each(|l| l.at = by * l.at));
}

/// Fläche aller Textzeilen des Punkts, damit das Eingabefeld den Text dort lässt, wo er steht.
pub fn place(id: NodeId) -> Option<Rect> {
    LINES.with(|l| l.borrow().iter().filter(|l| l.id == id).map(|l| l.at).reduce(|a, b| a.union(b))).filter(|r| r.width() > 0.0)
}

/// Zeichen im `text` des Punkts unter dem Zeiger. `within` sagt, welches Zeichen einer Zeile bei
/// einem Anteil (0 bis 1) ihrer Breite steht.
pub fn char_at(pos: Pos2, id: NodeId, text: &str, within: impl Fn(&str, f32) -> usize) -> Option<usize> {
    let line = LINES.with(|l| l.borrow().iter().find(|l| l.id == id && l.at.contains(pos)).cloned())?;
    // die Zeilen stehen der Reihe nach im Text, am Umbruch fehlt der Leerraum, vor der ersten kann
    // die Nummer des Punkts stehen
    let mut from = 0;
    for (i, l) in line.lines.iter().enumerate().take(line.i + 1) {
        let l = l.trim();
        let (skip, start) = match text[from..].find(l) {
            Some(p) => (0, from + p),
            None if i == 0 => {
                let own = l.char_indices().map(|(p, _)| p).find(|&p| text.starts_with(&l[p..]))?;
                (l[..own].chars().count(), 0)
            }
            None => return None,
        };
        if i == line.i {
            let n = within(&line.lines[i], (pos.x - line.at.left()) / line.at.width().max(1.0));
            return Some(text[..start].chars().count() + n.checked_sub(skip)?);
        }
        from = start + l.len() - if skip > 0 { l.char_indices().nth(skip).map_or(0, |c| c.0) } else { 0 };
    }
    None
}
