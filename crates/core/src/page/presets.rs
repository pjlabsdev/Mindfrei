//! Mitgelieferte Normblätter: Schriftkopf-Vorlagen, teils mit Rahmen nach ISO 5457.
//! Die Bezeichnungen sind deutsche Texte der Oberfläche und werden beim Zeichnen übersetzt.

use super::*;

/// Felder eines neuen Schriftkopfs.
pub const TITLE_BLOCK_DEFAULT: &[(&str, &str)] = &[
    ("Titel", "{titel}"),
    ("Projekt", ""),
    ("Organisation", ""),
    ("Erstellt von", ""),
    ("Geprüft von", ""),
    ("Datum", "{datum}"),
    ("Version", "1.0"),
    ("Maßstab", "{maßstab}"),
    ("Format", "{format}"),
    ("Blatt", "{seite} / {seiten}"),
];

/// Mitgelieferte Vorlage für einen Schriftkopf (Normblatt).
pub struct TbPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub tip: &'static str,
    /// Bezeichnung und Inhalt
    pub fields: &'static [(&'static str, &'static str)],
    /// Aufteilung (Zwölftel, groß) je Feld; leer = automatisch
    pub layout: &'static [(u8, bool)],
    /// Rahmen, den die Vorlage setzt; `None` lässt den Rahmen der Map, wie er ist
    pub frame: Option<Frame>,
}

const NORM: Option<Frame> = Some(Frame { kind: FrameKind::Norm, filing: true, zones: true });
const SIMPLE: Option<Frame> = Some(Frame { kind: FrameKind::Simple, filing: false, zones: false });
const SIMPLE_FILING: Option<Frame> = Some(Frame { kind: FrameKind::Simple, filing: true, zones: false });

/// Zerlegt eine Feldliste in Felder und Aufteilung (zur Übersetzungszeit).
macro_rules! preset {
    ($id:literal, $name:literal, $tip:literal, $frame:expr, [$(($l:literal, $v:literal, $s:literal, $b:literal)),* $(,)?]) => {
        TbPreset { id: $id, name: $name, tip: $tip, fields: &[$(($l, $v)),*], layout: &[$(($s, $b)),*], frame: $frame }
    };
}

/// Vorlagen der Galerie im Menüband (erste = Standard).
pub const TITLE_BLOCK_PRESETS: &[TbPreset] = &[
    TbPreset { id: "standard", name: "Standard", tip: "Titel, Projekt, Organisation, Ersteller, Prüfer, Datum, Version, Maßstab, Format, Blatt", fields: TITLE_BLOCK_DEFAULT, layout: &[], frame: None },
    TbPreset {
        id: "compact",
        name: "Kompakt",
        tip: "Titel, Ersteller, Datum und Blatt in einer Zeile",
        fields: &[("Titel", "{titel}"), ("Erstellt von", ""), ("Datum", "{datum}"), ("Blatt", "{seite} / {seiten}")],
        layout: &[],
        frame: None,
    },
    preset!("iso7200", "ISO 7200", "Normschriftfeld nach DIN EN ISO 7200 mit Normrahmen nach ISO 5457 (Heftrand, Feldeinteilung, Mittenmarken)", NORM, [
        ("Titel", "{titel}", 8, true), ("Sachnummer", "", 4, true),
        ("Rechtlicher Eigentümer", "", 4, false), ("Ergänzender Titel", "", 8, false),
        ("Verantwortliche Abteilung", "", 3, false), ("Technische Referenz", "", 3, false), ("Dokumentenart", "", 3, false), ("Dokumentenstatus", "", 3, false),
        ("Erstellt durch", "", 3, false), ("Genehmigt von", "", 3, false), ("Änderungsindex", "A", 2, false), ("Ausgabedatum", "{datum}", 2, false), ("Sprache", "", 2, false),
        ("Maßstab", "{maßstab}", 3, false), ("Format", "{format}", 3, false), ("Blatt", "{seite} / {seiten}", 6, false),
    ]),
    preset!("technical", "Technisch", "Wie bei technischen Zeichnungen: Zeichnungsnummer, Gezeichnet, Geprüft, Freigegeben, Revision", None, [
        ("Titel", "{titel}", 8, true), ("Zeichnungsnummer", "", 4, true),
        ("Projekt", "", 6, false), ("Organisation", "", 6, false),
        ("Gezeichnet", "", 3, false), ("Geprüft", "", 3, false), ("Freigegeben", "", 3, false), ("Datum", "{datum}", 3, false),
        ("Revision", "A", 3, false), ("Maßstab", "{maßstab}", 3, false), ("Format", "{format}", 3, false), ("Blatt", "{seite} / {seiten}", 3, false),
    ]),
    preset!("workshop", "Werkstatt", "Klassisches Schriftfeld für Werkstattzeichnungen: Benennung, Zeichnungsnummer, Werkstoff, Bearbeitet/Geprüft/Norm, mit Normrahmen", NORM, [
        ("Benennung", "{titel}", 8, true), ("Zeichnungsnummer", "", 4, true),
        ("Werkstoff", "", 6, false), ("Maßstab", "{maßstab}", 3, false), ("Gewicht", "", 3, false),
        ("Bearbeitet", "", 3, false), ("Datum", "{datum}", 3, false), ("Geprüft", "", 3, false), ("Norm", "", 3, false),
        ("Firma", "", 6, false), ("Änderung", "", 2, false), ("Format", "{format}", 2, false), ("Blatt", "{seite} / {seiten}", 2, false),
    ]),
    preset!("building", "Bauplan", "Plankopf für Bau- und Architekturpläne: Bauvorhaben, Bauherr, Planverfasser, Planinhalt, Plannummer, Index, mit Heftrand", SIMPLE_FILING, [
        ("Bauvorhaben", "{titel}", 12, true),
        ("Bauherr", "", 6, false), ("Planverfasser", "", 6, false),
        ("Planinhalt", "", 8, false), ("Planart", "Entwurfsplanung", 4, false),
        ("Plannummer", "", 4, false), ("Planindex", "a", 2, false), ("Maßstab", "{maßstab}", 3, false), ("Format", "{format}", 3, false),
        ("Gezeichnet", "", 3, false), ("Geprüft", "", 3, false), ("Datum", "{datum}", 3, false), ("Blatt", "{seite} / {seiten}", 3, false),
    ]),
    preset!("quality", "Dokumentenlenkung", "Für Qualitätsmanagement: Dokumentnummer, Version, Status, Gültig ab, Vertraulichkeit, Erstellt/Geprüft/Freigegeben", SIMPLE, [
        ("Dokumenttitel", "{titel}", 9, true), ("Dokumentnummer", "", 3, true),
        ("Version", "1.0", 2, false), ("Status", "Entwurf", 3, false), ("Gültig ab", "", 3, false), ("Vertraulichkeit", "intern", 4, false),
        ("Erstellt", "", 3, false), ("Geprüft", "", 3, false), ("Freigegeben", "", 3, false), ("Seite", "{seite} / {seiten}", 3, false),
    ]),
    preset!("project", "Projekt", "Für Projektpläne: Projektnummer, Kunde, Projektleitung, Status, Version", None, [
        ("Titel", "{titel}", 8, true), ("Projektnummer", "", 4, true),
        ("Projekt", "", 6, false), ("Kunde", "", 6, false),
        ("Projektleitung", "", 4, false), ("Status", "", 4, false), ("Version", "1.0", 4, false),
        ("Datum", "{datum}", 4, false), ("Format", "{format}", 4, false), ("Blatt", "{seite} / {seiten}", 4, false),
    ]),
    preset!("meeting", "Besprechung", "Für Workshops und Besprechungen: Termin, Ort, Moderation, Teilnehmende", None, [
        ("Titel", "{titel}", 12, true),
        ("Termin", "{datum}", 4, false), ("Ort", "", 4, false), ("Moderation", "", 4, false),
        ("Teilnehmende", "", 9, false), ("Blatt", "{seite} / {seiten}", 3, false),
    ]),
    TbPreset { id: "minimal", name: "Nur Titel", tip: "Nur Titel und Datum", fields: &[("Titel", "{titel}"), ("Datum", "{datum}")], layout: &[], frame: None },
];

impl TbPreset {
    pub fn find(id: &str) -> Option<&'static TbPreset> {
        TITLE_BLOCK_PRESETS.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }
    pub fn fields_owned(&self) -> Vec<(String, String)> {
        self.fields.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect()
    }
    pub fn layout_owned(&self) -> Vec<TbSpan> {
        self.layout.iter().map(|&(s, b)| TbSpan::new(s, b)).collect()
    }
    /// Entsprechen die Bezeichnungen der Felder dieser Vorlage?
    pub fn matches(&self, fields: &[(String, String)]) -> bool {
        fields.len() == self.fields.len() && fields.iter().zip(self.fields).all(|(a, b)| a.0 == b.0)
    }
}
