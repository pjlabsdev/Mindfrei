//! Ansichten und Bestandteile, die sich für Export und Druck wählen lassen.

/// Ansicht der Map, die gezeichnet wird.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Map,
    Gantt,
    Outline,
    Kanban,
    Brainstorm,
    /// eigene Folien, sonst die automatische Folge
    Slides,
    /// Notizen, Kommentare, Links und Anhänge im Wortlaut (auf der Map stehen dafür nur Symbole)
    Details,
    /// alle Ansichten nacheinander
    All,
}

impl View {
    pub const ALL: [(View, &'static str, &'static str); 8] = [
        (View::All, "all", "Alles (alle Ansichten)"),
        (View::Map, "map", "Mindmap"),
        (View::Gantt, "gantt", "Gantt-Diagramm"),
        (View::Outline, "outline", "Gliederung"),
        (View::Kanban, "kanban", "Kanban-Tafel"),
        (View::Brainstorm, "brainstorm", "Brainstorming"),
        (View::Slides, "slides", "Folien"),
        (View::Details, "details", "Notizen und Details"),
    ];
    /// Einzelne Ansichten in der Reihenfolge, in der „Alles“ sie ausgibt.
    pub const SINGLE: [View; 7] = [View::Map, View::Outline, View::Details, View::Gantt, View::Kanban, View::Brainstorm, View::Slides];
    pub fn parse(s: &str) -> Option<View> {
        View::ALL.iter().find(|v| v.1 == s).map(|v| v.0)
    }
    pub fn name(self) -> &'static str {
        View::ALL.iter().find(|v| v.0 == self).map_or("", |v| v.2)
    }
}

/// Bestandteile der Punkte, die sich weglassen lassen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Notes,
    Comments,
    Tasks,
    Tags,
    Links,
    Attachments,
    Icons,
    Images,
    Callouts,
    Relations,
}

impl Part {
    pub const ALL: [(Part, &'static str, &'static str); 10] = [
        (Part::Notes, "notes", "Notizen"),
        (Part::Comments, "comments", "Kommentare"),
        (Part::Tasks, "tasks", "Aufgaben"),
        (Part::Tags, "tags", "Tags"),
        (Part::Links, "links", "Links"),
        (Part::Attachments, "attachments", "Anhänge"),
        (Part::Icons, "icons", "Symbole"),
        (Part::Images, "images", "Bilder"),
        (Part::Callouts, "callouts", "Callouts"),
        (Part::Relations, "relations", "Beziehungen"),
    ];
    pub fn parse(s: &str) -> Option<Part> {
        Part::ALL.iter().find(|p| p.1 == s).map(|p| p.0)
    }
}
