//! Geht ein Befehl gerade, und wenn nicht, warum? Eine Antwort für Menüband, Schnellzugriff,
//! Rechtsklick, Tasten, Befehlssuche und die Menüleiste des Mac: Der Grund steht im Infotext der
//! ausgegrauten Schaltfläche und im Hinweis nach dem Klick (`notice.rs`).

use super::*;
use mindfrei_core::look::ArrowLook;

mod objects;

/// Gründe, die an mehreren Stellen vorkommen
pub(super) const NO_TOPIC: &str = "Es ist nichts ausgewählt. Zuerst einen Punkt anklicken.";
pub(super) const NO_RELATION: &str = "Zuerst eine Beziehung auswählen";
pub(super) const NO_TABLE: &str = "Dafür zuerst eine Tabelle auswählen";
pub(super) const NO_PICTURE: &str = "Zuerst einen Punkt mit Bild auswählen";
pub(super) const NO_FIELD: &str = "Dafür zuerst ein Feld des Schriftkopfs auswählen";
pub(super) const FIELDS_FULL: &str = "Der Schriftkopf hat schon so viele Felder, wie er haben kann";
pub(super) const LAST_FIELD: &str = "Ein Feld muss bleiben. „Anzeigen“ blendet den ganzen Schriftkopf aus.";
pub(super) const FIELD_FIRST: &str = "Das Feld steht schon an erster Stelle";
pub(super) const FIELD_LAST: &str = "Das Feld steht schon an letzter Stelle";
pub(super) const NO_PAPER: &str = "Dafür zuerst eine Papiergröße wählen (Papierformat › Papier)";
pub(super) const NORM_ONLY: &str = "Die Feldeinteilung gibt es nur beim Normrahmen (ISO 5457)";
pub(super) const FITTED: &str = "Eingepasst folgt das Blatt immer der Map. Zuerst einen festen Maßstab wählen.";
pub(super) const NOT_FIXED: &str = "Zuerst „Blatt fixieren“ einschalten";
pub(super) const NO_COMMENT: &str = "Die Map hat keine Kommentare.";
pub(super) const NO_SCRIPT: &str = "In Tabellenzellen gibt es kein Hoch- und Tiefstellen";
const WHOLE_TOPIC: &str = "Das gilt für den ganzen Punkt, nicht für einzelne Zellen. Esc wählt den Punkt aus.";
pub(super) const NO_NAME: &str = "Zuerst einen Namen eingeben";
pub(super) const UNDER: &str = "Zuerst das Kästchen darüber einschalten";
pub(super) const NO_KIDS: &str = "Der Punkt hat keine Unterpunkte";
pub(super) const ONE_ONLY: &str = "Das geht nur mit einem einzelnen Punkt, gerade sind mehrere ausgewählt";
pub(super) const LOCKED: &str = "Das Thema ist gesperrt (Start › Sperren hebt es auf)";
pub(super) const NO_PREV: &str = "Darüber steht kein Nachbarpunkt, unter den der Punkt rücken könnte";
pub(super) const NO_LINK: &str = "Der Punkt hat keinen Link";
pub(super) const NO_FORMAT: &str = "Zuerst ein Format kopieren (⇧⌘C)";
pub(super) const NOT_SAVED: &str = "Die Mindmap ist noch nicht gespeichert";
pub(super) const SEVERAL: &str = "Zum Zusammenführen mehrere Themen auswählen (⌘-Klick)";
pub(super) const TWO: &str = "Genau zwei Themen auswählen (⌘-Klick)";
pub(super) const TOP_LEVEL: &str = "Der Punkt hängt schon direkt am zentralen Thema";
const FREE_TOPIC: &str = "Freie Themen haben keine Reihenfolge, sie lassen sich mit der Maus verschieben";
const CENTRE_SIBLING: &str = "Das zentrale Thema hat keine Nachbarpunkte. „Unterpunkt“ legt einen neuen Hauptast an.";
const CENTRE_STAYS: &str = "Das zentrale Thema steht immer in der Mitte und hat keine Reihenfolge";

/// Arbeitet der Befehl am ausgewählten Punkt? Dann braucht er einen.
fn needs_topic(id: &str) -> bool {
    // legen selbst etwas an, gelten der ganzen Map oder suchen sich ihr Ziel
    const FREE: [&str; 12] = [
        "node.main", "node.floating", "node.home", "node.sticky", "node.tableEdit", "dialog.mapLook", "dialog.zoom", "dialog.gantt",
        "font.allBigger", "font.allSmaller", "comment.deleteAll", "edit.addMultiple",
    ];
    const ALSO: [&str; 20] = [
        "edit.cut", "edit.copy", "edit.duplicate", "view.selection", "view.focus", "arrow.start", "slide.add", "task.milestone", "task.unlink",
        "comment.delete", "comment.deleteTopic", "select.sameLevel", "select.nextLevel", "select.sameType", "select.branch", "select.invert",
        "menu.copy", "menu.lineSpacing", "menu.arrange", "line.reset",
    ];
    const MENUS: [&str; 14] = [
        "menu.font", "menu.fontSize", "menu.case", "menu.highlight", "menu.fontColor", "menu.topicStyles", "menu.contents", "menu.icons", "menu.shape",
        "menu.border", "menu.fill", "menu.topicSize", "menu.branchLine", "menu.branchColor",
    ];
    !FREE.contains(&id)
        && (ALSO.contains(&id) || MENUS.contains(&id) || ["node.", "format.", "align.", "font.", "image.", "edit.copy.", "dialog.", "task.progress."].iter().any(|p| id.starts_with(p)))
        && !id.starts_with("node.alignFree.")
}

/// Name eines Befehls für Hinweise: wie in der Befehlssuche, sonst wie im Kern.
pub(super) fn name_of(id: &str) -> Option<&'static str> {
    let core = || mindfrei_core::engine::find_command(id).map(|c| c.label);
    chrome::label_of(id).or_else(|| quick::menu_of(id).map(|m| m.0)).or_else(core)
}

impl Mindfrei {
    /// Geht der Befehl gerade? Befehle ohne Bedingung gehen immer.
    pub(super) fn gate(&self, id: &str) -> Gate {
        if self.nothing_selected() && needs_topic(id) {
            return Gate::closed(NO_TOPIC);
        }
        if let Some(g) = self.object_gate(id) {
            return g;
        }
        let m = &self.s.map;
        let sel = self.s.sel;
        let n = &m.nodes[sel];
        // mehrere ausgewählt: es genügt, wenn der Befehl für einen davon geht
        let one = self.multi.is_empty();
        let centre = one && sel == m.root;
        match id {
            "edit.undo" => gate(!self.s.undo.is_empty(), "Es gibt nichts rückgängig zu machen"),
            "edit.redo" => gate(!self.s.redo.is_empty(), "Es gibt nichts zu wiederholen"),
            "edit.cut" => gate(!centre || self.cell_cursor().is_some(), "Das zentrale Thema lässt sich nicht ausschneiden"),
            "node.delete" => gate(!centre, "Das zentrale Thema lässt sich nicht löschen"),
            "edit.duplicate" => gate(!centre, "Das zentrale Thema lässt sich nicht duplizieren"),
            "node.sibling" | "node.before" => gate(sel != m.root, CENTRE_SIBLING),
            "node.parent" => gate(sel != m.root, "Über dem zentralen Thema gibt es keine weitere Ebene"),
            "node.up" | "node.moveTop" => gate(!centre, CENTRE_STAYS).and(self.in_order(), FREE_TOPIC).and(!one || self.place(sel).is_none_or(|p| p.0 > 0), "Der Punkt steht schon an erster Stelle"),
            "node.down" | "node.moveBottom" => gate(!centre, CENTRE_STAYS).and(self.in_order(), FREE_TOPIC).and(!one || self.place(sel).is_none_or(|p| p.0 + 1 < p.1), "Der Punkt steht schon an letzter Stelle"),
            "node.outdent" => gate(!centre, "Das zentrale Thema steht schon ganz oben").and(self.targets().iter().any(|&i| m.depth(i) > 1), TOP_LEVEL),
            "node.indent" => gate(!centre, CENTRE_STAYS).and(self.targets().iter().any(|&i| self.place(i).is_some_and(|p| p.0 > 0)), NO_PREV),
            "node.makeMain" => gate(one, ONE_ONLY)
                .and(sel != m.root, "Das zentrale Thema kann kein Hauptast werden")
                .and(self.s.can(id), "Der Punkt ist schon ein Hauptast"),
            "node.fold" => gate(!centre, "Das zentrale Thema lässt sich nicht einklappen").and(self.foldable().next().is_some(), NO_KIDS),
            "select.nextLevel" => gate(self.targets().iter().any(|&i| !m.nodes[i].children.is_empty()), NO_KIDS),
            "node.openLink" => gate(n.link.is_some(), NO_LINK),
            "node.sortChildren" => gate(self.targets().iter().any(|&i| m.nodes[i].children.len() > 1), "Der Punkt hat keine Unterpunkte, die sich sortieren lassen"),
            "node.summary" => gate(self.targets().iter().any(|&i| !m.nodes[i].children.is_empty() || m.nodes[i].summary.is_some()), "Der Punkt hat keine Unterpunkte, die sich zusammenfassen lassen"),
            "node.split" => gate(!centre, "Das zentrale Thema lässt sich nicht teilen").and(
                self.targets().iter().any(|&i| i != m.root && m.nodes[i].text.lines().filter(|l| !l.trim().is_empty()).count() > 1),
                "Der Text hat nur eine Zeile. Zum Teilen mehrere Zeilen schreiben (Umschalt+Enter).",
            ),
            "node.merge" => gate(!one, SEVERAL),
            "node.linkBoth" => gate(self.targets().len() == 2, TWO),
            "node.attach" => gate(self.targets().iter().any(|&i| m.nodes[i].free.is_some()), "Der Punkt ist kein freies Thema"),
            "node.detach" => gate(!centre, "Das zentrale Thema lässt sich nicht lösen").and(self.targets().iter().any(|&i| i != m.root && m.nodes[i].free.is_none()), "Der Punkt ist schon ein freies Thema"),
            "node.clearIcons" => gate(self.targets().iter().any(|&i| !m.nodes[i].icons.is_empty()), "Der Punkt hat keine Symbole"),
            "node.resetPosition" => gate(self.moved(false), "Der Punkt liegt schon an seiner üblichen Stelle"),
            "line.reset" => gate(self.bent(false), "Die Linie ist nicht von Hand gebogen"),
            "layout.balance" => gate(m.style.layout.two_sided(), "Das geht nur, wenn die Äste auf beiden Seiten der Mitte liegen"),
            "format.paste" => gate(self.format_clip.is_some(), NO_FORMAT),
            "format.branchColor" | "menu.branchColor" => gate(self.targets().iter().any(|&i| m.depth(i) >= 1), "Das zentrale Thema hat keine Astlinie"),
            _ if id.starts_with("format.script.") => gate(self.cell_cursor().is_none(), NO_SCRIPT)
                .and(self.targets().iter().any(|&i| crate::more::scriptable(&m.nodes[i].text)), "Im Text steht nichts, was sich hoch- oder tiefstellen lässt. Das geht mit Ziffern und + − = ( )."),
            "menu.lineSpacing" | "menu.topicStyles" => gate(self.cell_cursor().is_none(), WHOLE_TOPIC),
            _ if id.starts_with("format.style.") || id.starts_with("format.lineSpacing.") => gate(self.cell_cursor().is_none(), WHOLE_TOPIC),
            "view.collapseAll" => gate(self.branches().next().is_some(), "Die Map hat keine Äste zum Einklappen").and(self.branches().any(|n| !n.folded), "Alle Äste sind schon eingeklappt"),
            "view.expandAll" => gate(m.nodes.iter().any(|n| n.alive && n.folded), "Alle Äste sind schon ausgeklappt"),
            _ if id.starts_with("node.alignFree.") => gate(self.targets().iter().filter(|&&i| m.nodes[i].free.is_some()).count() >= 2, "Dafür mindestens zwei freie Themen auswählen"),
            "view.selection" => gate(self.view == View::Map, "Das geht nur in der Ansicht Mindmap"),
            _ if zoom::ZOOM.contains(&id) => gate(self.view_zoom().is_some(), "Diese Ansicht hat keinen Zoom. Er wirkt in den Ansichten Mindmap und Gantt."),
            "view.focus" => gate(self.view_root.is_some() || sel != m.root, "Das zentrale Thema zeigt schon die ganze Map. Für den Fokus einen anderen Punkt auswählen."),
            "find.next" | "find.prev" => gate(!self.search.trim().is_empty(), "Zuerst mit „Suchen“ einen Text eingeben").and(!self.hits.is_empty(), "Der gesuchte Text kommt in der Map nicht vor"),
            "comment.prev" | "comment.next" | "comment.deleteAll" => gate(m.nodes.iter().any(|n| n.alive && !n.comments().is_empty()), NO_COMMENT),
            "comment.delete" | "comment.deleteTopic" => gate(!n.comments().is_empty(), "Der Punkt hat keinen Kommentar"),
            "grid.align" => gate(!self.nothing_selected(), NO_TOPIC).and(self.targets().iter().any(|&i| i != m.root), "Das zentrale Thema bestimmt das Raster, ausrichten lassen sich nur die übrigen Punkte"),
            "slide.clear" => gate(!mindfrei_core::slides::slides(m).is_empty(), "Es gibt keine eigenen Folien. Die Präsentation folgt gerade der Map."),
            "file.recent" => gate(self.beh.recent_on, "Die Liste ist ausgeschaltet (Datei › Einstellungen › Anzeige)"),
            "file.embedImages" => gate(self.linked_pictures(), "Die Map hat keine verknüpften Bilder, alle sind schon eingebettet"),
            "file.reveal" | "file.copyPath" | "file.versions" | "file.backup" => gate(self.s.path.is_some(), NOT_SAVED),
            "page.next" | "page.prev" | "page.delete" => gate(m.page_count() > 1, "Die Datei hat nur diese eine Seite"),
            "task.dropPlan" => gate(m.nodes.iter().any(|n| n.alive && n.prop(crate::model::P_BASELINE).is_some()), "Es ist kein Plan festgehalten"),
            "task.unlink" => gate(self.targets().iter().any(|&i| m.nodes[i].prop(crate::model::P_AFTER).is_some_and(|v| !v.trim().is_empty())), "Der Punkt hat keine Verknüpfung zu einem Vorgänger"),
            "task.milestone" => gate(!centre, "Das zentrale Thema kann keine Aufgabe sein"),
            _ => Gate::OPEN,
        }
    }

    /// Kann der Befehl gerade etwas tun?
    pub(super) fn command_enabled(&self, id: &str) -> bool {
        self.gate(id).open()
    }

    /// Geht der Befehl nicht, erscheint der Grund als Hinweis; Ergebnis: ob er geht.
    pub(super) fn allowed(&mut self, id: &str) -> bool {
        let g = self.gate(id);
        if let Some(why) = g.reason() {
            self.refuse(name_of(id), why);
        }
        g.open()
    }

    /// Stelle unter den Nachbarpunkten, so wie man sie sieht, und deren Zahl
    fn place(&self, id: NodeId) -> Option<(usize, usize)> {
        let row = self.row(id);
        Some((row.iter().position(|&c| c == id)?, row.len()))
    }

    /// Hat einer der ausgewählten Punkte einen Platz in einer Reihe? Freie Themen haben in der
    /// Zeichnung keinen.
    fn in_order(&self) -> bool {
        self.view != View::Map || self.targets().iter().any(|&i| self.s.map.nodes[i].free.is_none())
    }

    /// Alle Punkte mit Unterpunkten außer dem zentralen Thema
    fn branches(&self) -> impl Iterator<Item = &crate::model::Node> + '_ {
        let root = self.s.map.root;
        self.s.map.nodes.iter().enumerate().filter(move |(i, n)| n.alive && *i != root && !n.children.is_empty()).map(|(_, n)| n)
    }

    /// Ausgewählte Punkte, die sich ein- oder ausklappen lassen
    pub(super) fn foldable(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.targets().into_iter().filter(|&i| i != self.s.map.root && !self.s.map.nodes[i].children.is_empty())
    }

    /// Liegt `id` in einem der ausgewählten Teilbäume?
    fn in_selection(&self, id: NodeId) -> bool {
        self.targets().into_iter().any(|t| t == id || self.s.map.is_ancestor(t, id))
    }

    /// Ist der ausgewählte Teilbaum (`all`: die ganze Map) frei verschoben?
    pub(super) fn moved(&self, all: bool) -> bool {
        let m = &self.s.map;
        (all || self.in_selection(m.root)) && m.shift() != (0.0, 0.0) || m.nodes.iter().enumerate().any(|(i, n)| n.alive && n.offset.is_some() && (all || self.in_selection(i)))
    }

    /// Ist eine Linie des ausgewählten Teilbaums (`all`: der ganzen Map) oder die ausgewählte
    /// Beziehung von Hand gebogen?
    pub(super) fn bent(&self, all: bool) -> bool {
        let m = &self.s.map;
        if let Some(i) = self.picked_arrow().filter(|_| !all) {
            return m.arrows[i].bend.is_some();
        }
        let near = |i: NodeId| all || self.in_selection(i);
        m.nodes.iter().enumerate().any(|(i, n)| n.alive && n.bend.is_some() && near(i)) || m.arrows.iter().any(|a| a.bend.is_some() && (near(a.from) || near(a.to)))
    }

    /// Gibt es Bilder, die nur als Verweis auf eine Datei in der Map stehen (auf allen Seiten)?
    fn linked_pictures(&self) -> bool {
        let linked = |m: &Map| m.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(objects::linked));
        linked(&self.s.map) || self.s.map.pages.iter().any(|p| linked(&p.map))
    }
}
