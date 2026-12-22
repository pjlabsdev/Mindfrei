//! Zeitplan der Startmindmap. Tage sind Arbeitstage ab dem Projektstart (0 = Montag); heute liegt
//! immer in der zehnten Projektwoche, also zwischen Tag [`TODAY`] und `TODAY + 4`.

/// Montag der laufenden Woche als Projekttag.
pub(super) const TODAY: i64 = 45;

/// Eine Aufgabe des Projekts.
pub(super) struct Job {
    /// Kurzname für Abhängigkeiten
    pub key: &'static str,
    pub text: &'static str,
    pub owner: &'static str,
    /// erster und letzter Arbeitstag
    pub from: i64,
    pub to: i64,
    /// Fortschritt in Prozent
    pub done: u8,
    pub after: &'static [&'static str],
    pub milestone: bool,
    /// Verzug von Start und Ende gegenüber dem ursprünglichen Plan in Arbeitstagen
    pub late: (i64, i64),
    pub note: &'static str,
}

/// Eine Phase mit ihren Aufgaben.
pub(super) struct Phase {
    pub text: &'static str,
    pub icon: &'static str,
    pub jobs: &'static [Job],
}

const fn job(key: &'static str, text: &'static str, owner: &'static str, (from, to): (i64, i64), done: u8, after: &'static [&'static str]) -> Job {
    Job { key, text, owner, from, to, done, after, milestone: false, late: (0, 0), note: "" }
}

const fn milestone(key: &'static str, text: &'static str, owner: &'static str, day: i64, done: u8, after: &'static [&'static str]) -> Job {
    Job { milestone: true, ..job(key, text, owner, (day, day), done, after) }
}

const fn note(note: &'static str, j: Job) -> Job {
    Job { note, ..j }
}

const fn late(start: i64, end: i64, j: Job) -> Job {
    Job { late: (start, end), ..j }
}

pub(super) const PHASES: &[Phase] = &[
    Phase {
        text: "Planung",
        icon: "target",
        jobs: &[
            job("auftrag", "Projektauftrag abstimmen", "Anna", (0, 4), 100, &[]),
            job("markt", "Markt und Wettbewerb analysieren", "Eva", (5, 11), 100, &["auftrag"]),
            note("Muss, Soll und Kann getrennt erfassen und je Anforderung eine Ansprechperson festhalten.", job("anforderungen", "Anforderungen aufnehmen", "Clara", (5, 14), 100, &["auftrag"])),
            note("Kriterien: Kosten über fünf Jahre, Schnittstellen, Bedienung, Betrieb in der EU.", job("system", "Shopsystem auswählen", "David", (15, 19), 100, &["markt", "anforderungen"])),
            milestone("freigabe", "Projekt freigegeben", "Anna", 20, 100, &["system"]),
        ],
    },
    Phase {
        text: "Konzept und Design",
        icon: "pencil",
        jobs: &[
            job("struktur", "Seitenstruktur und Nutzerwege", "Clara", (21, 25), 100, &["freigabe"]),
            late(0, 2, job("entwurf", "Entwürfe für alle Seitentypen", "Clara", (26, 33), 100, &["struktur"])),
            late(2, 2, note("Acht Testpersonen, fünf Aufgaben. Ergebnis: Die Kasse braucht einen Schritt weniger.", job("prototyp", "Klickbaren Prototyp testen", "Eva", (34, 37), 100, &["entwurf"]))),
            late(2, 2, job("richtlinien", "Gestaltungsrichtlinien festlegen", "Clara", (34, 38), 100, &["entwurf"])),
            late(2, 2, milestone("design", "Design freigegeben", "Anna", 39, 100, &["prototyp", "richtlinien"])),
        ],
    },
    Phase {
        text: "Umsetzung",
        icon: "ind-gear",
        jobs: &[
            job("server", "Server und Testumgebung einrichten", "David", (21, 26), 100, &["freigabe"]),
            late(2, 2, job("installation", "Shopsystem installieren und anpassen", "David", (40, 52), 50, &["design", "server"])),
            late(2, 2, job("katalog", "Produktkatalog und Suche", "Ben", (40, 54), 50, &["design", "server"])),
            late(2, 2, note("Bestellen auch ohne Kundenkonto, höchstens drei Schritte bis zur Bestätigung.", job("kasse", "Warenkorb und Kasse", "Ben", (55, 64), 0, &["katalog"]))),
            late(2, 2, note("Karte, Rechnung, Lastschrift und Sofortüberweisung. Die Freischaltung beim Anbieter dauert bis zu zwei Wochen.", job("zahlung", "Zahlungsarten anbinden", "David", (55, 62), 0, &["installation"]))),
            late(2, 2, job("waren", "Warenwirtschaft und Versand anbinden", "David", (63, 70), 0, &["zahlung"])),
            late(2, 2, milestone("umfang", "Alle Funktionen fertig", "Ben", 71, 0, &["kasse", "waren"])),
        ],
    },
    Phase {
        text: "Inhalte und Recht",
        icon: "list",
        jobs: &[
            job("fotos", "Produktfotos aufnehmen", "Eva", (30, 41), 100, &["freigabe"]),
            job("texte", "Produkttexte schreiben", "Eva", (42, 61), 25, &["fotos"]),
            note("Auch Impressum, Cookie-Hinweis und Preisangaben prüfen lassen.", job("recht", "AGB, Widerruf und Datenschutz prüfen", "Anna", (50, 59), 0, &["design"])),
            job("seo", "Suchmaschinen: Titel, Texte, Weiterleitungen", "Eva", (62, 69), 0, &["texte"]),
        ],
    },
    Phase {
        text: "Test und Abnahme",
        icon: "button_ok",
        jobs: &[
            job("faelle", "Testfälle schreiben", "Clara", (50, 57), 0, &["design"]),
            late(2, 2, note("Ziel: 500 gleichzeitige Besuche ohne spürbare Verzögerung.", job("test", "Funktions- und Lasttest", "Ben", (72, 79), 0, &["umfang", "faelle"]))),
            late(2, 2, job("zugang", "Barrierefreiheit prüfen", "Clara", (72, 76), 0, &["umfang"])),
            late(2, 2, job("fehler", "Fehler beheben und nachtesten", "David", (80, 84), 0, &["test", "zugang"])),
            late(2, 2, milestone("abnahme", "Abnahme durch die Geschäftsführung", "Anna", 85, 0, &["fehler", "recht", "seo"])),
        ],
    },
    Phase {
        text: "Markteinführung",
        icon: "launch",
        jobs: &[
            job("werbung", "Newsletter und Anzeigen vorbereiten", "Eva", (72, 81), 0, &["seo"]),
            late(2, 2, job("schulung", "Kundenservice schulen", "Anna", (80, 83), 0, &["test"])),
            late(2, 2, milestone("start", "Livegang", "Anna", 86, 0, &["abnahme", "werbung", "schulung"])),
            late(2, 2, job("begleitung", "Betrieb eng begleiten", "David", (87, 96), 0, &["start"])),
            late(2, 2, job("bericht", "Auswertung und Abschlussbericht", "Anna", (97, 100), 0, &["begleitung"])),
        ],
    },
];
