//! Vorlagen für neue Mindmaps.

use crate::model::Map;

/// Vorlagen für „Neu“: Name, Beschreibung, Hauptäste.
pub const TEMPLATES: [(&str, &str, &[&str]); 10] = [
    ("Leere Mindmap", "Nur das zentrale Thema", &[]),
    ("Projekt", "Ziele, Aufgaben, Termine, Risiken", &["Ziele", "Aufgaben", "Termine", "Beteiligte", "Risiken", "Offene Fragen"]),
    ("Besprechung", "Tagesordnung, Beschlüsse, To-dos", &["Teilnehmende", "Tagesordnung", "Beschlüsse", "To-dos", "Nächster Termin"]),
    ("SWOT-Analyse", "Stärken, Schwächen, Chancen, Risiken", &["Stärken", "Schwächen", "Chancen", "Risiken"]),
    ("Entscheidung", "Optionen mit Für und Wider", &["Ausgangslage", "Option A", "Option B", "Kriterien", "Entscheidung"]),
    ("Wochenplan", "Montag bis Sonntag", &["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"]),
    ("Buchzusammenfassung", "Kernaussagen, Zitate, Umsetzung", &["Autor und Thema", "Kernaussagen", "Zitate", "Beispiele", "Was ich umsetze"]),
    ("Ursachenanalyse", "Ishikawa: 6 M", &["Mensch", "Maschine", "Methode", "Material", "Messung", "Mitwelt"]),
    ("Projektzeitplan", "Phasen auf einer Zeitachse", &["Start", "Konzept", "Umsetzung", "Test", "Abnahme", "Abschluss"]),
    ("Organigramm", "Leitung und Bereiche", &["Geschäftsführung", "Technik", "Vertrieb", "Verwaltung", "IT"]),
];

pub fn template(i: usize) -> Map {
    let (name, _, branches) = TEMPLATES[i.min(TEMPLATES.len() - 1)];
    let mut m = Map::new(if i == 0 { "Zentrales Thema" } else { name });
    m.style.layout = match name {
        "Ursachenanalyse" => crate::model::LayoutKind::Fishbone,
        "Projektzeitplan" => crate::model::LayoutKind::Timeline,
        "Organigramm" => crate::model::LayoutKind::OrgChart,
        "Wochenplan" => crate::model::LayoutKind::Logic,
        _ => crate::model::LayoutKind::Mindmap,
    };
    for b in branches {
        let id = m.add_child(m.root, b);
        if i == 4 && b.starts_with("Option") {
            m.add_child(id, "Dafür");
            m.add_child(id, "Dagegen");
        }
    }
    m
}

