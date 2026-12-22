//! Objekte im Punkt (Formel, Tabelle, Clipart), Seiten der Datei, Brainstorming und Kanban.
//!
//! Alles läuft über Engine-Befehle (node.formula, node.table, node.clipart, page.*,
//! brainstorm.idea, kanban.move); hier sind nur Fenster und Ansichten.

use super::draw;
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};
use serde_json::Value as Json;

mod formula_table;
mod boards;
mod cards;
use cards::*;

/// Zustand der Brainstorming- und Kanban-Ansicht.
#[derive(Default)]
pub struct Board {
    /// gezogene Karte
    pub drag: Option<NodeId>,
    /// Karte im Bearbeiten: Punkt, Text, Fokus noch setzen
    pub edit: Option<(NodeId, String, bool)>,
    /// Eingabezeile im Brainstorming
    pub idea: String,
    /// Zielgruppe der nächsten Idee (Hauptast)
    pub group: Option<NodeId>,
    /// Name einer neuen Spalte/Gruppe, solange sie eingegeben wird
    pub new_col: Option<String>,
    /// Ende des Brainstorming-Timers (Zeit der Oberfläche in Sekunden)
    pub timer_end: Option<f64>,
    pub timer_min: u32,
    pub focus_idea: bool,
    /// Filter der Kanban-Karten (Text, Tag, Verantwortliche)
    pub filter: String,
}

/// Offenes Tabellenfenster: Tabelle (mit Gestaltung), gewählter Bereich, Einfügetext.
pub struct TableEdit {
    pub id: NodeId,
    pub t: mindfrei_core::table::Table,
    pub paste: String,
    /// Anker (Zeile, Spalte) und Ende (Zeile, Spalte) der Auswahl
    pub sel: (usize, usize, usize, usize),
    /// zuletzt gewählte Zellfarbe (`#rrggbb`)
    pub color: String,
    /// gewählte Rechenart (Index in `CALCS`)
    pub calc: usize,
    /// letzte Fehlermeldung
    pub msg: String,
}

impl TableEdit {
    /// Färbt die gewählten Zellen (`None` = keine Farbe).
    pub fn fill(&mut self, color: Option<&str>) {
        let (r0, c0, r1, c1) = self.range();
        if let Some(c) = color {
            self.color = c.to_string();
        }
        if let Err(m) = self.t.set_fill(r0, c0, r1 - r0 + 1, c1 - c0 + 1, color) {
            self.msg = m;
        }
    }

    /// Gewählter Bereich (oben, links, unten, rechts), um verbundene Zellen erweitert.
    pub fn range(&self) -> (usize, usize, usize, usize) {
        let (mut r0, mut c0) = (self.sel.0.min(self.sel.2), self.sel.1.min(self.sel.3));
        let (mut r1, mut c1) = (self.sel.0.max(self.sel.2), self.sel.1.max(self.sel.3));
        loop {
            let mut grew = false;
            for m in &self.t.fmt.merges {
                let inter = m.row <= r1 && r0 < m.row + m.rows && m.col <= c1 && c0 < m.col + m.cols;
                if inter && (m.row < r0 || m.col < c0 || m.row + m.rows - 1 > r1 || m.col + m.cols - 1 > c1) {
                    r0 = r0.min(m.row);
                    c0 = c0.min(m.col);
                    r1 = r1.max(m.row + m.rows - 1);
                    c1 = c1.max(m.col + m.cols - 1);
                    grew = true;
                }
            }
            if !grew {
                return (r0, c0, r1, c1);
            }
        }
    }
}

/// Beispiele für das Formelfenster.
const FORMULA_SAMPLES: &[(&str, &str)] = &[
    ("Bruch", "\\frac{a}{b}"),
    ("Wurzel", "\\sqrt{x}"),
    ("Potenz", "x^{2}"),
    ("Index", "x_{i}"),
    ("Summe", "\\sum_{i=1}^{n} i"),
    ("Integral", "\\int_{0}^{1} f(x)\\,dx"),
    ("Pythagoras", "a^2 + b^2 = c^2"),
    ("Mitternacht", "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}"),
    ("Griechisch", "\\alpha + \\beta \\leq \\pi"),
];


