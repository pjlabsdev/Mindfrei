//! Register „Überprüfen“ in der Oberfläche: Bereich links mit Suchergebnissen oder Kommentaren
//! (wie Navigationsbereich und Kommentare in Word), Kommentare durchgehen, Wörter zählen.

use super::*;
use mindfrei_core::review::Hit;

mod pane;
#[cfg(test)]
mod tests;

/// Was der Bereich links zeigt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Results,
    Comments,
}

#[derive(Default)]
pub struct Review {
    /// Fundstellen der laufenden Suche
    pub found: Vec<Hit>,
    /// Ergebnisse geschlossen: bleiben zu bis zur nächsten Suche
    pub results_closed: bool,
    pub comments: bool,
    /// zuletzt gezeigter Bereich, damit er beim Schließen hinausgleiten kann
    last_pane: Option<Pane>,
    /// gewählter Kommentar: Punkt und Nummer an diesem Punkt
    pub comment: Option<(NodeId, usize)>,
    /// Fenster „Wörter zählen“ offen
    count: bool,
    count_notes: bool,
}

impl Review {
    pub fn dialog_open(&self) -> bool {
        self.count
    }
}

impl Mindfrei {
    /// Der Bereich links, falls einer gezeigt wird; eine laufende Suche geht den Kommentaren vor.
    pub(super) fn review_pane(&self) -> Option<Pane> {
        if !self.search.is_empty() && !self.review.results_closed {
            Some(Pane::Results)
        } else if self.review.comments {
            Some(Pane::Comments)
        } else {
            None
        }
    }

    /// Suchfeld ansteuern, wie ⌘F.
    pub(super) fn open_search(&mut self) {
        self.focus_search = true;
        self.review.results_closed = false;
    }

    /// Befehle dieses Registers; `true`, wenn `id` hierher gehört.
    pub(super) fn run_review(&mut self, id: &str) -> bool {
        match id {
            "view.comments" => {
                // eine offene Suche verdeckt die Kommentare: sie macht Platz
                let covered = self.review_pane() == Some(Pane::Results);
                self.review.comments = covered || !self.review.comments;
                self.review.results_closed |= covered;
            }
            "comment.next" => self.step_comment(true),
            "comment.prev" => self.step_comment(false),
            "comment.delete" => self.delete_comment(),
            "comment.deleteTopic" | "comment.deleteAll" => self.clear_comments(id),
            "words.count" => {
                self.commit_edit();
                self.review.count = true;
            }
            _ => return false,
        }
        true
    }

    /// Der gewählte Kommentar, solange es ihn gibt und sein Punkt ausgewählt ist.
    pub(in crate::app) fn current_comment(&self) -> Option<(NodeId, usize)> {
        let (id, i) = self.review.comment?;
        (id == self.s.sel && self.s.map.nodes.get(id).is_some_and(|n| n.alive && i < n.comments().len())).then_some((id, i))
    }

    /// Nächster oder voriger Kommentar in Leserichtung, am Ende wieder von vorn.
    fn step_comment(&mut self, forward: bool) {
        let list: Vec<(NodeId, usize)> = self.s.map.all_comments().iter().map(|c| (c.id, c.index)).collect();
        if list.is_empty() {
            return self.refuse(gates::name_of(if forward { "comment.next" } else { "comment.prev" }), gates::NO_COMMENT);
        }
        let n = list.len();
        let at = match self.current_comment().and_then(|c| list.iter().position(|x| *x == c)) {
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None => {
                // vom ausgewählten Punkt aus weiter
                let order = self.s.map.preorder();
                let rank = |id: NodeId| order.iter().position(|&x| x == id).unwrap_or(0);
                let here = rank(self.s.sel);
                if forward {
                    list.iter().position(|c| rank(c.0) >= here).unwrap_or(0)
                } else {
                    list.iter().rposition(|c| rank(c.0) < here).unwrap_or(n - 1)
                }
            }
        };
        self.show_comment(list[at]);
        self.review.comments = true;
        self.review.results_closed = true;
    }

    fn show_comment(&mut self, c: (NodeId, usize)) {
        self.go_to(c.0);
        self.review.comment = Some(c);
    }

    /// Gewählten Kommentar löschen, sonst den letzten des ausgewählten Punkts.
    fn delete_comment(&mut self) {
        let sel = self.s.sel;
        let last = || self.s.map.nodes[sel].comments().len().checked_sub(1).map(|i| (sel, i));
        let Some((id, index)) = self.current_comment().or_else(last) else { return };
        self.exec("node.commentRemove", json!({"id": id, "index": index}));
        self.review.comment = None;
    }

    /// Alle Kommentare der ausgewählten Punkte (`comment.deleteTopic`) oder der Map löschen. Auf
    /// gesperrten Punkten bleiben sie stehen, das sagt ein Hinweis.
    fn clear_comments(&mut self, id: &str) {
        self.review.comment = None;
        let whole = id == "comment.deleteAll";
        let ids = if whole { self.s.map.preorder() } else { self.targets() };
        let ids: Vec<NodeId> = ids.into_iter().filter(|&i| !self.s.map.nodes[i].comments().is_empty()).collect();
        let free: Vec<NodeId> = ids.iter().copied().filter(|&i| !self.s.map.nodes[i].locked()).collect();
        let held = ids.len() - free.len();
        if free.is_empty() {
            if held > 0 {
                self.refuse(gates::name_of(id), gates::LOCKED);
            }
            return;
        }
        let done = if whole { self.exec("comment.clear", json!({})).is_some() } else { self.exec_for(&free, "comment.clear", json!({})) };
        if done && held > 0 {
            self.left_out(gates::name_of(id).unwrap_or(id), held, ids.len(), gates::LOCKED);
        }
    }

    /// Punkt zeigen, auswählen und in die Mitte holen.
    fn go_to(&mut self, id: NodeId) {
        self.commit_edit();
        self.reveal(id);
        self.multi.clear();
        self.sel_arrow = None;
        self.s.sel = id;
        self.deselected = None;
        self.center_on = Some(id);
    }

    /// Fenster „Wörter zählen“.
    pub(super) fn count_window(&mut self, ctx: &egui::Context) {
        use super::dialog::{Dialog, Role};
        use super::syslook::SysUi as _;
        use crate::i18n::tr;
        if !self.review.count {
            return;
        }
        // mehrere Punkte ausgewählt: nur sie zählen, wie markierter Text in Word
        let some = !self.multi.is_empty();
        let ids = if some { self.targets() } else { self.s.map.preorder() };
        let c = self.s.map.count_words(&ids, self.review.count_notes);
        let r = Dialog::new(tr("Wörter zählen")).width(300.0).button("Schließen", Role::Cancel).show(ctx, |ui| {
            ui.label(egui::RichText::new(tr(if some { "Ausgewählte Punkte" } else { "Ganze Map" })).weak());
            ui.add_space(4.0);
            egui::Grid::new("pj_words").num_columns(2).spacing(vec2(24.0, 6.0)).show(ui, |ui| {
                for (name, n) in [("Punkte", c.topics), ("Wörter", c.words), ("Zeichen (ohne Leerzeichen)", c.chars), ("Zeichen (mit Leerzeichen)", c.chars_with_spaces)] {
                    ui.label(tr(name));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(egui::RichText::new(n.to_string()).strong()));
                    ui.end_row();
                }
            });
            ui.add_space(6.0);
            ui.sys_checkbox(&mut self.review.count_notes, tr("Notizen, Callouts und Kommentare mitzählen"));
        });
        if r.cancel {
            self.review.count = false;
        }
    }
}
