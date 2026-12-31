//! Geht ein Befehl gerade, und wenn nicht, warum? Eine Antwort für Menüband, Schnellzugriff,
//! Rechtsklick, Tasten, Befehlssuche und die Menüleiste des Mac: Der Grund steht im Infotext der
//! ausgegrauten Schaltfläche und im Hinweis nach dem Klick (`notice.rs`).

use super::*;
use mindfrei_core::look::ArrowLook;

mod lines;
mod objects;
pub(super) use objects::linked;

/// Gründe, die an mehreren Stellen vorkommen
pub(super) const MAP_ONLY: &str = "Das geht nur in der Ansicht Mindmap";
const FOLDS: &str = "Äste klappen nur in den Ansichten Mindmap und Gliederung ein und aus";
pub(super) const NO_TOPIC: &str = "Es ist nichts ausgewählt. Zuerst einen Punkt anklicken.";
const ONLY_RELATION: &str = "Ausgewählt ist eine Beziehung. Zuerst einen Punkt anklicken.";
pub(super) const NO_RELATION: &str = "Zuerst eine Beziehung auswählen";
pub(super) const NO_TABLE: &str = "Dafür zuerst eine Tabelle auswählen";
pub(super) const NO_PICTURE: &str = "Zuerst einen Punkt mit Bild auswählen";
pub(super) const NO_FIELD: &str = "Dafür zuerst ein Feld des Schriftkopfs auswählen";
pub(super) const FIELDS_FULL: &str = "Der Schriftkopf hat schon so viele Felder, wie er haben kann";
pub(super) const LAST_FIELD: &str = "Ein Feld muss bleiben. „Anzeigen“ blendet den ganzen Schriftkopf aus.";
pub(super) const FIELD_FIRST: &str = "Das Feld steht schon an erster Stelle";
pub(super) const FIELD_LAST: &str = "Das Feld steht schon an letzter Stelle";
pub(super) const NO_PAPER: &str = "Dafür zuerst eine Papiergröße wählen (Papierformat › Papier)";
pub(super) const FIXED_LOOK: &str = "Die Designvorlage bestimmt das Papier: Sie sieht hell wie dunkel so aus wie gedruckt.";
pub(super) const NORM_ONLY: &str = "Die Feldeinteilung gibt es nur beim Normrahmen (ISO 5457)";
pub(super) const FITTED: &str = "Eingepasst folgt das Blatt immer der Map. Zuerst einen festen Maßstab wählen.";
pub(super) const NOT_FIXED: &str = "Zuerst „Blatt fixieren“ einschalten";
pub(super) const NO_CHANGE: &str = "Es gibt keine offenen Änderungen. Zuerst „Änderungen nachverfolgen“ einschalten.";
const MARKUP_VIEWS: &str = "Markierungen zeigen nur die Ansichten Mindmap und Gliederung";
pub(super) const NO_COMMENT: &str = "Die Map hat keine Kommentare.";
const NO_TOPIC_COMMENT: &str = "Der Punkt hat keinen Kommentar";
pub(super) const THREAD_CLOSED: &str = "Der Thread ist aufgelöst. Zuerst erneut öffnen.";
pub(super) const NO_SCRIPT: &str = "In Tabellenzellen gibt es kein Hoch- und Tiefstellen";
pub(super) const NO_SPACING: &str = "In Tabellenzellen gibt es keinen eigenen Zeichenabstand";
pub(super) const NO_CAPS: &str = "In Tabellenzellen gibt es keine Kapitälchen und Großbuchstaben";
pub(super) const ONE_LINE: &str = "In Tabellenzellen gibt es nur die einfache Linie";
pub(super) const NOTHING_TO_SCRIPT: &str = "Im Text steht nichts, was sich hoch- oder tiefstellen lässt. Das geht mit Ziffern und + − = ( ).";
const WHOLE_TOPIC: &str = "Das gilt für den ganzen Punkt, nicht für einzelne Zellen. Esc wählt den Punkt aus.";
pub(super) const NO_NAME: &str = "Zuerst einen Namen eingeben";
pub(super) const UNDER: &str = "Zuerst das Kästchen darüber einschalten";
pub(super) const NO_KIDS: &str = "Der Punkt hat keine Unterpunkte";
pub(super) const ONE_ONLY: &str = "Das geht nur mit einem einzelnen Punkt, gerade sind mehrere ausgewählt";
pub(super) const LOCKED: &str = "Das Thema ist gesperrt (Überprüfen › Schützen hebt es auf)";
pub(super) const NO_PREV: &str = "Darüber steht kein Nachbarpunkt, unter den der Punkt rücken könnte";
pub(super) const BIGGEST: &str = "Die Schrift hat schon die größte Stufe";
pub(super) const SMALLEST: &str = "Die Schrift hat schon die kleinste Stufe";
pub(super) const PLAIN: &str = "Der Text hat keine eigene Formatierung";
pub(super) const NO_LINK: &str = "Der Punkt hat keinen Link";
pub(super) const NO_FORMAT: &str = "Zuerst ein Format kopieren (⇧⌘C)";
pub(super) const NOT_SAVED: &str = "Die Mindmap ist noch nicht gespeichert";
pub(super) const SEVERAL: &str = "Zum Zusammenführen mehrere Themen auswählen (⌘-Klick)";
pub(super) const TWO: &str = "Genau zwei Themen auswählen (⌘-Klick)";
pub(super) const TOP_LEVEL: &str = "Der Punkt hängt schon direkt am zentralen Thema";
const FREE_TOPIC: &str = "Freie Themen haben keine Reihenfolge, sie lassen sich mit der Maus verschieben";
const CENTRE_SIBLING: &str = "Das zentrale Thema hat keine Nachbarpunkte. „Unterpunkt“ legt einen neuen Hauptast an.";
const NO_BRANCH: &str = "Das zentrale Thema hat keine Astlinie";
const CENTRE_STAYS: &str = "Das zentrale Thema steht immer in der Mitte und hat keine Reihenfolge";

/// Steht auf dieser Seite ein Kommentar?
fn commented(m: &crate::model::Map) -> bool {
    m.nodes.iter().any(|n| n.alive && n.has_comments())
}

/// Arbeitet der Befehl am ausgewählten Punkt? Dann braucht er einen.
fn needs_topic(id: &str) -> bool {
    // legen selbst etwas an, gelten der ganzen Map oder suchen sich ihr Ziel
    const FREE: [&str; 16] = [
        "format.defaultReset",
        "node.main", "node.floating", "node.home", "node.sticky", "node.tableEdit", "dialog.mapLook", "dialog.zoom", "dialog.gantt", "dialog.ganttBars", "dialog.fillEffects", "dialog.watermark",
        "font.allBigger", "font.allSmaller", "comment.deleteAll", "edit.addMultiple",
    ];
    const ALSO: [&str; 25] = [
        "edit.series",
        "comment.reply", "comment.edit", "comment.resolve",
        "edit.cut", "edit.copy", "edit.duplicate", "edit.repeat", "view.selection", "view.focus", "arrow.start", "slide.add", "task.milestone", "task.unlink",
        "comment.delete", "comment.deleteTopic", "select.sameLevel", "select.nextLevel", "select.sameType", "select.branch", "select.invert",
        "menu.copy", "menu.lineSpacing", "menu.arrange", "line.reset",
    ];
    const MENUS: [&str; 16] = [
        "menu.font", "menu.fontSize", "menu.case", "menu.highlight", "menu.fontColor", "menu.topicStyles", "menu.contents", "menu.icons", "menu.shape", "menu.motif",
        "menu.border", "menu.fill", "menu.topicEffects", "menu.topicSize", "menu.branchLine", "menu.branchColor",
    ];
    !FREE.contains(&id)
        && (ALSO.contains(&id) || MENUS.contains(&id) || ["node.", "format.", "align.", "font.", "image.", "edit.copy.", "dialog.", "task.progress."].iter().any(|p| id.starts_with(p)))
        && !id.starts_with("node.alignFree.")
}

/// Zum Wechseln braucht es ein zweites Fenster.
pub(in crate::app) const ONE_WINDOW: &str = "Es ist nur ein Fenster offen";

const MINI_OFF: &str = "Die Formatleiste ist ausgeschaltet";
pub(in crate::app) const MINI_HOME: &str = "Die Formatleiste steht schon am ausgewählten Punkt";

/// Raster, Übersichtskarte und Formatleiste zeichnet nur die Mindmap; in den anderen Ansichten wäre nichts zu sehen.
fn map_only(id: &str) -> bool {
    matches!(id, "view.minimap" | "view.miniBar" | "view.miniBarFold" | "view.miniBarHome" | "view.gridSettings" | "style.grid" | "style.gridSnap") || id.starts_with("grid.") && id != "grid.close"
}

/// Name eines Befehls für Hinweise: wie in der Befehlssuche, sonst wie im Kern.
pub(super) fn name_of(id: &str) -> Option<&'static str> {
    let core = || mindfrei_core::engine::find_command(id).map(|c| c.label);
    chrome::label_of(id).or_else(|| quick::menu_of(id).map(|m| m.0)).or_else(core)
}

impl Mindfrei {
    fn one_window() -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return windows::only_one();
        #[cfg(target_arch = "wasm32")]
        true
    }

    /// Geht der Befehl gerade? Befehle ohne Bedingung gehen immer.
    pub(super) fn gate(&self, id: &str) -> Gate {
        let relation = self.picked_arrow().is_some();
        // „Löschen“ und „Linie zurücksetzen“ gelten auch einer ausgewählten Beziehung
        if self.no_topic() && needs_topic(id) && !(relation && matches!(id, "node.delete" | "line.reset")) {
            return Gate::closed(self.why_no_topic());
        }
        if let Some(g) = self.object_gate(id) {
            return g;
        }
        if self.view != View::Map && map_only(id) {
            return Gate::closed(MAP_ONLY);
        }
        if !matches!(self.view, View::Map | View::Outline) && (matches!(id, "node.fold" | "view.collapseAll" | "view.expandAll") || id.starts_with("view.level.")) {
            return Gate::closed(FOLDS);
        }
        let m = &self.s.map;
        let sel = self.s.sel;
        let n = &m.nodes[sel];
        // mehrere ausgewählt: es genügt, wenn der Befehl für einen davon geht
        let one = self.multi.is_empty();
        let centre = one && sel == m.root;
        if let Some(g) = self.data_gate(id) {
            return g;
        }
        match id {
            paste_button::ID => gate(self.can_change_paste(), paste_button::NOTHING),
            link_back::ID => gate(self.can_go_back(), link_back::NOWHERE),
            "view.miniBarFold" => gate(self.mini_toolbar, MINI_OFF),
            "view.miniBarHome" => gate(self.mini_toolbar, MINI_OFF).and(self.beh.mini.place.is_some(), MINI_HOME),
            "edit.undo" => gate(!self.s.undo.is_empty(), "Es gibt nichts rückgängig zu machen"),
            "edit.repeat" => gate(self.s.repeats(), "Es gibt noch keinen Schritt, der sich wiederholen lässt"),
            "edit.redo" => gate(!self.s.redo.is_empty(), "Es gibt nichts zu wiederholen"),
            "edit.cut" => gate(!centre || self.cell_cursor().is_some(), "Das zentrale Thema lässt sich nicht ausschneiden"),
            "node.delete" => gate(!centre || relation, "Das zentrale Thema lässt sich nicht löschen"),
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
            "menu.motif" => gate(mindfrei_core::edraw::things::shown(m), "Dieses Design zeigt keine Bilder an den Punkten. Zuerst unter Layout ein Design mit Bildern wählen, zum Beispiel „Bauernhof“.")
                .and(!centre, "Das zentrale Thema trägt das große Bild des Designs"),
            "node.fold" => gate(!centre, "Das zentrale Thema lässt sich nicht einklappen").and(self.foldable().next().is_some(), NO_KIDS),
            "select.nextLevel" => gate(self.targets().iter().any(|&i| !m.nodes[i].children.is_empty()), NO_KIDS),
            "page.close" => gate(self.page_tools || self.ribbon_tab == ribbon::PP_TAB, "Das Register „Papierformat“ ist gerade nicht offen"),
            "titleBlock.close" => gate(self.tb_tools || self.ribbon_tab == ribbon::TB_TAB, "Das Register „Schriftkopf“ ist gerade nicht offen"),
            "node.openLink" => gate(n.link.is_some(), NO_LINK),
            "edit.copy.link" => gate(one, ONE_ONLY).and(n.link.is_some(), NO_LINK),
            "node.linkRemove" => gate(self.targets().iter().any(|&i| m.nodes[i].link.is_some()), NO_LINK),
            "node.sortChildren" | "node.sortChildren.desc" => gate(self.targets().iter().any(|&i| m.nodes[i].children.len() > 1) || self.chosen_row().is_some(), "Der Punkt hat keine Unterpunkte, die sich sortieren lassen"),
            "node.summary" => gate(self.targets().iter().any(|&i| !m.nodes[i].children.is_empty() || m.nodes[i].summary.is_some()), "Der Punkt hat keine Unterpunkte, die sich zusammenfassen lassen"),
            "node.split" => gate(!centre, "Das zentrale Thema lässt sich nicht teilen").and(
                self.targets().iter().any(|&i| i != m.root && m.nodes[i].text.lines().filter(|l| !l.trim().is_empty()).count() > 1),
                "Der Text hat nur eine Zeile. Zum Teilen mehrere Zeilen schreiben (Umschalt+Enter).",
            ),
            group::WORDS_ONLY => gate(self.cell_cursor().is_none(), ONE_LINE),
            "node.merge" => gate(!one, SEVERAL),
            "node.linkBoth" => gate(self.targets().len() == 2, TWO),
            "node.attach" => gate(self.targets().iter().any(|&i| m.nodes[i].free.is_some()), "Der Punkt ist kein freies Thema"),
            "node.detach" => gate(!centre, "Das zentrale Thema lässt sich nicht lösen").and(self.targets().iter().any(|&i| i != m.root && m.nodes[i].free.is_none()), "Der Punkt ist schon ein freies Thema"),
            "node.clearIcons" => gate(self.targets().iter().any(|&i| !m.nodes[i].icons.is_empty()), "Der Punkt hat keine Symbole"),
            "node.resetPosition" => gate(self.moved(false), "Der Punkt liegt schon an seiner üblichen Stelle"),
            "style.coloredLines" => self.line_color_gate(),
            "style.rainbow" => self.rainbow_gate(),
            _ if id.starts_with("style.line.") => self.line_form_gate(),
            "line.reset" => gate(self.bent(false), "Die Linie ist nicht von Hand gebogen"),
            "layout.balance" => gate(m.style.layout.two_sided(), "Das geht nur, wenn die Äste auf beiden Seiten der Mitte liegen").and(!m.balanced(), "Die Hauptäste sind schon gleichmäßig verteilt"),
            "format.paste" => gate(self.format_clip.is_some(), NO_FORMAT),
            "format.branchColor" | "menu.branchColor" => self.branch_color_gate(),
            "menu.branchLine" | "node.line" => self.branch_line_gate(),
            "style.handDrawn" => self.hand_drawn_gate(),
            _ if id.starts_with("format.script.") => gate(self.cell_cursor().is_none(), NO_SCRIPT)
                .and(self.targets().iter().any(|&i| crate::more::scriptable(&m.nodes[i].text)), NOTHING_TO_SCRIPT),
            "menu.lineSpacing" | "menu.topicStyles" => gate(self.cell_cursor().is_none(), WHOLE_TOPIC),
            _ if id.starts_with("format.style.") || id.starts_with("format.lineSpacing.") => gate(self.cell_cursor().is_none(), WHOLE_TOPIC),
            "view.collapseAll" => gate(self.branches().next().is_some(), "Die Map hat keine Äste zum Einklappen").and(self.branches().any(|n| !n.folded), "Alle Äste sind schon eingeklappt"),
            "view.expandAll" => gate(m.nodes.iter().any(|n| n.alive && n.folded), "Alle Äste sind schon ausgeklappt"),
            _ if id.starts_with("view.level.") => gate(self.branches().next().is_some(), "Die Map hat keine Äste zum Einklappen")
                .and(!id["view.level.".len()..].parse().is_ok_and(|l| self.level_shown(l)), "Die Map zeigt schon genau diese Ebenen"),
            _ if id == "menu.alignFree" || id.starts_with("node.alignFree.") => gate(self.targets().iter().filter(|&&i| m.nodes[i].free.is_some()).count() >= 2, "Dafür mindestens zwei freie Themen auswählen"),
            "window.next" | "window.prev" | "window.sideBySide" => gate(!Self::one_window(), ONE_WINDOW),
            #[cfg(not(target_arch = "wasm32"))]
            "window.syncScroll" => gate(windows::paired().is_some(), "Zuerst zwei Fenster nebeneinander anzeigen"),
            #[cfg(target_arch = "wasm32")]
            "window.new" | "window.twin" | "window.syncScroll" | "menu.windows" => gate(false, "Im Browser gibt es nur ein Fenster"),
            "view.paperToggle" | "view.paperLight" | "view.paperDark" | "view.paperUi" | "menu.paperMode" => gate(self.paper_counts(), FIXED_LOOK),
            "view.selection" => gate(self.view == View::Map, MAP_ONLY),
            _ if zoom::ZOOM.contains(&id) => gate(self.view_zoom().is_some(), "Diese Ansicht hat keinen Zoom. Er wirkt in den Ansichten Mindmap und Gantt."),
            "view.focus" => gate(self.view_root.is_some() || sel != m.root, "Das zentrale Thema zeigt schon die ganze Map. Für den Fokus einen anderen Punkt auswählen."),
            "find.next" | "find.prev" => gate(!self.search.trim().is_empty(), "Zuerst mit „Suchen“ einen Text eingeben").and(!self.review.stops.is_empty(), "Der gesuchte Text kommt in der Map nicht vor"),
            "comment.prev" | "comment.next" => gate(m.page_range(true).any(|j| m.page(j).is_some_and(commented)), NO_COMMENT),
            "comment.deleteAll" => gate(commented(m), self.why_no_comment()),
            "comment.deleteResolved" => gate(commented(m), self.why_no_comment()).and(m.all_threads().iter().any(|t| t.resolved()), "Die Map hat keine aufgelösten Kommentare"),
            // gilt allen ausgewählten, nicht nur dem zuletzt gewählten
            "comment.deleteTopic" => gate(self.targets().iter().any(|&i| m.nodes[i].has_comments()), NO_TOPIC_COMMENT),
            "comment.delete" | "comment.resolve" => gate(n.has_comments(), NO_TOPIC_COMMENT),
            "comment.reply" | "comment.edit" => gate(n.has_comments(), NO_TOPIC_COMMENT).and(self.current_thread().is_none_or(|t| !t.resolved()), THREAD_CLOSED),
            "track.accept" | "track.reject" | "track.next" | "track.prev" | "track.acceptAll" | "track.rejectAll" | "track.acceptAllStop" | "track.rejectAllStop" => gate(m.has_changes() || m.changes_elsewhere() > 0, NO_CHANGE),
            _ if id.starts_with("track.markup.") => gate(matches!(self.view, View::Map | View::Outline), MARKUP_VIEWS),
            "grid.align" => gate(!self.no_topic(), NO_TOPIC).and(self.targets().iter().any(|&i| i != m.root), "Das zentrale Thema bestimmt das Raster, ausrichten lassen sich nur die übrigen Punkte"),
            "grid.default" => gate(!self.grid_is_default(), "Neue Maps bekommen dieses Raster schon"),
            "style.default" => gate(!self.design_is_default(), "Neue Maps bekommen dieses Design schon"),
            "style.defaultReset" => gate(mindfrei_core::standard::load().design.is_some(), "Neue Maps bekommen schon das Design ab Werk"),
            "format.default" => gate(one, ONE_ONLY).and(!mindfrei_core::standard::is_topic_default(&self.s, sel), "Neue Punkte bekommen dieses Format schon"),
            "format.defaultReset" => gate(mindfrei_core::standard::load().topic.is_some() || mindfrei_core::standard::map_topic(&self.s).is_some(), "Neue Punkte bekommen schon das Format des Designs"),
            "grid.reset" => gate(!m.style.grid || m.style.grid_setup != Default::default(), "Es sind schon die Standardwerte eingestellt"),
            "grid.close" => gate(self.grid_tab_shown() || self.ribbon_tab == ribbon::GR_TAB, "Das Register „Raster“ ist gerade nicht offen"),
            "slide.clear" => gate(!mindfrei_core::slides::slides(m).is_empty(), "Es gibt keine eigenen Folien. Die Präsentation folgt gerade der Map."),
            "file.recent" => gate(self.beh.recent_on, "Die Liste ist ausgeschaltet (Datei › Einstellungen › Anzeige)"),
            "file.embedImages" => gate(self.linked_pictures(), "Die Map hat keine verknüpften Bilder, alle sind schon eingebettet"),
            "file.reveal" | "file.copyPath" | "file.versions" | "file.mergeVersions" | "file.backup" => gate(self.s.path.is_some(), NOT_SAVED),
            "page.next" | "page.prev" | "page.delete" => gate(m.page_count() > 1, "Die Datei hat nur diese eine Seite"),
            "task.dropPlan" => gate(m.nodes.iter().any(|n| n.alive && n.prop(crate::model::P_BASELINE).is_some()), "Es ist kein Plan festgehalten"),
            "view.ganttLink" if self.gantt_links.by_click => Gate::OPEN,
            "view.ganttLink" => gate(self.view == View::Gantt, "Das geht nur in der Ansicht Gantt").and(self.gantt_rows().iter().any(|r| r.id == sel && !r.summary), "Zuerst eine Aufgabe im Diagramm anklicken"),
            "view.ganttBaseline" => gate(m.nodes.iter().any(|n| n.alive && n.prop(crate::model::P_BASELINE).is_some()), "Es ist kein Basisplan festgehalten. Zuerst in der Gantt-Ansicht „Plan festhalten“ wählen."),
            "task.unlink" => gate(self.targets().iter().any(|&i| m.nodes[i].prop(crate::model::P_AFTER).is_some_and(|v| !v.trim().is_empty())), "Der Punkt hat keine Verknüpfung zu einem Vorgänger"),
            "task.milestone" => gate(!centre, "Das zentrale Thema kann kein Meilenstein sein"),
            _ => Gate::OPEN,
        }
    }

    /// Gelöscht wird nur auf der offenen Seite.
    pub(super) fn why_no_comment(&self) -> &'static str {
        if self.page_with(true, commented).is_some() { "Auf dieser Seite gibt es keine Kommentare, nur auf anderen" } else { NO_COMMENT }
    }

    /// Was ist statt eines Punkts ausgewählt?
    pub(super) fn why_no_topic(&self) -> &'static str {
        if self.picked_arrow().is_some() { ONLY_RELATION } else { NO_TOPIC }
    }

    /// Kann der Befehl gerade etwas tun?
    #[cfg(test)]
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

    /// Ebene, bis zu der die Map gerade genau aufgeklappt ist; die kleinste, wenn es auf mehrere zutrifft
    pub(super) fn current_level(&self) -> Option<u8> {
        self.branches().next()?;
        (1..=3).find(|&l| self.level_shown(l.into()))
    }

    /// Ist die Map schon genau bis Ebene `level` aufgeklappt?
    fn level_shown(&self, level: usize) -> bool {
        let m = &self.s.map;
        let mut stack = vec![(m.root, 0)];
        while let Some((id, depth)) = stack.pop() {
            let n = &m.nodes[id];
            if id != m.root && !n.children.is_empty() && n.folded != (depth >= level) {
                return false;
            }
            stack.extend(n.children.iter().map(|&c| (c, depth + 1)));
        }
        true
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
        let linked = |m: &Map| m.nodes.iter().any(|n| n.alive && n.image.as_deref().is_some_and(linked));
        linked(&self.s.map) || self.s.map.pages.iter().any(|p| linked(&p.map))
    }
}

#[cfg(test)]
mod tests;
