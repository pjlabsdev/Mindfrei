//! Objekte im Punkt (Formel, Tabelle, Clipart), Seiten der Datei, Brainstorming und Kanban.
//!
//! Alles läuft über Engine-Befehle (node.formula, node.table, node.clipart, page.*,
//! brainstorm.idea, kanban.move); hier sind nur Fenster und Ansichten.

use super::draw;
use super::ribbon::Tok;
use super::*;
use egui::{RichText, Ui};
use serde_json::Value as Json;

mod formula_win;
mod boards;
mod page_drag;
mod cards;
mod fields;
pub(super) use cards::{card_matches, carried, scroll_at_edge};
use cards::*;
use fields::*;
pub(super) use fields::{bars_bottom, bars_end};
#[cfg(test)]
mod drag_tests;

/// Eine Karte, die gerade gezogen wird.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct CardDrag {
    pub id: NodeId,
    /// Griffpunkt innerhalb der Karte: sie bleibt beim Ziehen unter dem Zeiger liegen
    pub grab: egui::Vec2,
    /// Beginn des Ziehens: hält die Bewegungen der Lücken je Ziehen auseinander
    pub since: f64,
    /// Höhe der Karte und damit der Lücke an der Zielstelle
    pub height: f32,
    /// Zielstelle, None = außerhalb der Tafel (Karte kehrt zurück)
    pub to: Option<CardSlot>,
}

/// Platz auf der Tafel: Spalte und die sichtbare Karte darunter (None = unten anfügen).
pub type CardSlot = (NodeId, Option<NodeId>);

/// Zustand der Brainstorming- und Kanban-Ansicht.
#[derive(Default)]
pub struct Board {
    /// Karten unterwegs an ihren neuen Platz und der Anfang der gerollten Fläche
    pub(super) slots: crate::app::motion::slots::Slots,
    pub(super) origin: Pos2,
    /// Breite des sichtbaren Ausschnitts im letzten Bild und ob die ausgewählte Karte ganz darin lag
    pub(super) window: f32,
    pub(in crate::app) held: bool,
    /// gezogene Karte
    pub drag: Option<CardDrag>,
    /// alle Karten, die mitkommen, in der Reihenfolge der Tafel: die gezogene und, wenn sie markiert
    /// ist, die übrigen markierten
    pub(super) carried: Vec<NodeId>,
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

/// Beispiele für das Formelfenster.
const FORMULA_SAMPLES: &[(&str, &str)] = &[
    ("Bruch", "\\frac{a}{b}"),
    ("Wurzel", "\\sqrt{x}"),
    ("Potenz", "x^{2}"),
    ("Index", "x_{i}"),
    ("Summe", "\\sum_{i=1}^{n} i"),
    ("Integral", "\\int_{0}^{1} f(x)\\,dx"),
    ("Pythagoras", "a^2 + b^2 = c^2"),
    ("Lösungsformel", "x = \\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}"),
    ("Griechisch", "\\alpha + \\beta \\leq \\pi"),
];


