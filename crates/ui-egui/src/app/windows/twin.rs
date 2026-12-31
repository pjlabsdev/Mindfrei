//! Zwei Fenster für dieselbe Mindmap, wie „Neues Fenster“ in Word. Jedes hat seine Ansicht, seinen Ausschnitt und
//! seine Auswahl; Inhalt, Verlauf, Seite und Datei sind gemeinsam. Nach jedem Bild bekommen die anderen
//! Fenster der Mindmap, was sich darin geändert hat ([`Session::follow`]).

use super::*;

/// Zu welcher Mindmap das Fenster gehört.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::app) struct Twin {
    group: u64,
    /// steht hinter dem Namen: „Plan.mm:2“
    pub(in crate::app) no: usize,
    /// `document`, zu dem die Gruppe gehört
    document: u32,
}

impl Twin {
    pub(super) fn group(self) -> u64 {
        self.group
    }
}

/// Gibt es ein weiteres Fenster dieser Mindmap? Dann geht beim Schließen nichts verloren. Beim Beenden
/// schließen alle, da zählt es nicht.
pub(in crate::app) fn has_more(own: Option<Twin>) -> bool {
    own.is_some_and(|t| desk(|d| d.quit == quit::Quit::No && d.slots.iter().filter_map(|s| s.app.as_ref()).any(|a| a.belongs_to(t.group))))
}

/// Sichert schon ein früheres Fenster diese Mindmap?
pub(in crate::app) fn kept_by_another(own: Option<Twin>, window: u64) -> bool {
    own.is_some_and(|t| desk(|d| d.slots.iter().filter_map(|s| s.app.as_ref()).any(|a| a.window < window && a.belongs_to(t.group))))
}

/// Nimmt den anderen Fenstern dieser Mindmap ihre angefangenen Kommentare ab.
pub(in crate::app) fn drafts_of_twins(app: &Mindfrei) -> Vec<Vec<review_ui::draft::Draft>> {
    let Some(group) = app.group() else { return Vec::new() };
    let apps = |d: &mut Desk| d.slots.iter_mut().filter_map(|s| s.app.as_mut()).filter(|a| a.window != app.window && a.belongs_to(group)).map(|a| std::mem::take(&mut a.review.drafts)).collect();
    desk(apps)
}

impl Mindfrei {
    fn belongs_to(&self, group: u64) -> bool {
        self.twin.is_some_and(|t| t.group == group && t.document == self.document)
    }

    /// `document` zählt auch beim Blättern weiter; bis hierher war es `before`.
    pub(in crate::app) fn stay_together(&mut self, before: u32) {
        if let Some(t) = self.twin.as_mut().filter(|t| t.document == before) {
            t.document = self.document;
        }
    }

    pub(super) fn group(&self) -> Option<u64> {
        self.twin.filter(|t| t.document == self.document).map(|t| t.group)
    }

    /// Name im Fenstertitel; mehrere Fenster einer Mindmap unterscheidet eine Zahl.
    pub(in crate::app) fn window_title(&self) -> String {
        match self.twin.filter(|t| t.document == self.document) {
            Some(t) => format!("{}:{}", self.title_text(), t.no),
            None => self.title_text(),
        }
    }

    /// Das neue Fenster `a` zeigt dieselbe Mindmap an derselben Stelle.
    pub(super) fn make_twin(&mut self, a: &mut Mindfrei) {
        self.commit_document_edits();
        a.s = self.s.clone();
        a.after_document_change();
        (a.fit_next, a.open_fit) = (false, false);
        (a.pan, a.zoom, a.view, a.view_root) = (self.pan, self.zoom, self.view, self.view_root);
        a.recovery_file.clone_from(&self.recovery_file);
        let own = self.twin.filter(|t| t.document == self.document).unwrap_or(Twin { group: a.window, no: 1, document: self.document });
        self.twin = Some(own);
        let taken = desk(|d| d.slots.iter().filter_map(|s| s.app.as_ref()).filter(|x| x.belongs_to(own.group)).filter_map(|x| x.twin).map(|t| t.no).max());
        a.twin = Some(Twin { no: taken.unwrap_or(0).max(own.no) + 1, document: a.document, ..own });
    }

    /// Übernimmt den Stand eines anderen Fensters derselben Mindmap. `false`: Er ist schon derselbe.
    pub(in crate::app) fn take_twin(&mut self, new: &Session, recovery_file: &Option<PathBuf>) -> bool {
        let page = |s: &Session| (s.map.page_index, s.map.page_count());
        let before = page(&self.s);
        self.recovery_file.clone_from(recovery_file);
        if !self.s.follow(new) {
            return false;
        }
        if page(&self.s) != before {
            // auch wenn die Nummer der Seite gleich bleibt, etwa nach dem Löschen der ersten
            self.windows_for.1 = usize::MAX;
            self.s.sel = new.sel;
            self.multi.clear();
            (self.view_root, self.last_layout, self.edit, self.label_edit) = (None, None, None, None);
            self.gantt_view.closed.clear();
            self.fit_next = true;
        }
        self.s.fix_selection();
        self.sanitize_ids();
        true
    }
}

impl Desk {
    /// Gibt den Stand des Fensters `id` an die anderen Fenster seiner Mindmap.
    pub(super) fn twins(&mut self, ctx: &egui::Context, id: ViewportId) {
        let Some(i) = self.slots.iter().position(|s| s.id == id) else { return };
        let Some(mut app) = self.slots[i].app.take() else { return };
        if let Some(mut t) = app.twin {
            if t.document != app.document {
                // dieselbe Datei neu gelesen: Die anderen zeigen sie auch. Sonst geht dieses Fenster eigene Wege.
                let same = app.s.path.is_some() && self.slots.iter().filter_map(|s| s.app.as_ref()).any(|a| a.belongs_to(t.group) && a.s.path == app.s.path);
                t.document = app.document;
                app.twin = same.then_some(t);
                if same {
                    for a in self.slots.iter_mut().filter_map(|s| s.app.as_mut()).filter(|a| a.belongs_to(t.group)) {
                        a.s = app.s.clone();
                        a.after_document_change();
                        a.twin = a.twin.map(|x| Twin { document: a.document, ..x });
                    }
                }
            }
            for s in self.slots.iter_mut() {
                let Some(a) = s.app.as_mut().filter(|a| a.belongs_to(t.group) && app.twin.is_some()) else { continue };
                a.hear_from(&app);
                if a.take_twin(&app.s, &app.recovery_file) {
                    s.note();
                    if known(s.id) {
                        ctx.request_repaint_of(s.id);
                    }
                }
            }
        }
        self.slots[i].app = Some(app);
    }

    /// Bevor im vordersten Fenster weitergearbeitet wird: Was in einem anderen Fenster derselben Mindmap noch
    /// im Eingabefeld steht, kommt in die Mindmap. Später überschriebe es Neueres.
    pub(super) fn settle_twins(&mut self, ctx: &egui::Context, id: ViewportId) {
        let Some(group) = self.at(id).and_then(|s| s.app.as_ref()).and_then(|a| a.group()) else { return };
        let writing: Vec<ViewportId> = self
            .slots
            .iter_mut()
            .filter(|s| s.id != id)
            .filter_map(|s| s.app.as_mut().is_some_and(|a| a.belongs_to(group) && a.writing_in_map() && a.commit_document_edits()).then_some(s.id))
            .collect();
        writing.into_iter().for_each(|w| self.twins(ctx, w));
    }

    /// Hat ein Fenster derselben Mindmap dem Schließen schon zugestimmt?
    pub(super) fn twin_leaves(&self, i: usize) -> bool {
        let group = self.slots[i].app.as_ref().and_then(|a| a.group());
        group.is_some_and(|g| self.slots.iter().filter_map(|s| s.app.as_ref()).any(|a| a.belongs_to(g) && a.allow_close))
    }

    /// Verworfene Änderungen gelten wieder, in jedem Fenster der Mindmap.
    pub(super) fn dirty_twins(&mut self) {
        let dirty: Vec<u64> = self.slots.iter().filter_map(|s| s.app.as_ref()).filter(|a| a.s.dirty).filter_map(|a| a.group()).collect();
        for a in self.slots.iter_mut().filter_map(|s| s.app.as_mut()) {
            a.s.dirty |= a.group().is_some_and(|g| dirty.contains(&g));
        }
    }
}
