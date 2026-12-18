//! Bedienungshilfe (F1): ausführliches Handbuch mit Inhaltsverzeichnis und Suche.
//! Die Texte stehen je Sprache in `assets/help/<code>.md` (siehe `assets/help/README.md`).

mod content;
mod view;
#[cfg(test)]
mod tests;

pub use content::chapters;

/// Zustand des Hilfefensters.
#[derive(Default)]
pub struct Manual {
    pub open: bool,
    /// Kennung des gezeigten Kapitels (`{#id}` in der Hilfedatei)
    pub chapter: String,
    /// Suchtext; leer zeigt das Kapitel
    pub query: String,
    /// Abschnitt, zu dem im nächsten Bild gerollt wird
    scroll_to: Option<String>,
    /// Inhalt beim Kapitelwechsel nach oben rollen
    scroll_top: bool,
    /// Fenster lag im letzten Bild ganz vorn
    pub on_top: bool,
}

impl Manual {
    /// Öffnet die Hilfe an einem Kapitel (oder am Anfang).
    pub fn show(&mut self, chapter: Option<&str>) {
        self.open = true;
        self.query.clear();
        let list = chapters();
        let id = chapter.filter(|c| list.iter().any(|x| x.id == *c)).or_else(|| list.first().map(|c| c.id.as_str()));
        self.go(id.unwrap_or_default(), None);
    }

    fn go(&mut self, chapter: &str, section: Option<String>) {
        self.chapter = chapter.to_string();
        self.scroll_to = section;
        self.scroll_top = self.scroll_to.is_none();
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
        2 => "format",
        3 => "gestalten",
        4 => "design",
        5 => "ansicht",
        6 => "folien",
        8 => "schriftkopf",
        _ => "start",
    }
}
