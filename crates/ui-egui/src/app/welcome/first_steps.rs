//! Zweite Seite der Startmindmap: Bedienung in Kürze.

use super::*;

/// Seite „Erste Schritte“: die wichtigsten Handgriffe.
pub(super) fn first_steps() -> Map {
    let mut m = Map::new("Mindfrei");
    let a = m.add_child(m.root, crate::i18n::tr("Loslegen"));
    for t in [
        crate::i18n::tr("Tab – Unterpunkt anlegen"),
        crate::i18n::tr("Enter – Nachbarpunkt anlegen"),
        crate::i18n::tr("Lostippen, F2 oder Doppelklick – Text ändern"),
        crate::i18n::tr("Leertaste – ein- und ausklappen"),
        crate::i18n::tr("Entf – Punkt löschen"),
    ] {
        m.add_child(a, t);
    }
    let b = m.add_child(m.root, crate::i18n::tr("Dateien"));
    for t in [
        crate::i18n::tr(".mm-Format, kompatibel mit Freeplane und FreeMind"),
        crate::i18n::tr("Export als Markdown, OPML und SVG"),
        &keys("⌘S speichern, ⌘O öffnen"),
    ] {
        m.add_child(b, t);
    }
    let c = m.add_child(m.root, crate::i18n::tr("Ansicht"));
    for t in [
        crate::i18n::tr("Mindmap, logisches Diagramm, Organigramm"),
        crate::i18n::tr("Themen: Papier, Nacht, Klar"),
        crate::i18n::tr("Ansicht › Gantt zeigt den Zeitplan der Seite „Projekt“"),
        &keys("⌘ + Mausrad zoomen, Fläche ziehen verschiebt"),
    ] {
        m.add_child(c, t);
    }
    let d = m.add_child(m.root, crate::i18n::tr("Gestalten"));
    let h = m.add_child(d, crate::i18n::tr("Markierungen in Farbe"));
    m.nodes[h].background = Some("#f7dcdc".into());
    let n = m.add_child(d, crate::i18n::tr("Notizen an jedem Punkt"));
    m.nodes[n].note = crate::i18n::tr("Notizen erscheinen beim Darüberfahren und im Eigenschaften-Feld.").into();
    let l = m.add_child(d, crate::i18n::tr("Klick auf das Link-Zeichen öffnet den Link"));
    m.nodes[l].link = Some("https://github.com/pjlabsdev/Mindfrei".into());
    m.add_child(d, crate::i18n::tr("Punkte per Ziehen umhängen"));
    m
}
