//! Register „Überprüfen“ in der Oberfläche: links die Suchergebnisse und Überarbeitungen, rechts die Kommentare (wie
//! Navigationsbereich und Kommentarbereich in Word), Wörter zählen.

use super::*;
use mindfrei_core::review::Hit;
use mindfrei_core::track::Markup;

mod card;
pub(super) use card::paint_face;
mod changes;
mod changes_pane;
mod comments;
pub(in crate::app) mod draft;
mod findings;
pub mod links;
mod pane;
mod values;
pub(super) use findings::{more, row as list_row, MAX_ROWS};
pub(super) use pane::{card, first_line};
#[cfg(test)]
mod change_tests;
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod page_tests;

/// Welche Threads der Kommentarbereich zeigt.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Filter {
    #[default]
    All,
    Open,
    Resolved,
}

#[derive(Default)]
pub struct Review {
    /// Fundstellen der laufenden Suche
    pub found: Vec<Hit>,
    /// Punkte mit Fundstellen in ihrer Reihenfolge, jeder mit seiner Seite
    pub stops: Vec<(usize, NodeId)>,
    /// Stelle in `stops`, an der eine neue Suche beginnt: der erste Treffer ab der offenen Seite
    pub first: usize,
    /// wonach `found` sucht; leer nach dem Wechsel des Dokuments
    pub searched: String,
    /// Ergebnisse geschlossen: bleiben zu bis zur nächsten Suche
    pub results_closed: bool,
    /// Kommentarbereich offen
    pub comments: bool,
    pub filter: Filter,
    /// Kommentare direkt neben diesem Punkt gezeigt (Klick auf die Sprechblase)
    pub balloon: Option<NodeId>,
    /// gewählter Kommentar: Punkt und Nummer an diesem Punkt
    pub comment: Option<(NodeId, usize)>,
    /// angefangene Kommentare, Antworten und Änderungen
    pub(super) drafts: Vec<draft::Draft>,
    /// Feld, das als Nächstes die Schreibmarke bekommt
    focus: Option<(NodeId, draft::Slot)>,
    /// den gewählten Kommentar ins Bild rollen
    scroll: bool,
    /// Text eines Kommentars mit der Maus markiert: ⌘C kopiert ihn statt des Punkts
    marked: bool,
    /// Zuletzt wurde in den Kommentarbereich geklickt: Entf gilt dann nicht dem Thema.
    keys: bool,
    /// Karten im Bild, von denen eine Linie zu ihrem Punkt führt
    links: Vec<links::Link>,
    /// Punkt unter dem Zeiger: seine Karten sind mit hervorgehoben
    pub over: Option<NodeId>,
    /// Auswahl, der der Kommentarbereich zuletzt gefolgt ist
    followed: Option<NodeId>,
    /// was von den nachverfolgten Änderungen zu sehen ist
    pub markup: Markup,
    /// Überarbeitungsbereich offen
    pub changes: bool,
    /// gewählte Änderung: Punkt und Nummer an diesem Punkt
    pub change: Option<(NodeId, usize)>,
    /// die gewählte Änderung ins Bild rollen
    scroll_change: bool,
    /// Zahl der Markierungen im letzten Bild, solange das Original zu sehen ist
    marks_seen: Option<crate::model::Nodes>,
    /// abgeleitete Map der eingestellten Ansicht
    shown: changes::Memo,
    /// Fenster „Wörter zählen“ offen
    count: bool,
    /// nur der markierte Text oder die markierten Zellen, von beim Öffnen
    count_part: Option<(&'static str, Vec<String>)>,
    count_notes: bool,
    /// Vergleich oder Barrierefreiheit im Bereich links
    findings: Option<findings::Findings>,
}

impl Review {
    pub fn dialog_open(&self) -> bool {
        self.count
    }
}

impl Mindfrei {
    /// Zeigt der Bereich links gerade Suchergebnisse?
    pub(super) fn results_open(&self) -> bool {
        !self.search.is_empty() && !self.review.results_closed
    }

    /// Ist gerade Text in einem Kommentar markiert?
    pub(super) fn comment_text_marked(&self, ctx: &egui::Context) -> bool {
        self.review.marked && (self.review.comments || self.review.balloon.is_some()) && ctx.plugin::<egui::text_selection::LabelSelectionState>().lock().has_selection()
    }

    /// Suchfeld ansteuern, wie ⌘F. Das zuletzt Gesuchte steht wie in Word ausgewählt darin.
    pub(super) fn open_search(&mut self) {
        self.focus_search = true;
        if self.search.is_empty() && !self.last_find.is_empty() {
            self.search.clone_from(&self.last_find);
            self.run_search();
        }
        self.review.results_closed = false;
    }

    /// Suche beenden, das Gesuchte aber merken.
    pub(super) fn end_search(&mut self) {
        if !self.search.is_empty() {
            self.last_find = std::mem::take(&mut self.search);
        }
        self.run_search();
    }

    /// Womit das Fenster „Ersetzen“ anfängt.
    pub(super) fn last_search(&self) -> String {
        if self.search.is_empty() { &self.last_find } else { &self.search }.clone()
    }

    /// Befehle dieses Registers; `true`, wenn `id` hierher gehört.
    pub(super) fn run_review(&mut self, id: &str) -> bool {
        match id {
            "view.comments" => {
                self.review.comments = !self.review.comments;
                self.review.balloon = None;
            }
            "node.commentEdit" => self.write_comment(),
            "comment.reply" => self.write_in_thread(false),
            "comment.edit" => self.write_in_thread(true),
            "comment.resolve" => self.toggle_resolved(),
            "comment.next" => self.step_comment(true),
            "comment.prev" => self.step_comment(false),
            "comment.delete" => self.delete_comment(),
            "comment.deleteTopic" | "comment.deleteResolved" | "comment.deleteAll" => self.clear_comments(id),
            synonyms_ui::ID => self.synonyms_for(None),
            personal_ui::ID => self.open_personal(),
            "review.access" => self.open_access(),
            "review.others" => self.open_others(),
            #[cfg(not(target_arch = "wasm32"))]
            "review.compare" => self.open_compare(),
            "words.count" => {
                self.review.count_part = self.marked_part();
                self.commit_edit();
                self.review.count = true;
            }
            _ => return self.run_change(id) || self.run_data(id),
        }
        true
    }

    /// Punkt auf einer beliebigen Seite der Datei zeigen. `false`: Eine offene Eingabe hält die Seite
    /// fest, oder es gibt ihn nicht mehr.
    pub(super) fn go_to_page(&mut self, page: usize, id: NodeId) -> bool {
        let there = self.turn_to(page) && self.alive(id);
        if there {
            self.go_to(id);
        }
        there
    }

    /// Blättert für einen Sprung zu dieser Seite. `false`: Es gibt sie nicht, oder ein Fenster mit
    /// angefangenen Eingaben ist noch offen.
    pub(super) fn turn_to(&mut self, page: usize) -> bool {
        if page == self.s.map.page_index {
            return true;
        }
        // offene Eingaben gehören zur bisherigen Seite
        if !self.commit_document_edits() {
            return false;
        }
        self.post_page_drafts();
        if self.exec("page.switch", json!({"index": page})).is_none() {
            return false;
        }
        self.board = Default::default();
        self.tbl.cur = None;
        true
    }

    /// Was `found` auf den anderen Seiten findet: Seite, erster Punkt und Anzahl, ab der nächsten Seite.
    fn on_other_pages(&self, found: impl Fn(&Map) -> Vec<NodeId>) -> Vec<(usize, NodeId, usize)> {
        let (here, n) = (self.s.map.page_index, self.s.map.page_count());
        let on = |j: usize| self.s.map.page(j).map(&found).and_then(|v| Some((j, *v.first()?, v.len())));
        (1..n).filter_map(|d| on((here + d) % n)).collect()
    }

    /// Die nächste (oder vorige) andere Seite, auf der es `has` gibt; nach der letzten geht es vorn weiter.
    pub(super) fn page_with(&self, forward: bool, has: impl Fn(&Map) -> bool) -> Option<usize> {
        let (here, n) = (self.s.map.page_index, self.s.map.page_count());
        (1..n).map(|d| (here + if forward { d } else { n - d }) % n).find(|&j| self.s.map.page(j).is_some_and(&has))
    }

    /// Kästchen „Alle Seiten“; eine Datei mit nur einer Seite braucht es nicht. `true`: umgeschaltet.
    pub(super) fn every_page_box(&mut self, ui: &mut egui::Ui) -> bool {
        use super::syslook::SysUi as _;
        let switched = self.s.map.page_count() > 1 && ui.sys_checkbox(&mut self.every_page, crate::i18n::tr("Alle Seiten")).changed();
        if switched {
            self.run_search();
        }
        switched
    }

    /// Punkt zeigen, auswählen und in die Mitte holen.
    pub(super) fn go_to(&mut self, id: NodeId) {
        self.commit_edit();
        // liegt das Ziel außerhalb des Fokus, endet er, sonst bliebe es unsichtbar
        if self.view_root.is_some_and(|r| r != id && !self.s.map.is_ancestor(r, id)) {
            self.view_root = None;
        }
        self.reveal(id);
        self.multi.clear();
        self.sel_arrow = None;
        self.s.sel = id;
        self.deselected = None;
        self.center_on = Some(id);
        // Gantt und Tafel zeigen nicht jeden Punkt, die Mindmap schon
        if !matches!(self.view, View::Map | View::Outline) && !self.topics_shown().contains(&id) {
            self.view = View::Map;
        }
    }

    /// Nach einem Klick auf einen Kommentar löscht Entf wie in Word nichts im Dokument: Das Thema mit
    /// allen Unterpunkten verschwände, obwohl der Kommentar gemeint ist. Der Hinweis sagt, wie es geht.
    pub(super) fn comment_keys(&mut self, ctx: &egui::Context) {
        if !self.review.comments || !self.review.keys {
            return;
        }
        let del = |k: Key| ctx.input_mut(|i| exact::take(i, Modifiers::NONE, k));
        if del(Key::Delete) || del(Key::Backspace) {
            self.refuse(Some("Löschen"), "Kommentare löscht der Papierkorb an der Karte. Für den Punkt zuerst auf die Arbeitsfläche klicken");
        } else if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, .. } if !exact::is_modifier(*key)))) {
            // andere Tasten gelten wie immer der Map, und mit ihnen auch wieder Entf
            self.review.keys = false;
        }
    }

    /// Beim Schreiben markierter Text oder mehrere markierte Zellen: Sie allein zählen dann wie in Word.
    fn marked_part(&self) -> Option<(&'static str, Vec<String>)> {
        let ctx = self.ctx.as_ref()?;
        let marked = |id: egui::Id, text: &str| {
            let at = super::dialog::cursor_in(ctx, id, text);
            (!at.is_empty()).then(|| ("Markierter Text", vec![text[at].to_string()]))
        };
        if let Some(e) = &self.edit {
            // Gliederung und Tafeln haben eigene Felder; ein Klick ins Menüband nimmt dem Feld den Fokus
            let focused = ctx.memory(|m| m.focused()).filter(|&f| egui::text_edit::TextEditState::load(ctx, f).is_some());
            return marked(focused.unwrap_or_else(super::writing::topic_field), &e.text);
        }
        let c = self.cell_cursor()?;
        if let Some(e) = &c.edit {
            return marked(super::table_ui::cells::cell_field(), &e.text);
        }
        let (id, a) = self.cell_range()?;
        let t = self.table_of(id)?;
        let cells = t.cells[a.0..=a.2].iter().flat_map(|r| r[a.1..=a.3].iter().cloned()).collect();
        Some(("Markierte Zellen", cells))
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
        let part = self.review.count_part.clone();
        let (what, c) = match &part {
            Some((what, texts)) => {
                let mut c = mindfrei_core::review::Counts::default();
                texts.iter().for_each(|t| c.add(t));
                (*what, c)
            }
            None if some => ("Ausgewählte Punkte", self.s.map.count_words(&ids, self.review.count_notes)),
            None if self.s.map.page_count() > 1 && self.every_page => ("Alle Seiten", self.s.map.count_all_pages(self.review.count_notes)),
            None => (if self.s.map.page_count() > 1 { "Diese Seite" } else { "Ganze Map" }, self.s.map.count_words(&ids, self.review.count_notes)),
        };
        // wie in Word schließen Eingabetaste und Esc das Fenster
        let r = Dialog::new(tr("Wörter zählen")).width(300.0).button("Schließen", Role::Default).show(ctx, |ui| {
            ui.label(crate::i18n::trf("Statistik ({}):", &[&tr(what)]));
            let rows = [("Punkte", c.topics), ("Wörter", c.words), ("Zeichen (ohne Leerzeichen)", c.chars), ("Zeichen (mit Leerzeichen)", c.chars_with_spaces)];
            // Teile eines Punkts: ihre Zahl sagt nichts
            let rows = &rows[usize::from(part.is_some())..];
            if super::dialog::mac_style(ui) {
                // Kasten mit den Namen rechtsbündig vor den Zahlen
                let w = super::dialog::label_width(ui, &rows.iter().map(|r| r.0).collect::<Vec<_>>()) + 40.0;
                let k = ribbon::Tok::palette(ui.visuals().dark_mode);
                egui::Frame::new().fill(k.input_bg).stroke(Stroke::new(1.0, k.input_border)).inner_margin(8.0).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for &(name, n) in rows {
                        ui.horizontal(|ui| {
                            super::syslook::field_label(ui, w, tr(name));
                            ui.label(crate::i18n::count(n));
                        });
                    }
                });
            } else {
                egui::Grid::new("pj_words").num_columns(2).spacing(vec2(24.0, 6.0)).show(ui, |ui| {
                    for &(name, n) in rows {
                        ui.label(tr(name));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(crate::i18n::count(n)));
                        ui.end_row();
                    }
                });
            }
            if part.is_none() {
                ui.add_space(6.0);
                ui.sys_checkbox(&mut self.review.count_notes, tr("Notizen, Callouts und Kommentare mitzählen"));
                if !some {
                    self.every_page_box(ui);
                }
            }
        });
        if r.cancel || r.pressed.is_some() {
            self.review.count = false;
        }
    }
}
