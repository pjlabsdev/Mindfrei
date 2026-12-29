//! Vorlagen für neue Mindmaps: nach Kategorien geordnet, jede mit eigener Anordnung, passendem
//! Design und ausgearbeitetem Inhalt. Alle Inhalte sind eigene Texte.
//!
//! Der Inhalt steht als eingerückter Text (siehe [`outline`]); die deutschen Texte sind zugleich die
//! Schlüssel der Übersetzung, [`localize`] setzt sie in der Sprache der Oberfläche ein.

use crate::model::{LayoutKind, Map};
use LayoutKind as L;

mod analysis;
mod basics;
mod it;
mod learning;
mod meeting;
mod outline;
pub mod own;
mod personal;
mod project;
#[cfg(test)]
mod tests;

/// Eine Vorlage für „Neu“.
pub struct Template {
    pub name: &'static str,
    pub desc: &'static str,
    /// Kategorie (siehe [`CATEGORIES`])
    pub category: &'static str,
    pub layout: LayoutKind,
    /// Name der Designvorlage; leer = Gestaltung ohne Design
    pub design: &'static str,
    /// Inhalt als eingerückter Text
    outline: &'static str,
}

/// Kategorien der Vorlagengalerie in dieser Reihenfolge.
pub const CATEGORIES: [&str; 7] = ["Grundlagen", "Lernen", "Besprechung", "Projekt", "Analyse", "IT", "Persönlich"];

const fn t(name: &'static str, desc: &'static str, category: &'static str, layout: LayoutKind, design: &'static str, outline: &'static str) -> Template {
    Template { name, desc, category, layout, design, outline }
}

/// Alle Vorlagen. Jede behält ihre Nummer (Befehl `file.new` mit `template`), neue kommen ans Ende.
pub const TEMPLATES: &[Template] = &[
    basics::BLANK,
    project::PROJECT,
    meeting::MEETING,
    analysis::SWOT,
    analysis::DECISION,
    personal::WEEK,
    learning::BOOK,
    analysis::FISHBONE,
    project::SCHEDULE,
    basics::ORG_CHART,
    basics::LOGIC,
    basics::TREE,
    basics::BRACE,
    basics::TIMELINE,
    basics::MATRIX,
    learning::READING_NOTES,
    learning::EXAM,
    learning::TALK,
    learning::VOCABULARY,
    meeting::MINUTES,
    meeting::WORKSHOP,
    meeting::RETROSPECTIVE,
    project::STATUS,
    project::PACKAGES,
    project::EVENT,
    analysis::EISENHOWER,
    analysis::PEST,
    analysis::HATS,
    analysis::FIVE_WHYS,
    analysis::COMPETITORS,
    it::ARCHITECTURE,
    it::BUG,
    it::REQUIREMENTS,
    personal::TRAVEL,
    personal::GOALS,
    personal::RESUME,
    project::OBJECTIVES,
    analysis::BUSINESS_MODEL,
    analysis::JOURNEY,
    it::RELEASE,
    personal::BUDGET,
    personal::MOVING,
    personal::FARM,
];

/// Die Vorlage `i` als fertige Map; Termine zählen ab dem nächsten Montag.
pub fn template(i: usize) -> Map {
    template_on(i, crate::model::today_day())
}

/// Wie [`template`], als wäre heute der Tag `today`.
pub fn template_on(i: usize, today: i64) -> Map {
    let tp = &TEMPLATES[i.min(TEMPLATES.len() - 1)];
    let mut m = outline::build(tp.outline, today);
    if let Some(d) = crate::edraw::design_named(tp.design) {
        m.style.set_design(d);
    }
    m.style.layout = tp.layout;
    if tp.layout.two_sided() {
        m.balance();
    }
    m
}

/// Setzt alle Texte der Vorlage in eine andere Sprache: Punkte, Notizen, Tabellen, Beschriftungen.
pub fn localize(m: &mut Map, tr: impl Fn(&str) -> String) {
    for n in m.nodes.iter_mut() {
        n.text = tr(&n.text);
        if !n.note.is_empty() {
            n.note = tr(&n.note);
        }
        for s in [&mut n.callout, &mut n.summary].into_iter().flatten() {
            *s = tr(s);
        }
        for cell in n.table.iter_mut().flatten().flatten() {
            *cell = tr(cell);
        }
    }
    for a in m.arrows.iter_mut().filter(|a| !a.label.is_empty()) {
        a.label = tr(&a.label);
    }
}

/// Alle Texte der Map, die [`localize`] übersetzt.
pub fn texts(m: &Map) -> Vec<String> {
    let seen = std::cell::RefCell::new(Vec::new());
    localize(&mut m.clone(), |s| {
        seen.borrow_mut().push(s.to_string());
        s.to_string()
    });
    seen.into_inner()
}
