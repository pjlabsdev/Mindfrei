//! Mitgelieferte Normblätter: Schriftkopf-Vorlagen, teils mit Rahmen nach ISO 5457.
//! Die Bezeichnungen sind deutsche Texte der Oberfläche und werden beim Zeichnen übersetzt.

use super::*;

/// Mitgelieferte Vorlage für einen Schriftkopf (Normblatt).
pub struct TbPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
    /// Bezeichnung und Inhalt
    pub fields: &'static [(&'static str, &'static str)],
    /// Aufteilung je Feld
    pub layout: &'static [TbSpan],
    /// Breite des Kastens in mm bei Größe 100 %
    pub width_mm: f32,
    /// Rahmen, den die Vorlage setzt; `None` lässt den Rahmen der Map, wie er ist
    pub frame: Option<Frame>,
}

const NORM: Option<Frame> = Some(Frame { kind: FrameKind::Norm, filing: true, zones: true });
const SIMPLE: Option<Frame> = Some(Frame { kind: FrameKind::Simple, filing: false, zones: false });
const SIMPLE_FILING: Option<Frame> = Some(Frame { kind: FrameKind::Simple, filing: true, zones: false });

/// Baut eine Vorlage aus Feldern mit Bezeichnung, Inhalt, Breite in Zwölfteln, Zeilen und „groß“.
macro_rules! preset {
    ($id:literal, $name:literal, $tip:literal, $frame:expr, $width:literal, [$(($l:literal, $v:literal, $s:literal, $r:literal, $b:literal)),* $(,)?]) => {
        TbPreset { id: $id, name: $name, tip: $tip, fields: &[$(($l, $v)),*], layout: &[$(TbSpan::new($s, $b).tall($r)),*], width_mm: $width, frame: $frame }
    };
}

/// Mitgelieferte Vorlagen (erste = Standard). Das erste Feld ist immer der Titel.
pub const TITLE_BLOCK_PRESETS: &[TbPreset] = &[
    preset!("standard", "Standard", "Titel, Projekt, Organisation, Ersteller, Prüfer, Datum, Version, Maßstab, Format, Blatt", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Organisation", "", 4, 1, false), ("Projekt", "", 4, 1, false), ("Erstellt von", "", 4, 1, false),
        ("Geprüft von", "", 4, 1, false), ("Datum", "{datum}", 2, 1, false), ("Version", "1.0", 2, 1, false), ("Maßstab", "{maßstab}", 4, 1, false),
        ("Format", "{format}", 4, 1, false), ("Blatt", "{seite} / {seiten}", 4, 1, false),
    ]),
    preset!("compact", "Kompakt", "Titel, Ersteller, Datum und Blatt in einer Zeile", None, 180.0, [
        ("Titel", "{titel}", 6, 1, true), ("Erstellt von", "", 2, 1, false), ("Datum", "{datum}", 2, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("iso7200", "ISO 7200", "Normschriftfeld nach DIN EN ISO 7200 mit Normrahmen nach ISO 5457 (Heftrand, Feldeinteilung, Mittenmarken)", NORM, 180.0, [
        ("Titel", "{titel}", 6, 2, true), ("Rechtlicher Eigentümer", "", 3, 1, false), ("Dokumentenart", "", 3, 1, false), ("Sachnummer", "", 3, 1, false),
        ("Dokumentenstatus", "", 3, 1, false), ("Ergänzender Titel", "", 6, 1, false), ("Verantwortliche Abteilung", "", 3, 1, false), ("Technische Referenz", "", 3, 1, false),
        ("Erstellt durch", "", 3, 1, false), ("Genehmigt von", "", 3, 1, false), ("Änderungsindex", "A", 3, 1, false), ("Ausgabedatum", "{datum}", 3, 1, false),
        ("Sprache", "", 3, 1, false), ("Maßstab", "{maßstab}", 3, 1, false), ("Format", "{format}", 3, 1, false), ("Blatt", "{seite} / {seiten}", 3, 1, false),
    ]),
    preset!("technical", "Technisch", "Wie bei technischen Zeichnungen: Zeichnungsnummer, Gezeichnet, Geprüft, Freigegeben, Revision", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Organisation", "", 4, 1, false), ("Projekt", "", 4, 1, false), ("Gezeichnet", "", 2, 1, false),
        ("Geprüft", "", 2, 1, false), ("Freigegeben", "", 2, 1, false), ("Datum", "{datum}", 2, 1, false), ("Zeichnungsnummer", "", 4, 2, true),
        ("Revision", "A", 2, 1, false), ("Maßstab", "{maßstab}", 2, 1, false), ("Format", "{format}", 2, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("workshop", "Werkstatt", "Klassisches Schriftfeld für Werkstattzeichnungen: Benennung, Zeichnungsnummer, Werkstoff, Bearbeitet/Geprüft/Norm, mit Normrahmen", NORM, 180.0, [
        ("Benennung", "{titel}", 8, 2, true), ("Werkstoff", "", 2, 1, false), ("Gewicht", "", 2, 1, false), ("Maßstab", "{maßstab}", 2, 1, false),
        ("Format", "{format}", 2, 1, false), ("Bearbeitet", "", 2, 1, false), ("Geprüft", "", 2, 1, false), ("Norm", "", 2, 1, false),
        ("Datum", "{datum}", 2, 1, false), ("Zeichnungsnummer", "", 4, 2, true), ("Firma", "", 4, 1, false), ("Änderung", "", 2, 1, false),
        ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("building", "Bauplan", "Plankopf für Bau- und Architekturpläne: Bauvorhaben, Bauherr, Planverfasser, Planinhalt, Plannummer, Index, mit Heftrand", SIMPLE_FILING, 180.0, [
        ("Bauvorhaben", "{titel}", 8, 2, true), ("Bauherr", "", 4, 1, false), ("Planverfasser", "", 4, 1, false), ("Planinhalt", "", 5, 1, false),
        ("Planart", "Entwurfsplanung", 3, 1, false), ("Plannummer", "", 4, 2, true), ("Gezeichnet", "", 2, 1, false), ("Geprüft", "", 2, 1, false),
        ("Datum", "{datum}", 2, 1, false), ("Planindex", "a", 2, 1, false), ("Maßstab", "{maßstab}", 4, 1, false), ("Format", "{format}", 4, 1, false),
        ("Blatt", "{seite} / {seiten}", 4, 1, false),
    ]),
    preset!("quality", "Dokumentenlenkung", "Für Qualitätsmanagement: Dokumentnummer, Version, Status, Gültig ab, Vertraulichkeit, Erstellt/Geprüft/Freigegeben", SIMPLE, 180.0, [
        ("Dokumenttitel", "{titel}", 6, 2, true), ("Dokumentnummer", "", 3, 1, false), ("Version", "1.0", 3, 1, false), ("Status", "Entwurf", 3, 1, false),
        ("Gültig ab", "", 3, 1, false), ("Erstellt", "", 3, 1, false), ("Geprüft", "", 3, 1, false), ("Freigegeben", "", 2, 1, false),
        ("Vertraulichkeit", "intern", 2, 1, false), ("Seite", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("project", "Projekt", "Für Projektpläne: Projektnummer, Kunde, Projektleitung, Status, Version", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Projektnummer", "", 4, 1, false), ("Kunde", "", 4, 1, false), ("Projekt", "", 4, 1, false),
        ("Projektleitung", "", 4, 1, false), ("Status", "", 2, 1, false), ("Version", "1.0", 2, 1, false), ("Datum", "{datum}", 4, 1, false),
        ("Format", "{format}", 4, 1, false), ("Blatt", "{seite} / {seiten}", 4, 1, false),
    ]),
    preset!("meeting", "Besprechung", "Für Workshops und Besprechungen: Termin, Ort, Moderation, Teilnehmende", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Termin", "{datum}", 4, 1, false), ("Ort", "", 4, 1, false), ("Moderation", "", 3, 1, false),
        ("Teilnehmende", "", 7, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("minimal", "Nur Titel", "Nur Titel und Datum", None, 120.0, [
        ("Titel", "{titel}", 9, 1, true), ("Datum", "{datum}", 3, 1, false),
    ]),
    preset!("isoCompact", "ISO 7200 kompakt", "Nur die Pflichtfelder nach DIN EN ISO 7200 in drei Zeilen", SIMPLE, 180.0, [
        ("Titel", "{titel}", 6, 2, true), ("Rechtlicher Eigentümer", "", 6, 1, false), ("Sachnummer", "", 3, 1, false), ("Dokumentenart", "", 3, 1, false),
        ("Erstellt durch", "", 3, 1, false), ("Genehmigt von", "", 3, 1, false), ("Ausgabedatum", "{datum}", 3, 1, false), ("Blatt", "{seite} / {seiten}", 3, 1, false),
    ]),
    preset!("strip", "Fußleiste", "Eine Zeile über die ganze Blattbreite, lässt der Map am meisten Platz", None, 400.0, [
        ("Titel", "{titel}", 4, 1, true), ("Organisation", "", 2, 1, false), ("Erstellt von", "", 2, 1, false), ("Datum", "{datum}", 1, 1, false),
        ("Version", "1.0", 1, 1, false), ("Maßstab", "{maßstab}", 1, 1, false), ("Blatt", "{seite} / {seiten}", 1, 1, false),
    ]),
    preset!("narrow", "Schmal", "Schmaler Kasten für kleine Blätter und Hochformat", None, 110.0, [
        ("Titel", "{titel}", 12, 2, true), ("Erstellt von", "", 6, 1, false), ("Geprüft von", "", 6, 1, false), ("Datum", "{datum}", 4, 1, false),
        ("Version", "1.0", 4, 1, false), ("Blatt", "{seite} / {seiten}", 4, 1, false),
    ]),
    preset!("schedule", "Terminplan", "Für Terminpläne und Gantt-Diagramme: Auftraggeber, Projektleitung, Projektbeginn, Projektende, Planstand", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Projektnummer", "", 4, 1, false), ("Auftraggeber", "", 4, 1, false), ("Projektleitung", "", 4, 1, false),
        ("Projektbeginn", "", 2, 1, false), ("Projektende", "", 2, 1, false), ("Planstand", "{datum}", 2, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("approval", "Freigabe", "Mit hohen Feldern für Unterschriften: Erstellt, Geprüft, Freigegeben", SIMPLE, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Dokumentnummer", "", 4, 1, false), ("Version", "1.0", 4, 1, false), ("Erstellt", "", 3, 2, false),
        ("Geprüft", "", 3, 2, false), ("Freigegeben", "", 3, 2, false), ("Datum", "{datum}", 3, 1, false), ("Blatt", "{seite} / {seiten}", 3, 1, false),
    ]),
    preset!("changes", "Änderungsstand", "Mit Zeile für die letzte Änderung: Index, Beschreibung, Datum, Name", SIMPLE, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Dokumentnummer", "", 4, 2, true), ("Änderungsindex", "A", 2, 1, false), ("Beschreibung der Änderung", "", 6, 1, false),
        ("Geändert am", "{datum}", 2, 1, false), ("Geändert von", "", 2, 1, false), ("Erstellt", "", 3, 1, false), ("Geprüft", "", 3, 1, false),
        ("Freigegeben", "", 4, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("process", "Prozess", "Für Prozessbeschreibungen: Prozessnummer, Prozesseigner, Geltungsbereich, Gültig ab", SIMPLE, 180.0, [
        ("Prozess", "{titel}", 8, 2, true), ("Prozessnummer", "", 4, 1, false), ("Prozesseigner", "", 4, 1, false), ("Geltungsbereich", "", 4, 1, false),
        ("Freigegeben", "", 2, 1, false), ("Gültig ab", "", 2, 1, false), ("Version", "1.0", 2, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("electrical", "Schaltplan", "Leiste für Schalt- und Anlagenpläne über die ganze Blattbreite: Anlage, Einbauort, Projektnummer, Blatt", NORM, 400.0, [
        ("Blattinhalt", "{titel}", 4, 2, true), ("Anlage", "", 2, 1, false), ("Einbauort", "", 2, 1, false), ("Kunde", "", 2, 1, false),
        ("Projektnummer", "", 2, 1, false), ("Bearbeitet", "", 1, 1, false), ("Geprüft", "", 1, 1, false), ("Datum", "{datum}", 1, 1, false),
        ("Änderung", "", 1, 1, false), ("Zeichnungsnummer", "", 2, 1, false), ("Format", "{format}", 1, 1, false), ("Blatt", "{seite} / {seiten}", 1, 1, false),
    ]),
    preset!("inspection", "Prüfbericht", "Für Prüfungen und Audits: Berichtsnummer, Prüfgrundlage, Prüfer, Prüfdatum, Ergebnis", SIMPLE, 180.0, [
        ("Prüfgegenstand", "{titel}", 8, 2, true), ("Berichtsnummer", "", 4, 1, false), ("Auftraggeber", "", 4, 1, false), ("Prüfgrundlage", "", 4, 1, false),
        ("Prüfer", "", 2, 1, false), ("Prüfdatum", "{datum}", 2, 1, false), ("Ergebnis", "", 2, 1, false), ("Blatt", "{seite} / {seiten}", 2, 1, false),
    ]),
    preset!("management", "Management", "Für Strategie- und Entscheidungsvorlagen: Bereich, Verantwortlich, Status, Vertraulichkeit", None, 180.0, [
        ("Titel", "{titel}", 8, 2, true), ("Bereich", "", 4, 1, false), ("Verantwortlich", "", 4, 1, false), ("Stand", "{datum}", 3, 1, false),
        ("Status", "Entwurf", 3, 1, false), ("Vertraulichkeit", "intern", 3, 1, false), ("Blatt", "{seite} / {seiten}", 3, 1, false),
    ]),
];

impl TbPreset {
    pub fn find(id: &str) -> Option<&'static TbPreset> {
        TITLE_BLOCK_PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }
    /// Die Bezeichnungen bleiben deutsch und werden beim Zeichnen übersetzt; ein Inhalt wie „Entwurf“
    /// ist Text der Map und steht gleich in der Sprache der Oberfläche da.
    pub fn fields_owned(&self) -> Vec<(String, String)> {
        self.fields.iter().map(|(l, v)| (l.to_string(), crate::office::word(v))).collect()
    }
    pub fn layout_owned(&self) -> Vec<TbSpan> {
        self.layout.to_vec()
    }
    /// Entsprechen die Bezeichnungen der Felder dieser Vorlage?
    pub fn matches(&self, fields: &[(String, String)]) -> bool {
        fields.len() == self.fields.len() && fields.iter().zip(self.fields).all(|(a, b)| a.0 == b.0)
    }
}
