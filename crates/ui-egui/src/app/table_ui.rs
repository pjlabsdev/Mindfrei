//! Tabellen direkt auf der Arbeitsfläche bearbeiten wie in Word: in Zellen schreiben, Zellen,
//! Zeilen und Spalten markieren, Rahmen ziehen, dazu Menü, Dialoge und Kontext-Register.
//!
//! Beim Schreiben steht der Text gleich in der Map (damit sich die Tabelle mitbewegt); in den
//! Verlauf kommt er erst mit [`Mindfrei::flush_cell`] als ein Schritt `table.cell`.

use super::*;
use draw::TableHit;
use mindfrei_core::table::{fmt_of, LineKind, Look, Table};
use serde_json::Value as Json;

mod align_tile;
mod canvas;
pub(in crate::app) mod cells;
mod dialogs;
mod dialogs_text;
mod clip;
mod draw_tool;
mod editor;
mod insert_menu;
mod keys;
mod menu;
mod ribbon_design;
mod ribbon_layout;
#[cfg(test)]
mod tests;
pub(in crate::app) use dialogs::TableDlg;
pub(in crate::app) use insert_menu::table_menu;
pub(in crate::app) use ribbon_design::{
    border_icon, borders_button, line_box, pen_color_button, shading_button, tab_table_design, table_styles_button, width_box,
};
pub(in crate::app) use ribbon_layout::{cell_size_button, tab_table_layout, table_delete_button, table_fit_button, table_select_button};

/// Bereich in einer Tabelle: oben, links, unten, rechts (einschließlich).
pub(in crate::app) type Area = (usize, usize, usize, usize);

/// Einfügemarke oder Markierung in einer Tabelle.
pub(in crate::app) struct Cursor {
    pub id: NodeId,
    pub anchor: (usize, usize),
    pub head: (usize, usize),
    /// gesetzt, solange die Einfügemarke in der Zelle `anchor` steht
    pub edit: Option<CellEdit>,
}

/// Wohin der Tastaturfokus beim nächsten Zeichnen des Eingabefelds soll.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::app) enum Caret {
    Keep,
    Start,
    End,
    All,
    /// von der gedrückten bis zur jetzigen Zeigerstelle markieren
    Points(Pos2, Pos2),
}

pub(in crate::app) struct CellEdit {
    pub text: String,
    /// Text, der im Verlauf steht
    pub original: String,
    pub caret: Caret,
    /// Lage der Einfügemarke im letzten Bild
    pub at: CaretAt,
}

/// Wo die Einfügemarke steht (für Pfeiltasten am Rand der Zelle).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(in crate::app) struct CaretAt {
    pub start: bool,
    pub end: bool,
    pub first_line: bool,
    pub last_line: bool,
    pub all: bool,
}

/// Was gerade mit gedrückter Maustaste gezogen wird.
#[derive(Clone, Debug)]
pub(super) enum Drag {
    /// Zellen ab der Ankerzelle markieren (Druckstelle)
    Cells(Pos2),
    Cols,
    Rows,
    /// Spaltenlinie 1..=Spalten bzw. Zeilenlinie 1..=Zeilen (Druckstelle)
    ColLine(usize, Pos2),
    RowLine(usize, Pos2),
    /// Größe der ganzen Tabelle an der Ecke
    Corner(Pos2),
}

/// Zeichenstift und Radierer (Tabellenlayout › Zeichnen).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(in crate::app) enum DrawTool {
    #[default]
    Off,
    Pen,
    Eraser,
}

/// Linie, mit der Rahmen gezeichnet werden.
#[derive(Clone)]
pub(in crate::app) struct PenLine {
    pub kind: LineKind,
    pub width: f32,
    pub color: String,
}

/// Zustand der Tabellenbearbeitung.
pub(in crate::app) struct TableUi {
    pub cur: Option<Cursor>,
    /// Menütaste gedrückt: das Rechtsklickmenü öffnet sich an der Zelle
    pub(super) menu_key: bool,
    pub(super) menu_at: Option<Pos2>,
    /// falsch geschriebenes Wort, für das das Rechtsklickmenü offen ist, mit Vorschlägen
    pub(super) menu_word: Option<(std::ops::Range<usize>, String, Vec<String>)>,
    /// richtig geschriebenes Wort an der Schreibmarke mit Synonymen
    pub(super) menu_near: Option<super::synonyms_ui::Near>,
    pub(super) drag: Option<Drag>,
    pub dlg: Option<TableDlg>,
    /// fehlende Rahmenlinien gestrichelt zeigen (Gitternetzlinien anzeigen)
    pub gridlines: bool,
    pub tool: DrawTool,
    pub(super) tool_from: Option<Pos2>,
    /// zuletzt ins Bild geholte Zelle und ihre Breite (Punkt, Zeile, Spalte, Breite)
    pub(super) seen: Option<(NodeId, usize, usize, i32)>,
    pub line: PenLine,
    /// zuletzt gewählte Schattierung
    pub shade: Option<String>,
    /// Vorschau beim Überfahren des Rasters im Menü „Tabelle“ (Zeilen, Spalten)
    pub preview: Option<(usize, usize)>,
    /// Vorgabe des Dialogs „Tabelle einfügen“ (Spalten, Zeilen)
    pub default_size: (usize, usize),
}

impl Default for TableUi {
    fn default() -> Self {
        TableUi {
            cur: None,
            menu_key: false,
            menu_at: None,
            menu_word: None,
            menu_near: None,
            drag: None,
            dlg: None,
            gridlines: true,
            tool: DrawTool::Off,
            tool_from: None,
            seen: None,
            line: PenLine { kind: LineKind::Solid, width: 0.5, color: "#000000".into() },
            shade: None,
            preview: None,
            default_size: (5, 2),
        }
    }
}

impl Mindfrei {
    /// Der ausgewählte Punkt mit Tabelle, solange nur er ausgewählt ist.
    pub(in crate::app) fn table_topic(&self) -> Option<NodeId> {
        let id = self.s.sel;
        let has = self.s.map.nodes.get(id).is_some_and(|n| n.alive && n.table.is_some());
        (has && self.view == View::Map && self.multi.is_empty() && self.sel_arrow.is_none() && !self.no_topic()).then_some(id)
    }

    /// Kontext-Register für Tabellen: wie in Word nur, solange eine Tabelle ausgewählt ist.
    pub(in crate::app) fn table_tabs_shown(&self) -> bool {
        !self.tb_tools && self.table_topic().is_some()
    }

    /// Einfügemarke bzw. Markierung, wenn sie zum ausgewählten Punkt gehört.
    pub(in crate::app) fn cell_cursor(&self) -> Option<&Cursor> {
        self.tbl.cur.as_ref().filter(|c| self.table_topic() == Some(c.id) && self.edit.is_none())
    }

    pub(in crate::app) fn table_of(&self, id: NodeId) -> Option<Table> {
        self.s.map.nodes.get(id).and_then(Table::of)
    }

    /// Markierter Bereich, um verbundene Zellen erweitert.
    pub(in crate::app) fn cell_range(&self) -> Option<(NodeId, Area)> {
        let c = self.cell_cursor()?;
        let t = self.table_of(c.id)?;
        let (rows, cols) = (t.rows(), t.cols());
        let at = |p: (usize, usize)| (p.0.min(rows - 1), p.1.min(cols - 1));
        let (a, b) = (at(c.anchor), at(c.head));
        Some((c.id, t.fmt.grow((a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)))))
    }

    /// Ziel eines Tabellenbefehls: Punkt und Bereich; ohne Markierung die ganze Tabelle.
    pub(in crate::app) fn table_target(&self) -> Option<(NodeId, Area)> {
        self.cell_range().or_else(|| {
            let id = self.table_topic()?;
            let t = self.table_of(id)?;
            Some((id, (0, 0, t.rows() - 1, t.cols() - 1)))
        })
    }

    /// Tabellenbefehl auf den markierten Bereich anwenden (`row`, `col`, `rows`, `cols` ergänzen).
    pub(in crate::app) fn exec_cells(&mut self, cmd: &str, extra: Json) -> Option<Json> {
        let (id, a) = self.table_target()?;
        let mut p = json!({"id": id, "row": a.0, "col": a.1, "rows": a.2 - a.0 + 1, "cols": a.3 - a.1 + 1});
        if let (Some(o), Json::Object(x)) = (p.as_object_mut(), extra) {
            o.extend(x);
        }
        self.exec(cmd, p)
    }

    /// Fenster „Schriftart“ in einer Tabelle: die Schriftart gilt dem ganzen Thema, der Rest den Zellen.
    pub(in crate::app) fn apply_font_to_cells(&mut self, label: &str, steps: Vec<(&'static str, Json)>) {
        let Some((id, a)) = self.table_target() else { return };
        let mut out = Vec::new();
        for (cmd, p) in steps {
            let Json::Object(mut p) = p else { continue };
            if cmd != "node.font" {
                continue;
            }
            if let Some(f) = p.remove("family") {
                out.push(("node.font", json!({"id": id, "family": f})));
            }
            if !p.is_empty() {
                p.extend([("id", id), ("row", a.0), ("col", a.1), ("rows", a.2 - a.0 + 1), ("cols", a.3 - a.1 + 1)].map(|(k, v)| (k.to_string(), json!(v))));
                out.push(("table.format", Json::Object(p)));
            }
        }
        self.exec_steps(label, out);
    }

    /// Mehrere Befehle als ein Schritt im Verlauf; schlägt einer fehl, gilt keiner.
    pub(in crate::app) fn exec_steps(&mut self, label: &str, steps: Vec<(&str, Json)>) -> Option<Vec<Json>> {
        if steps.is_empty() {
            return Some(Vec::new());
        }
        self.flush_cell();
        let r = self.s.execute_steps(label, steps);
        self.sync_cell();
        self.sanitize_ids();
        self.run_search();
        r.map_err(|e| self.failed(&e)).ok()
    }

    /// Aussehen der Zelle, von der Schaltflächen ihren Zustand nehmen.
    pub(in crate::app) fn cell_look(&self) -> Option<Look> {
        let (id, a) = self.table_target()?;
        let t = self.table_of(id)?;
        let (r, c) = t.fmt.anchor(a.0, a.1);
        Some(t.fmt.look(r, c, t.rows(), t.cols()))
    }

    /// Was alle markierten Zellen gemeinsam haben; `None`, wenn sie sich unterscheiden.
    pub(in crate::app) fn cell_common<T: PartialEq>(&self, f: impl Fn(&Look) -> T) -> Option<T> {
        let (id, a) = self.table_target()?;
        let t = self.table_of(id)?;
        let mut all = (a.0..=a.2).flat_map(|r| (a.1..=a.3).map(move |c| (r, c))).map(|(r, c)| {
            let (r, c) = t.fmt.anchor(r, c);
            f(&t.fmt.look(r, c, t.rows(), t.cols()))
        });
        let first = all.next()?;
        all.all(|v| v == first).then_some(first)
    }

    /// Worin sich die markierten Zellen unterscheiden, Namen wie in `table.format`.
    pub(in crate::app) fn mixed_cells(&self) -> Vec<String> {
        let same = [
            ("size", self.cell_common(|l| l.size).is_some()),
            ("bold", self.cell_common(|l| l.bold).is_some()),
            ("italic", self.cell_common(|l| l.italic).is_some()),
            ("underline", self.cell_common(|l| l.underline).is_some()),
            ("strike", self.cell_common(|l| l.strike).is_some()),
            ("color", self.cell_common(|l| l.color).is_some()),
        ];
        same.into_iter().filter(|s| !s.1).map(|s| s.0.into()).collect()
    }

    /// Der ausgewählte Punkt, wie ihn das Register Start zeigen soll: steht die Einfügemarke in
    /// einer Tabelle, mit Schrift und Ausrichtung der Zelle.
    pub(in crate::app) fn format_node(&self) -> crate::model::Node {
        let mut n = self.s.map.nodes[self.s.sel].clone();
        if self.cell_cursor().is_none() {
            return n;
        }
        if let (Some(l), Some((_, a))) = (self.cell_look(), self.cell_range()) {
            let hex = |c: Option<mindfrei_core::table::Rgb>| c.map(mindfrei_core::table::hex);
            n.bold = l.bold;
            n.italic = l.italic;
            n.underline = l.underline;
            n.strike = l.strike;
            n.align = Some(l.h.id().into());
            n.text_color = fmt_of(&n).cells.get(&(a.0, a.1)).and_then(|f| f.color.clone());
            n.background = hex(l.fill);
            let base = crate::model::base_font_size(self.s.map.depth(self.s.sel));
            n.font_scale = Some(l.size.unwrap_or(mindfrei_core::table::CELL_SIZE) / base);
        }
        n
    }
}
