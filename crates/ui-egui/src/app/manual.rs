//! Bedienungshilfe (F1): Hilfebereich rechts wie in Office, mit Startseite, Themen, Suche und Zurück.
//! Die Texte stehen je Sprache in `assets/help/<code>.md` (siehe `assets/help/README.md`).

mod article;
mod content;
mod view;
#[cfg(test)]
mod tests;

pub use content::chapters;

/// Zustand des Hilfebereichs.
#[derive(Default)]
pub struct Manual {
    pub open: bool,
    /// Kennung des gezeigten Kapitels (`{#id}` in der Hilfedatei); leer = Startseite
    pub chapter: String,
    /// zuvor gezeigte Seiten (für „Zurück“)
    history: Vec<String>,
    /// Suchfeld im nächsten Bild fokussieren
    focus_search: bool,
    /// Suchtext; leer zeigt das Kapitel
    pub query: String,
    /// Abschnitt, zu dem im nächsten Bild gerollt wird
    scroll_to: Option<String>,
    /// Inhalt beim Kapitelwechsel nach oben rollen
    scroll_top: bool,
    /// Suchfeld hat den Fokus oder der Mauszeiger liegt über der Hilfe: Esc gehört ihr
    pub on_top: bool,
}

impl Manual {
    /// Öffnet die Hilfe an einem Kapitel (oder auf der Startseite).
    pub fn show(&mut self, chapter: Option<&str>) {
        let list = chapters();
        let id = chapter.filter(|c| list.iter().any(|x| x.id == *c)).unwrap_or_default();
        if !self.open {
            // frisch geöffnet: „Zurück“ führt zur Startseite
            self.history = if id.is_empty() { Vec::new() } else { vec![String::new()] };
            self.chapter = id.to_string();
            self.scroll_to = None;
            self.scroll_top = true;
        } else {
            self.go(id, None);
        }
        self.open = true;
        self.focus_search = true;
        self.query.clear();
    }

    pub fn go(&mut self, chapter: &str, section: Option<String>) {
        if self.chapter != chapter {
            let prev = std::mem::replace(&mut self.chapter, chapter.to_string());
            self.history.push(prev);
        }
        self.scroll_to = section;
        self.scroll_top = self.scroll_to.is_none();
    }

    /// Zur Startseite mit allen Themen.
    pub fn home(&mut self) {
        self.query.clear();
        self.go("", None);
    }

    /// Eine Seite zurück.
    pub fn back(&mut self) {
        if let Some(prev) = self.history.pop() {
            self.query.clear();
            self.chapter = prev;
            self.scroll_to = None;
            self.scroll_top = true;
        }
    }
}

/// Kapitel, das zur gerade sichtbaren Stelle der App passt (F1 hilft dort, wo man ist).
pub fn chapter_for(tab: usize, view: super::View, backstage: bool) -> &'static str {
    use super::View;
    if backstage {
        return "dateien";
    }
    match view {
        View::Outline | View::Gantt | View::Brainstorm | View::Kanban => return "ansichten",
        _ => {}
    }
    match tab {
        0 => "bearbeiten",
        1 => "inhalte",
        2 => "design",
        3 => "gestalten",
        4 => "suchen",
        super::ribbon::GA_TAB => "ansichten",
        5 => "ansicht",
        super::ribbon::DATA_TAB => "daten",
        6 => "folien",
        super::ribbon::TB_TAB => "schriftkopf",
        super::ribbon::PT_TAB => "format",
        super::ribbon::LN_TAB | super::ribbon::IM_TAB | super::ribbon::TD_TAB | super::ribbon::TL_TAB => "inhalte",
        super::ribbon::PP_TAB | super::ribbon::GR_TAB => "design",
        _ => "start",
    }
}
