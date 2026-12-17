//! Vorlagen für neue Mindmaps: nach Kategorien geordnet, jede mit Anordnung und Hauptästen
//! (manche mit Unterpunkten). Alle Inhalte sind eigene Texte.

use crate::model::{LayoutKind, Map};

/// Eine Vorlage für „Neu“.
pub struct Template {
    pub name: &'static str,
    pub desc: &'static str,
    /// Kategorie (siehe [`CATEGORIES`])
    pub category: &'static str,
    pub layout: LayoutKind,
    /// Hauptäste mit ihren Unterpunkten
    pub branches: &'static [(&'static str, &'static [&'static str])],
}

/// Kategorien der Vorlagengalerie in dieser Reihenfolge.
pub const CATEGORIES: [&str; 7] = ["Grundlagen", "Lernen", "Besprechung", "Projekt", "Analyse", "IT", "Persönlich"];

const fn t(name: &'static str, desc: &'static str, category: &'static str, layout: LayoutKind, branches: &'static [(&'static str, &'static [&'static str])]) -> Template {
    Template { name, desc, category, layout, branches }
}

use LayoutKind as L;

/// Alle Vorlagen. Die ersten zehn behalten ihre Nummer (Befehl `file.new` mit `template`).
pub const TEMPLATES: &[Template] = &[
    t("Leere Mindmap", "Nur das zentrale Thema", "Grundlagen", L::Mindmap, &[]),
    t("Projekt", "Ziele, Aufgaben, Termine, Risiken", "Projekt", L::Mindmap, &[("Ziele", &[]), ("Aufgaben", &[]), ("Termine", &[]), ("Beteiligte", &[]), ("Risiken", &[]), ("Offene Fragen", &[])]),
    t("Besprechung", "Tagesordnung, Beschlüsse, To-dos", "Besprechung", L::Mindmap, &[("Teilnehmende", &[]), ("Tagesordnung", &[]), ("Beschlüsse", &[]), ("To-dos", &[]), ("Nächster Termin", &[])]),
    t("SWOT-Analyse", "Stärken, Schwächen, Chancen, Risiken", "Analyse", L::Mindmap, &[("Stärken", &[]), ("Schwächen", &[]), ("Chancen", &[]), ("Risiken", &[])]),
    t("Entscheidung", "Optionen mit Für und Wider", "Analyse", L::Mindmap, &[("Ausgangslage", &[]), ("Option A", &["Dafür", "Dagegen"]), ("Option B", &["Dafür", "Dagegen"]), ("Kriterien", &[]), ("Entscheidung", &[])]),
    t("Wochenplan", "Montag bis Sonntag", "Persönlich", L::Logic, &[("Montag", &[]), ("Dienstag", &[]), ("Mittwoch", &[]), ("Donnerstag", &[]), ("Freitag", &[]), ("Samstag", &[]), ("Sonntag", &[])]),
    t("Buchzusammenfassung", "Kernaussagen, Zitate, Umsetzung", "Lernen", L::Mindmap, &[("Autor und Thema", &[]), ("Kernaussagen", &[]), ("Zitate", &[]), ("Beispiele", &[]), ("Was ich umsetze", &[])]),
    t("Ursachenanalyse", "Ishikawa: 6 M", "Analyse", L::Fishbone, &[("Mensch", &[]), ("Maschine", &[]), ("Methode", &[]), ("Material", &[]), ("Messung", &[]), ("Mitwelt", &[])]),
    t("Projektzeitplan", "Phasen auf einer Zeitachse", "Projekt", L::Timeline, &[("Start", &[]), ("Konzept", &[]), ("Umsetzung", &[]), ("Test", &[]), ("Abnahme", &[]), ("Abschluss", &[])]),
    t("Organigramm", "Leitung und Bereiche", "Grundlagen", L::OrgChart, &[("Geschäftsführung", &[]), ("Technik", &[]), ("Vertrieb", &[]), ("Verwaltung", &[]), ("IT", &[])]),
    // ----- Grundlagen: eine Vorlage je Grundform -----
    t("Logische Karte", "Alle Äste nach rechts", "Grundlagen", L::Logic, &[("Thema 1", &["Punkt", "Punkt"]), ("Thema 2", &["Punkt"]), ("Thema 3", &[])]),
    t("Baumdiagramm", "Hauptäste nebeneinander, darunter Listen", "Grundlagen", L::Tree, &[("Thema 1", &["Punkt", "Punkt"]), ("Thema 2", &["Punkt", "Punkt"]), ("Thema 3", &["Punkt"])]),
    t("Klammerdiagramm", "Gliedern mit geschweiften Klammern", "Grundlagen", L::BracketRight, &[("Teil 1", &["Punkt", "Punkt"]), ("Teil 2", &["Punkt", "Punkt"]), ("Teil 3", &["Punkt"])]),
    t("Zeitachse", "Ereignisse der Reihe nach", "Grundlagen", L::Timeline, &[("Anfang", &[]), ("Ereignis", &[]), ("Ereignis", &[]), ("Heute", &[])]),
    t("Matrix", "Zeilen und Spalten", "Grundlagen", L::Matrix, &[("Zeile 1", &["Zelle", "Zelle", "Zelle"]), ("Zeile 2", &["Zelle", "Zelle", "Zelle"]), ("Zeile 3", &["Zelle", "Zelle", "Zelle"])]),
    // ----- Lernen -----
    t("Lesenotizen", "Stichworte, Notizen, Fragen, Fazit", "Lernen", L::Logic, &[("Stichworte", &[]), ("Notizen", &["Kapitel 1", "Kapitel 2"]), ("Fragen", &[]), ("Zusammenfassung", &[])]),
    t("Prüfungsvorbereitung", "Stoff, Lernplan, Übungen", "Lernen", L::Mindmap, &[("Stoff", &["Thema 1", "Thema 2"]), ("Lernplan", &["Woche 1", "Woche 2"]), ("Übungen", &[]), ("Schwachstellen", &[]), ("Prüfungstag", &["Mitnehmen", "Anfahrt"])]),
    t("Referat", "Gliederung eines Vortrags", "Lernen", L::Logic, &[("Einleitung", &["Einstieg", "Frage"]), ("Hauptteil", &["Punkt 1", "Punkt 2", "Punkt 3"]), ("Beispiele", &[]), ("Schluss", &["Fazit", "Ausblick"]), ("Quellen", &[])]),
    t("Wortschatz", "Neue Wörter nach Wortart", "Lernen", L::Tree, &[("Nomen", &[]), ("Verben", &[]), ("Adjektive", &[]), ("Redewendungen", &[])]),
    // ----- Besprechung -----
    t("Sitzungsprotokoll", "Anwesende, Themen, Beschlüsse, Aufgaben", "Besprechung", L::Logic, &[("Datum und Ort", &[]), ("Anwesend", &[]), ("Themen", &["Thema 1", "Thema 2"]), ("Beschlüsse", &[]), ("Aufgaben", &["Wer – was – bis wann"]), ("Offene Punkte", &[])]),
    t("Workshop", "Ziel, Ablauf, Methoden, Ergebnisse", "Besprechung", L::Mindmap, &[("Ziel", &[]), ("Ablauf", &["Begrüßung", "Arbeitsphase", "Abschluss"]), ("Methoden", &[]), ("Material", &[]), ("Ergebnisse", &[])]),
    t("Rückblick im Team", "Gut, schlecht, gelernt, Maßnahmen", "Besprechung", L::FourCorners, &[("Was lief gut", &[]), ("Was lief schlecht", &[]), ("Was wir lernen", &[]), ("Maßnahmen", &[])]),
    // ----- Projekt -----
    t("Projektstatus", "Erledigt, in Arbeit, blockiert", "Projekt", L::Logic, &[("Erledigt", &[]), ("In Arbeit", &[]), ("Blockiert", &[]), ("Nächste Schritte", &[]), ("Risiken", &[])]),
    t("Arbeitspakete", "Projekt in Phasen und Pakete zerlegt", "Projekt", L::OrgChart, &[("Planung", &["Anforderungen", "Zeitplan"]), ("Umsetzung", &["Paket 1", "Paket 2"]), ("Test", &["Prüfplan", "Abnahme"]), ("Einführung", &["Schulung", "Übergabe"])]),
    t("Veranstaltung", "Termin, Gäste, Programm, Budget", "Projekt", L::Mindmap, &[("Termin und Ort", &[]), ("Gäste", &[]), ("Programm", &[]), ("Verpflegung", &[]), ("Budget", &[]), ("Werbung", &[])]),
    // ----- Analyse -----
    t("Eisenhower-Matrix", "Aufgaben nach Wichtigkeit und Dringlichkeit", "Analyse", L::FourCorners, &[("Wichtig und dringend", &["Sofort erledigen"]), ("Wichtig, nicht dringend", &["Einplanen"]), ("Dringend, nicht wichtig", &["Abgeben"]), ("Weder noch", &["Streichen"])]),
    t("PEST-Analyse", "Umfeld: Politik, Wirtschaft, Gesellschaft, Technik", "Analyse", L::Mindmap, &[("Politisch", &[]), ("Wirtschaftlich", &[]), ("Gesellschaftlich", &[]), ("Technologisch", &[])]),
    t("Sechs Denkhüte", "Ein Thema aus sechs Blickwinkeln", "Analyse", L::Mindmap, &[("Weiß: Fakten", &[]), ("Rot: Gefühle", &[]), ("Schwarz: Risiken", &[]), ("Gelb: Chancen", &[]), ("Grün: Ideen", &[]), ("Blau: Vorgehen", &[])]),
    t("Fünfmal Warum", "Der Ursache Schritt für Schritt auf den Grund gehen", "Analyse", L::Logic, &[("Problem", &["Warum?"]), ("Ursache", &[]), ("Maßnahme", &[])]),
    t("Wettbewerbsvergleich", "Angebote im Vergleich", "Analyse", L::MatrixColumns, &[("Wir", &["Preis", "Zielgruppe", "Stärken", "Schwächen"]), ("Anbieter A", &["Preis", "Zielgruppe", "Stärken", "Schwächen"]), ("Anbieter B", &["Preis", "Zielgruppe", "Stärken", "Schwächen"])]),
    // ----- IT -----
    t("Software-Architektur", "Bausteine eines Systems", "IT", L::Mindmap, &[("Oberfläche", &[]), ("Dienste", &[]), ("Daten", &[]), ("Schnittstellen", &[]), ("Betrieb", &[]), ("Sicherheit", &[])]),
    t("Fehleranalyse", "Vom Fehlerbild zur Vorbeugung", "IT", L::Logic, &[("Beobachtung", &[]), ("Nachstellen", &[]), ("Ursache", &[]), ("Behebung", &[]), ("Test", &[]), ("Vorbeugung", &[])]),
    t("Anforderungen", "Zielgruppe, Probleme, Funktionen, Messgrößen", "IT", L::Mindmap, &[("Zielgruppe", &[]), ("Probleme", &[]), ("Funktionen", &["Muss", "Soll", "Kann"]), ("Nicht-Ziele", &[]), ("Messgrößen", &[])]),
    // ----- Persönlich -----
    t("Reiseplanung", "Anreise, Unterkunft, Ausflüge, Packliste", "Persönlich", L::Mindmap, &[("Anreise", &[]), ("Unterkunft", &[]), ("Ausflüge", &[]), ("Packliste", &["Kleidung", "Papiere", "Technik"]), ("Kosten", &[])]),
    t("Jahresziele", "Ziele nach Lebensbereichen", "Persönlich", L::Radial, &[("Gesundheit", &[]), ("Beruf", &[]), ("Finanzen", &[]), ("Familie und Freunde", &[]), ("Lernen", &[]), ("Freizeit", &[])]),
    t("Lebenslauf", "Stationen und Fähigkeiten", "Persönlich", L::Logic, &[("Persönliches", &[]), ("Ausbildung", &[]), ("Berufserfahrung", &[]), ("Fähigkeiten", &[]), ("Sprachen", &[]), ("Interessen", &[])]),
];

pub fn template(i: usize) -> Map {
    let tp = &TEMPLATES[i.min(TEMPLATES.len() - 1)];
    let mut m = Map::new(if i == 0 { "Zentrales Thema" } else { tp.name });
    m.style.layout = tp.layout;
    for (b, kids) in tp.branches {
        let id = m.add_child(m.root, b);
        for k in *kids {
            let c = m.add_child(id, k);
            // „Fünfmal Warum“: jede Antwort fragt weiter
            if *k == "Warum?" {
                let mut last = c;
                for _ in 0..4 {
                    last = m.add_child(last, "Warum?");
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_builds_and_has_a_category() {
        for (i, tp) in TEMPLATES.iter().enumerate() {
            assert!(CATEGORIES.contains(&tp.category), "{}: unbekannte Kategorie {}", tp.name, tp.category);
            let m = template(i);
            assert_eq!(m.nodes[m.root].children.len(), tp.branches.len());
            assert_eq!(m.style.layout, tp.layout);
        }
        assert_eq!(TEMPLATES[7].layout, LayoutKind::Fishbone, "Nummern der ersten zehn bleiben");
        assert!(TEMPLATES.len() >= 30);
    }
}
