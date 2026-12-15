//! Vorlagen für neue Mindmaps.

use crate::model::Map;

/// Vorlagen für „Neu“: Name, Beschreibung, Hauptäste.
pub const TEMPLATES: [(&str, &str, &[&str]); 5] = [
    ("Leere Mindmap", "Nur das zentrale Thema", &[]),
    ("Projekt", "Ziele, Aufgaben, Termine, Risiken", &["Ziele", "Aufgaben", "Termine", "Beteiligte", "Risiken", "Offene Fragen"]),
    ("Besprechung", "Tagesordnung, Beschlüsse, To-dos", &["Teilnehmende", "Tagesordnung", "Beschlüsse", "To-dos", "Nächster Termin"]),
    ("SWOT-Analyse", "Stärken, Schwächen, Chancen, Risiken", &["Stärken", "Schwächen", "Chancen", "Risiken"]),
    ("Entscheidung", "Optionen mit Für und Wider", &["Ausgangslage", "Option A", "Option B", "Kriterien", "Entscheidung"]),
];

pub fn template(i: usize) -> Map {
    let (name, _, branches) = TEMPLATES[i.min(TEMPLATES.len() - 1)];
    let mut m = Map::new(if i == 0 { "Zentrales Thema" } else { name });
    for b in branches {
        let id = m.add_child(m.root, b);
        if i == 4 && b.starts_with("Option") {
            m.add_child(id, "Dafür");
            m.add_child(id, "Dagegen");
        }
    }
    m
}

