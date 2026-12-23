//! Direkt an einen Drucker senden, ohne Umweg über ein anderes Programm.
//!
//! | System | Weg |
//! |---|---|
//! | macOS, Linux | CUPS: `lpstat` nennt die Drucker, `lp` nimmt das PDF an |
//! | Windows | Druckwarteschlange über `winprint` (Windows.Data.Pdf, bleibt Vektor) |
//!
//! Vorher legt [`sheets`] jede Seite hochkant auf genau ein Blatt: Dann hängt das Ergebnis nicht
//! davon ab, wie ein Druckertreiber Querformat und fremde Papiergrößen behandelt.

#[cfg(unix)]
mod cups;
#[cfg(windows)]
mod windows;
pub mod sheets;

#[cfg(unix)]
use cups as system;
#[cfg(windows)]
use windows as system;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Printer {
    /// Name im System
    pub name: String,
    /// Name für Menschen
    pub label: String,
    pub default: bool,
    /// nimmt Aufträge an; `None` = das System sagt es nicht
    pub ready: Option<bool>,
}

/// Beidseitig bedrucken; die Kante bezieht sich auf das hochkant liegende Papier wie in Word.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sides {
    #[default]
    One,
    LongEdge,
    ShortEdge,
}

impl Sides {
    pub const ALL: [(Sides, &'static str); 3] = [(Sides::One, "Nein"), (Sides::LongEdge, "An langer Kante spiegeln"), (Sides::ShortEdge, "An kurzer Kante spiegeln")];

    pub fn name(self) -> &'static str {
        Sides::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
}

/// Wie eine Seite auf das Papier im Drucker kommt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fit {
    /// zu große Seiten verkleinern, kleine bleiben
    #[default]
    Shrink,
    /// verkleinern oder vergrößern, bis die Seite das Papier füllt
    Fill,
    /// Originalgröße; was übersteht, fehlt
    Actual,
}

impl Fit {
    pub const ALL: [(Fit, &'static str); 3] = [(Fit::Shrink, "Zu große Seiten verkleinern"), (Fit::Fill, "An das Papier anpassen"), (Fit::Actual, "Tatsächliche Größe")];

    pub fn name(self) -> &'static str {
        Fit::ALL.iter().find(|s| s.0 == self).map_or("", |s| s.1)
    }
}

/// Höchstzahl der Kopien eines Auftrags
pub const MAX_COPIES: u16 = 999;

#[derive(Clone, Debug)]
pub struct Job {
    pub printer: String,
    pub title: String,
    pub copies: u16,
    pub sides: Sides,
    /// Exemplar für Exemplar (1,2,3 1,2,3) statt jede Seite mehrfach (1,1 2,2 3,3)
    pub collate: bool,
    /// Farbe in Graustufen drucken
    pub grey: bool,
    /// Papier im Drucker (Kennung aus `page::PAPERS`); `None` = wie die Seiten, sonst A4
    pub paper: Option<String>,
    pub fit: Fit,
}

/// Alle Drucker, der Standarddrucker zuerst. Kann ein paar Sekunden dauern (Drucker im Netz).
pub fn printers() -> Result<Vec<Printer>, String> {
    let mut v = system::printers()?;
    v.sort_by_key(|p| (!p.default, p.label.to_lowercase()));
    Ok(v)
}

/// Sendet ein PDF an die Druckwarteschlange. Zurück kommt, wenn das System den Auftrag angenommen hat.
pub fn submit(pdf: &[u8], job: &Job) -> Result<(), String> {
    let (pdf, media) = sheets::prepare(pdf, job.paper.as_deref(), job.fit)?;
    let job = Job { copies: job.copies.clamp(1, MAX_COPIES), title: clean_title(&job.title), ..job.clone() };
    system::submit(&pdf, &job, &media)
}

/// Öffnet die Einstellungen, die das System für diesen Drucker anbietet.
pub fn properties(printer: &str) -> Result<(), String> {
    system::properties(printer)
}

/// Name des Auftrags in der Warteschlange: eine kurze Zeile.
fn clean_title(t: &str) -> String {
    let t: String = t.chars().map(|c| if c.is_control() { ' ' } else { c }).take(80).collect();
    let t = t.trim();
    if t.is_empty() { "Mindfrei".into() } else { t.to_string() }
}

#[cfg(test)]
mod tests;
