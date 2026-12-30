//! Tabellen im Punkt bearbeiten wie in Word: Zeilen, Spalten und Zellen einfügen und löschen,
//! verbinden und teilen, Formatvorlagen, Rahmen, Schattierung, Schrift und Ausrichtung je Zelle,
//! Größen, Sortieren, Formeln, Umwandeln von und in Text.
//!
//! Der Text der Zellen steht in `Node::table`; die Gestaltung steht als eigene Eigenschaft
//! [`P_TABLE_FMT`] am Punkt (in der Datei ein Attribut), damit ältere Dateien und andere
//! Programme die Tabelle unverändert lesen.

use crate::engine::{always, str_param, CommandSpec, Result, Session};
use crate::model::NodeId;
use serde_json::{json, Value as Json};

mod cell;
mod commands;
mod commands_create;
mod commands_data;
mod commands_look;
mod convert;
mod edges;
mod fmt;
mod formula;
mod numbers;
mod ops;
mod output;
mod part;
mod refs;
mod structure;
mod styles;
pub use cell::*;
pub use convert::*;
pub(crate) use edges::{Edges, Sides};
pub use fmt::*;
pub use formula::{cell_name, eval as eval_formula, sample as formula_sample, FUNCTIONS as FORMULA_FUNCTIONS};
pub use numbers::*;
pub use styles::*;

/// Alle Befehle für Tabellen.
pub fn specs() -> Vec<CommandSpec> {
    let mut v = commands::specs();
    v.extend(commands_look::specs());
    v.extend(commands_data::specs());
    v.extend(commands_create::specs());
    v
}

/// Gestaltung der Tabelle (verbundene Zellen, Farben, Rahmen, Größen, Formatvorlage)
pub const P_TABLE_FMT: &str = "MINDFREI_TABLE_FMT";
pub const MAX_ROWS: usize = 200;
/// so viele Spalten wie in Word
pub const MAX_COLS: usize = 63;

/// Tabelle mit Gestaltung, die die Bearbeitung gemeinsam ändert.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub cells: Vec<Vec<String>>,
    pub fmt: TableFmt,
}

/// Rechenarten für [`Table::calc`].
pub const CALCS: [&str; 5] = ["sum", "avg", "count", "max", "min"];

/// Deutsche Bezeichnung einer Rechenart (für die Beschriftung der Ergebniszeile).
pub fn calc_label(f: &str) -> &'static str {
    match f {
        "sum" => "Summe",
        "avg" => "Mittelwert",
        "count" => "Anzahl",
        "max" => "Größter Wert",
        "min" => "Kleinster Wert",
        _ => "",
    }
}

/// Beschriftung einer Ergebniszeile oder -spalte.
fn is_result(s: &str) -> bool {
    CALCS.iter().any(|f| calc_label(f) == s.trim())
}

#[cfg(test)]
mod tests;
