//! Zellen kopieren und einfügen. Neben dem Text geht die Tabelle als HTML hinaus, damit andere Programme ihr Aussehen
//! zeigen; in Mindfrei selbst kommt das Format unverändert mit.

use super::*;
use cells::split_cells;
use mindfrei_core::table::Merge;

thread_local! {
    /// zuletzt kopierte Zellen und ihr Text, an dem sie beim Einfügen zu erkennen sind; gilt für alle Fenster
    static OWN: std::cell::RefCell<Option<(String, Table)>> = const { std::cell::RefCell::new(None) };
}

/// Windows macht aus Zeilenumbrüchen zwei Zeichen, manche Programme hängen einen an.
fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.replace('\r', "").trim_end_matches('\n').to_string();
    plain(a) == plain(b)
}

/// Gehört die Tabelle zu diesem Text? In mehrzeiligen Zellen weichen nur Zwischenräume und Anführungszeichen ab.
fn belongs(t: &Table, text: &str) -> bool {
    let letters = |s: &str| s.chars().filter(|c| !c.is_whitespace() && *c != '"').collect::<String>();
    t.cells.iter().flatten().map(|c| letters(c)).collect::<String>() == letters(text)
}

impl Mindfrei {
    /// Markierte Zellen in die Zwischenablage; `false`: Es sind keine.
    pub(super) fn copy_cells(&mut self) -> bool {
        let (Some((id, a)), Some(text)) = (self.cell_range(), self.cells_text()) else { return false };
        let Some(t) = self.table_of(id) else { return false };
        let a = Merge { row: a.0, col: a.1, rows: a.2 + 1 - a.0, cols: a.3 + 1 - a.1 };
        // eine einzelne Zelle ist anderswo Text, keine Tabelle
        let html = (a.rows * a.cols > 1).then(|| t.html_of(a));
        OWN.set(Some((text.clone(), t.part(a))));
        self.s.clipboard = None;
        self.put_out(&text, html.as_deref());
        true
    }

    /// Zellen ab der linken oberen markierten einfügen; die Tabelle wächst bei Bedarf. `plain`: ohne Format.
    pub(in crate::app) fn paste_cells(&mut self, text: &str, plain: bool) {
        let Some((id, a)) = self.cell_range() else { return };
        let own = OWN.with_borrow(|o| o.as_ref().filter(|o| same(&o.0, text)).map(|o| o.1.clone()));
        let from = match own {
            Some(t) => Some(t),
            None => self.foreign_html().and_then(|h| mindfrei_core::engine::html_table(&h)).filter(|t| belongs(t, text)),
        };
        let mut p = json!({"id": id, "row": a.0, "col": a.1});
        let cells = match from.filter(|_| !plain) {
            Some(t) => {
                p["format"] = json!(t.fmt.encode());
                t.cells
            }
            None => split_cells(text),
        };
        let size = (cells.len(), cells.iter().map(Vec::len).max().unwrap_or(0));
        p["cells"] = json!(cells);
        if size.1 > 0 && self.exec("table.paste", p).is_some() && size != (1, 1) {
            self.select_cells(id, (a.0, a.1), (a.0 + size.0 - 1, a.1 + size.1 - 1));
        }
    }
}
