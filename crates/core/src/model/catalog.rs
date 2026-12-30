//! Symbolgruppen, Datumsangaben, Tiefe und Schriftgrößen.

/// Eine Gruppe der Symbolbibliothek. In einer ausschließenden Gruppe (Skalen wie Priorität,
/// Ampel oder Bewertung) trägt ein Punkt höchstens ein Symbol.
pub struct IconGroup {
    pub title: &'static str,
    pub exclusive: bool,
    /// (Name in der Datei, deutsche Bezeichnung)
    pub icons: &'static [(&'static str, &'static str)],
}

pub(super) const fn g(title: &'static str, exclusive: bool, icons: &'static [(&'static str, &'static str)]) -> IconGroup {
    IconGroup { title, exclusive, icons }
}

/// Die Symbolbibliothek: alle Symbole, die Mindfrei zeichnen kann. Namen bekannter Symbole folgen
/// Freeplane, die Skalen (Pfeile, Ampeln, Formen, Kennzeichen, Bewertungen) den Symbolsätzen
/// einer Tabellenkalkulation.
pub const ICON_GROUPS: &[IconGroup] = &[
    g("Priorität", true, &[("full-1", "Priorität 1"), ("full-2", "Priorität 2"), ("full-3", "Priorität 3"), ("full-4", "Priorität 4"), ("full-5", "Priorität 5"), ("full-6", "Priorität 6"), ("full-7", "Priorität 7"), ("full-8", "Priorität 8"), ("full-9", "Priorität 9"), ("full-10", "Priorität 10")]),
    g("Fortschritt", true, &[("0%", "Fortschritt 0%"), ("12.5%", "Fortschritt 12,5%"), ("25%", "Fortschritt 25%"), ("37.5%", "Fortschritt 37,5%"), ("50%", "Fortschritt 50%"), ("62.5%", "Fortschritt 62,5%"), ("75%", "Fortschritt 75%"), ("87.5%", "Fortschritt 87,5%"), ("100%", "Fortschritt 100%")]),
    g("Aufgabe", true, &[("todo-open", "Offen"), ("todo-done", "Erledigt (abgehakt)")]),
    g("Monat", true, &[("month-1", "Januar"), ("month-2", "Februar"), ("month-3", "März"), ("month-4", "April"), ("month-5", "Mai"), ("month-6", "Juni"), ("month-7", "Juli"), ("month-8", "August"), ("month-9", "September"), ("month-10", "Oktober"), ("month-11", "November"), ("month-12", "Dezember")]),
    g("Wochentag", true, &[("day-1", "Montag"), ("day-2", "Dienstag"), ("day-3", "Mittwoch"), ("day-4", "Donnerstag"), ("day-5", "Freitag"), ("day-6", "Samstag"), ("day-7", "Sonntag")]),
    g("Beteiligte", true, &[("avatar-1", "Person 1"), ("avatar-2", "Person 2"), ("avatar-3", "Person 3"), ("avatar-4", "Person 4"), ("avatar-5", "Person 5"), ("avatar-6", "Person 6"), ("avatar-7", "Person 7")]),
    g("Flaggen", false, &[("flag", "Flagge rot"), ("flag-orange", "Flagge orange"), ("flag-yellow", "Flagge gelb"), ("flag-green", "Flagge grün"), ("flag-blue", "Flagge blau"), ("flag-pink", "Flagge rosa"), ("flag-purple", "Flagge lila"), ("flag-black", "Flagge schwarz")]),
    g("Pfeile", true, &[("arrow-up", "Pfeil nach oben"), ("arrow-up-right", "Pfeil schräg nach oben"), ("arrow-right", "Pfeil nach rechts"), ("arrow-down-right", "Pfeil schräg nach unten"), ("arrow-down", "Pfeil nach unten")]),
    g("Graue Pfeile", true, &[("arrow-gray-up", "Grauer Pfeil nach oben"), ("arrow-gray-up-right", "Grauer Pfeil schräg nach oben"), ("arrow-gray-right", "Grauer Pfeil nach rechts"), ("arrow-gray-down-right", "Grauer Pfeil schräg nach unten"), ("arrow-gray-down", "Grauer Pfeil nach unten")]),
    g("Tendenz", true, &[("trend-up", "Steigend"), ("trend-flat", "Gleichbleibend"), ("trend-down", "Fallend")]),
    g("Ampel", true, &[("light-green", "Ampel grün"), ("light-yellow", "Ampel gelb"), ("light-red", "Ampel rot"), ("light-black", "Ampel aus")]),
    g("Ampel mit Rahmen", true, &[("lamp-green", "Ampel grün mit Rahmen"), ("lamp-yellow", "Ampel gelb mit Rahmen"), ("lamp-red", "Ampel rot mit Rahmen")]),
    g("Formen", true, &[("sign-green", "Kreis grün"), ("sign-yellow", "Dreieck gelb"), ("sign-red", "Raute rot")]),
    g("Rot bis Schwarz", true, &[("dot-red", "Punkt rot"), ("dot-pink", "Punkt rosa"), ("dot-gray", "Punkt grau"), ("dot-black", "Punkt schwarz")]),
    g("Kennzeichen", true, &[("button_ok", "Erledigt"), ("circle-exclaim", "Achtung"), ("button_cancel", "Abgelehnt")]),
    g("Kennzeichen ohne Kreis", true, &[("mark-check", "Häkchen"), ("mark-exclaim", "Ausrufezeichen"), ("mark-cross", "Kreuz")]),
    g("Bewertung", true, &[("star-empty", "Stern leer"), ("star-half", "Stern halb"), ("star-full", "Stern voll")]),
    g("Balken", true, &[("bars-0", "Balken 0 von 4"), ("bars-1", "Balken 1 von 4"), ("bars-2", "Balken 2 von 4"), ("bars-3", "Balken 3 von 4"), ("bars-4", "Balken 4 von 4")]),
    g("Viertel", true, &[("quarter-0", "Viertel 0 von 4"), ("quarter-1", "Viertel 1 von 4"), ("quarter-2", "Viertel 2 von 4"), ("quarter-3", "Viertel 3 von 4"), ("quarter-4", "Viertel 4 von 4")]),
    g("Kästchen", true, &[("boxes-0", "Kästchen 0 von 4"), ("boxes-1", "Kästchen 1 von 4"), ("boxes-2", "Kästchen 2 von 4"), ("boxes-3", "Kästchen 3 von 4"), ("boxes-4", "Kästchen 4 von 4")]),
    g("Zeichen", false, &[("yes", "Wichtig"), ("help", "Frage"), ("info", "Information"), ("idea", "Idee"), ("messagebox_warning", "Warnung"), ("stop-sign", "Stopp"), ("bookmark", "Stern"), ("heart", "Herz"), ("lightning", "Blitz"), ("thumb-up", "Daumen hoch"), ("thumb-down", "Daumen runter")]),
    g("Farbige Sterne", false, &[("star-red", "Stern rot"), ("star-orange", "Stern orange"), ("star-green", "Stern grün"), ("star-blue", "Stern blau"), ("star-purple", "Stern lila")]),
    g("Gesichter", false, &[("smiley-good", "Gut"), ("smiley-neutral", "Neutral"), ("smily_bad", "Schlecht"), ("smiley-laugh", "Lachend"), ("smiley-surprise", "Überrascht"), ("smiley-angry", "Verärgert")]),
    g("Personen", false, &[("male1", "Person"), ("female1", "Frau"), ("group", "Gruppe")]),
    g("Industrie", false, &[("ind-gear", "Zahnrad"), ("ind-factory", "Fabrik"), ("ind-wrench", "Schraubenschlüssel"), ("ind-hammer", "Hammer"), ("ind-robot", "Roboter"), ("ind-conveyor", "Förderband"), ("ind-forklift", "Stapler"), ("ind-truck", "Lkw"), ("ind-package", "Paket"), ("ind-crane", "Kran"), ("ind-valve", "Ventil"), ("ind-gauge", "Manometer"), ("ind-thermometer", "Temperatur"), ("ind-oil", "Öl"), ("ind-plug", "Stecker"), ("ind-battery", "Batterie"), ("ind-sensor", "Sensor"), ("ind-magnet", "Magnet"), ("ind-lab", "Labor"), ("ind-recycle", "Kreislauf"), ("ind-quality", "Qualität"), ("ind-chart", "Kennzahl")]),
    g("Arbeitssicherheit", false, &[("safe-electric", "Warnung vor elektrischer Spannung"), ("safe-fire", "Warnung vor Brandgefahr"), ("safe-toxic", "Warnung vor giftigen Stoffen"), ("safe-hot", "Warnung vor heißer Oberfläche"), ("safe-radiation", "Warnung vor Strahlung"), ("safe-helmet", "Schutzhelm tragen"), ("safe-goggles", "Schutzbrille tragen"), ("safe-gloves", "Schutzhandschuhe tragen"), ("safe-ear", "Gehörschutz tragen"), ("safe-no-entry", "Zutritt verboten"), ("safe-no-fire", "Feuer verboten"), ("safe-no-smoking", "Rauchen verboten"), ("safe-first-aid", "Erste Hilfe"), ("safe-exit", "Notausgang"), ("safe-fire-extinguisher", "Feuerlöscher"), ("safe-stop", "Not-Halt")]),
    g("Sonstiges", false, &[("calendar", "Termin"), ("clock", "Zeit"), ("attach", "Anhang"), ("Mail", "E-Mail"), ("list", "Liste"), ("phone", "Telefon"), ("home", "Haus"), ("pencil", "Stift"), ("password", "Schlüssel"), ("encrypted", "Schloss"), ("money", "Geld"), ("bell", "Glocke"), ("pin", "Ort"), ("target", "Ziel"), ("trophy", "Pokal"), ("launch", "Rakete")]),
];

/// Alle Symbolnamen der Bibliothek.
pub fn icons() -> impl Iterator<Item = &'static str> {
    ICON_GROUPS.iter().flat_map(|g| g.icons.iter().map(|(n, _)| *n))
}

/// Gruppe eines Symbols.
pub fn icon_group(name: &str) -> Option<&'static IconGroup> {
    ICON_GROUPS.iter().find(|g| g.icons.iter().any(|(n, _)| *n == name))
}

/// Deutsche Bezeichnung eines Symbols.
pub fn icon_label(name: &str) -> Option<&'static str> {
    ICON_GROUPS.iter().flat_map(|g| g.icons.iter()).find(|(n, _)| *n == name).map(|(_, l)| *l)
}

/// Datum in gängiger Schreibweise erkennen und als JJJJ-MM-TT zurückgeben: 2026-12-30, 20261230,
/// 30.12.2026, 30.12.26, 30122026, 301226, 2026/12/30, 30/12/2026 oder 2026.12.30.
pub fn normalize_date(s: &str) -> Option<String> {
    ymd(s).map(|(y, m, d)| format!("{y:04}-{m:02}-{d:02}"))
}

/// Tag eines geschriebenen Datums (wie `more::day_number`), ohne den Umweg über den Text.
pub fn date_day(s: &str) -> Option<i64> {
    ymd(s).map(|(y, m, d)| crate::more::day_of(y as i64, m as i64, d as i64))
}

fn ymd(s: &str) -> Option<(i32, u32, u32)> {
    let s = s.trim();
    // so stehen Daten in der Datei: Ansichten fragen sie für jede Aufgabe in jedem Bild ab
    if let [y1, y2, y3, y4, b'-', m1, m2, b'-', d1, d2] = *s.as_bytes() {
        if [y1, y2, y3, y4, m1, m2, d1, d2].iter().all(u8::is_ascii_digit) {
            let n = |a: u8, b: u8| (a - b'0') as u32 * 10 + (b - b'0') as u32;
            let day = ((n(y1, y2) * 100 + n(y3, y4)) as i32, n(m1, m2), n(d1, d2));
            return valid_ymd(day.0, day.1, day.2).then_some(day);
        }
    }
    let (y, m, d): (i32, u32, u32) = if s.chars().all(|c| c.is_ascii_digit()) {
        // nur Ziffern: JJJJMMTT, sonst TTMMJJJJ; mit kurzem Jahr TTMMJJ
        if s.len() == 6 {
            return ymd(&format!("{}.{}.{}", &s[..2], &s[2..4], &s[4..]));
        }
        if s.len() != 8 {
            return None;
        }
        let n = |a: usize, b: usize| s[a..b].parse().ok();
        let year_first: i32 = s[..4].parse().ok()?;
        if (1900..=2200).contains(&year_first) && valid_ymd(year_first, n(4, 6)?, n(6, 8)?) {
            (year_first, n(4, 6)?, n(6, 8)?)
        } else {
            (s[4..].parse().ok()?, n(2, 4)?, n(0, 2)?)
        }
    } else {
        let parts: Vec<&str> = s.split(['-', '.', '/']).map(str::trim).filter(|x| !x.is_empty()).collect();
        let [a, b, c] = parts[..] else { return None };
        if a.len() == 4 {
            (a.parse().ok()?, b.parse().ok()?, c.parse().ok()?)
        } else {
            // TT.MM.JJ: zweistellige Jahre gehören ins 21. Jahrhundert
            let y: i32 = c.parse().ok()?;
            let y = if c.len() <= 2 { 2000 + y } else { y };
            (y, b.parse().ok()?, a.parse().ok()?)
        }
    };
    valid_ymd(y, m, d).then_some((y, m, d))
}

fn valid_ymd(y: i32, m: u32, d: u32) -> bool {
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => return false,
    };
    (1900..=2200).contains(&y) && (1..=days).contains(&d)
}

/// Höchste Verschachtelungstiefe. Layout, Dateiformate und Exporte arbeiten rekursiv und holen sich
/// über [`deep`] bei Bedarf mehr Stapel – die Grenze schützt nur vor unsinnig tiefen Dateien.
pub const MAX_DEPTH: usize = 10_000;

/// Führt einen rekursiven Schritt aus und vergrößert vorher den Stapel, wenn er knapp wird
/// (Hauptthread unter Windows: 1 MB). So bleiben Maps mit Tausenden Ebenen ohne Absturz.
/// Führt eine Arbeit, deren Rekursion nicht in eigener Hand liegt (JSON-Bäume), auf einem eigenen
/// großen Stapel aus – nur bei tiefen Maps; der Speicher wird lediglich reserviert.
pub fn deep_stack<R>(f: impl FnOnce() -> R) -> R {
    stacker::grow(512 * 1024 * 1024, f)
}

#[inline]
pub fn deep<R>(f: impl FnOnce() -> R) -> R {
    stacker::maybe_grow(256 * 1024, 4 * 1024 * 1024, f)
}

/// Grundschriftgröße je Ebene (Bildschirmpunkte); `font_scale` multipliziert sie.
pub fn base_font_size(depth: usize) -> f32 {
    match depth {
        0 => 22.0,
        1 => 16.0,
        _ => 14.0,
    }
}

/// Nächste Größe der Liste (`delta` > 0 größer, sonst kleiner), wie „Schrift vergrößern“ in
/// Word: über 72 geht es in Zehnern weiter, unter 8 Punkt für Punkt.
pub fn font_step(cur: f32, delta: i64) -> f32 {
    let mut v = cur;
    for _ in 0..delta.unsigned_abs().min(20) {
        v = if delta > 0 && v < 7.75 {
            (v + 0.25).floor() + 1.0
        } else if delta > 0 {
            FONT_SIZES.iter().copied().find(|&x| x > v + 0.25).unwrap_or_else(|| (((v + 0.25) / 10.0).floor() * 10.0 + 10.0).min(FONT_PT_MAX).max(v))
        } else if v > 80.25 {
            ((v - 0.25) / 10.0).floor() * 10.0
        } else {
            FONT_SIZES.iter().rev().copied().find(|&x| x < v - 0.25).unwrap_or_else(|| ((v - 0.25).ceil() - 1.0).max(FONT_PT_MIN).min(v))
        };
    }
    v
}

/// Freie Eingabe der Schriftgröße in Punkt (die Liste reicht von 8 bis 72).
pub const FONT_PT_MIN: f32 = 1.0;
pub const FONT_PT_MAX: f32 = 400.0;

/// Liest eine eingetippte Größe: „11,5“, „11.5“ oder „24 pt“. None = keine Zahl im Bereich.
pub fn parse_pt(s: &str) -> Option<f32> {
    let s = s.trim().to_lowercase();
    let s = s.trim_end_matches('.').trim_end_matches("pt").trim().replace(',', ".");
    s.parse::<f32>().ok().filter(|v| (FONT_PT_MIN..=FONT_PT_MAX).contains(v))
}

/// Bereich des Schriftfaktors: alles, was `FONT_PT_MIN`–`FONT_PT_MAX` auf irgendeiner Ebene
/// ergeben (kleinste Größe am zentralen Thema bis größte an einem Unterpunkt). Lesen und Setzen nutzen denselben Bereich,
/// sonst änderte Speichern und Öffnen die Größe.
pub const FONT_SCALE_MIN: f32 = FONT_PT_MIN / 22.0;

pub const FONT_SCALE_MAX: f32 = FONT_PT_MAX / 14.0;

/// Schriftgrößen der Auswahlliste, wie in Word.
pub const FONT_SIZES: [f32; 16] = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];

/// Ein Zeichen je Buchstabe: Dateinamen vom Mac und Text aus manchen PDFs setzen „ü“ aus „u“ und zwei
/// Punkten zusammen. So sähe es falsch aus, und weder Suche noch Rechtschreibung fänden das Wort.
pub fn composed(s: &str) -> std::borrow::Cow<'_, str> {
    use unicode_normalization::{is_nfc, UnicodeNormalization};
    if s.is_ascii() || is_nfc(s) { s.into() } else { s.nfc().collect::<String>().into() }
}

/// Entfernt Steuerzeichen, die in XML nicht erlaubt sind (aus Word/PowerPoint eingefügt).
/// Weicher Zeilenumbruch (U+000B) wird zum Zeilenumbruch, Tab bleibt.
pub fn clean_text(s: &str) -> String {
    let s = &*composed(s);
    if !s.chars().any(|c| ((c as u32) < 0x20 && c != '\n' && c != '\t') || matches!(c, '\u{fffe}' | '\u{ffff}')) {
        return s.to_string();
    }
    s.chars()
        .filter_map(|c| match c {
            '\u{b}' | '\u{c}' => Some('\n'),
            '\r' | '\u{fffe}' | '\u{ffff}' => None,
            c if (c as u32) < 0x20 && c != '\n' && c != '\t' => None,
            c => Some(c),
        })
        .collect()
}

#[cfg(test)]
mod date_tests {
    use super::normalize_date as n;

    #[test]
    fn date_spellings() {
        for t in ["2026-12-30", "20261230", "30.12.2026", "30.12.26", "30122026", "301226", "2026/12/30", "30/12/2026", "2026.12.30", " 2026-12-30 "] {
            assert_eq!(n(t).as_deref(), Some("2026-12-30"), "{t}");
        }
        assert_eq!(n("1.3.2026").as_deref(), Some("2026-03-01"));
        assert_eq!(n("2026-3-1").as_deref(), Some("2026-03-01"));
        for t in ["", "2026", "2026-13-01", "20261332", "202612", "31.02.2026", "gestern", "2026-12", "1.2.3.4", "202612301"] {
            assert_eq!(n(t), None, "{t}");
        }
    }
}
