//! Kommentare: Bereich rechts, Karten neben dem Punkt und die Befehle dazu.

use super::card::{Act, Cards};
use super::draft::Slot;
use super::*;
use crate::app::icons::Icon;
use crate::app::ribbon::{small, small_menu, Tok};
use crate::app::syslook::{pane_button_if, pane_title, popup};
use crate::i18n::tr;
use egui::{RichText, Ui};
use mindfrei_core::comments::Thread;

const BALLOON: f32 = 300.0;

impl Filter {
    const ALL: [(Filter, &'static str); 3] = [(Filter::All, "Alle Kommentare"), (Filter::Open, "Nur offene"), (Filter::Resolved, "Nur aufgelöste")];

    pub(super) fn shows(self, t: &Thread) -> bool {
        match self {
            Filter::All => true,
            Filter::Open => !t.resolved(),
            Filter::Resolved => t.resolved(),
        }
    }
}

/// Name des Punkts über seinen Karten.
fn topic_name(ui: &mut Ui, c: &Cards, id: NodeId) {
    let name = RichText::new(pane::first_line(&c.map.nodes[id].text)).font(FontId::new(12.5, draw::ui_bold())).color(c.k.text);
    ui.add(egui::Label::new(name).truncate().selectable(false));
}

impl Mindfrei {
    /// Der gewählte Thread, sonst der letzte offene (oder letzte) des ausgewählten Punkts.
    pub(in crate::app) fn current_thread(&self) -> Option<Thread> {
        let all = self.s.map.threads(self.s.sel);
        let picked = self.review.comment.filter(|c| c.0 == self.s.sel).and_then(|c| all.iter().position(|t| t.holds(c.1)));
        let at = picked.or_else(|| all.iter().rposition(|t| !t.resolved())).or_else(|| all.len().checked_sub(1))?;
        all.into_iter().nth(at)
    }

    /// Erster Kommentar des gewählten Threads, solange es ihn gibt und sein Punkt ausgewählt ist.
    fn picked_thread(&self) -> Option<(NodeId, usize)> {
        let (id, i) = self.review.comment.filter(|c| c.0 == self.s.sel)?;
        self.s.map.threads(id).iter().find(|t| t.holds(i)).map(|t| (id, t.index))
    }

    // ---------- Befehle ----------

    /// Feld ansteuern: in der Karte neben dem Punkt, wenn sie offen ist, sonst im Kommentarbereich.
    fn write_at(&mut self, id: NodeId, slot: Slot) {
        self.commit_edit();
        if self.review.balloon != Some(id) {
            self.review.comments = true;
            self.review.balloon = None;
        }
        self.review.focus = Some((id, slot));
    }

    pub(super) fn write_comment(&mut self) {
        let id = self.s.sel;
        if self.review.draft(id, Slot::New).is_none() {
            self.review.set_draft(&self.s.map, id, Slot::New, String::new());
        }
        self.write_at(id, Slot::New);
    }

    /// Antwort schreiben oder (`edit`) den gewählten Kommentar ändern.
    pub(super) fn write_in_thread(&mut self, edit: bool) {
        let Some(t) = self.current_thread() else { return };
        if self.review.filter == Filter::Resolved {
            self.review.filter = Filter::All;
        }
        let picked = self.review.comment.filter(|c| c.0 == t.id && t.holds(c.1)).map_or(t.index, |c| c.1);
        self.review.comment = Some((t.id, picked));
        if edit {
            self.start_comment_edit(t.id, picked);
        } else {
            self.write_at(t.id, Slot::Reply(t.index));
        }
    }

    fn start_comment_edit(&mut self, id: NodeId, index: usize) {
        let Some(c) = self.s.map.nodes[id].comments().into_iter().nth(index) else { return };
        if self.review.draft(id, Slot::Edit(index)).is_none() {
            self.review.set_draft(&self.s.map, id, Slot::Edit(index), c.text);
        }
        self.write_at(id, Slot::Edit(index));
    }

    pub(super) fn toggle_resolved(&mut self) {
        if let Some(t) = self.current_thread() {
            self.resolve(t.id, t.index, !t.resolved());
        }
    }

    fn resolve(&mut self, id: NodeId, index: usize, resolved: bool) {
        // Angefangenes gehört noch dazu, danach nimmt der Thread nichts mehr an
        let last = self.s.map.threads(id).into_iter().find(|t| t.index == index).map_or(index, |t| t.index + t.entries.len());
        for slot in (index..last).map(Slot::Edit).chain([Slot::Reply(index)]).filter(|_| resolved) {
            self.post(id, slot);
        }
        self.exec("node.commentResolve", json!({"id": id, "index": index, "resolved": resolved}));
        self.review.comment = (!resolved).then_some((id, index));
    }

    /// Nächster oder voriger Thread in Leserichtung, am Ende wieder von vorn.
    pub(super) fn step_comment(&mut self, forward: bool) {
        // zeigt die Auswahl auf keiner Seite etwas, gilt sie nicht mehr
        let filter = self.review.filter;
        let holds = |m: &Map, f: Filter| m.all_threads().iter().any(|t| f.shows(t));
        if !holds(&self.s.map, filter) && self.page_with(true, |m| holds(m, filter)).is_none() {
            self.review.filter = Filter::All;
        }
        let filter = self.review.filter;
        let shown = |m: &Map| -> Vec<(NodeId, usize)> { m.all_threads().iter().filter(|t| filter.shows(t)).map(|t| (t.id, t.index)).collect() };
        let list = shown(&self.s.map);
        let other = self.page_with(forward, |m| holds(m, filter));
        if list.is_empty() && other.is_none() {
            return self.refuse(gates::name_of(if forward { "comment.next" } else { "comment.prev" }), gates::NO_COMMENT);
        }
        let n = list.len();
        let at = match self.picked_thread().and_then(|c| list.iter().position(|x| *x == c)) {
            Some(i) if forward => Some(i + 1).filter(|&i| i < n),
            Some(i) => i.checked_sub(1),
            None => {
                // vom ausgewählten Punkt aus weiter
                let order = self.s.map.preorder();
                let rank = |id: NodeId| order.iter().position(|&x| x == id).unwrap_or(0);
                let here = rank(self.s.sel);
                if forward {
                    list.iter().position(|c| rank(c.0) >= here)
                } else {
                    list.iter().rposition(|c| rank(c.0) < here)
                }
            }
        };
        // hinter dem letzten Kommentar der Seite geht es wie in Word im ganzen Dokument weiter
        if let (None, Some(page)) = (at, other) {
            let list = self.s.map.page(page).map(shown).unwrap_or_default();
            let to = if forward { list.first() } else { list.last() };
            if let Some(&(id, index)) = to {
                if self.go_to_page(page, id) {
                    self.open_thread(id, index);
                }
            }
            return;
        }
        let (id, index) = list[at.unwrap_or(if forward { 0 } else { n - 1 })];
        self.open_thread(id, index);
    }

    /// Thread im Kommentarbereich zeigen und seinen Punkt auswählen.
    pub(in crate::app) fn open_thread(&mut self, id: NodeId, index: usize) {
        self.go_to(id);
        self.review.comment = Some((id, index));
        self.review.scroll = true;
        self.review.comments = true;
        self.review.balloon = None;
    }

    /// Klick auf die Sprechblase am Punkt: Kommentare daneben zeigen, bei offenem Bereich dort.
    pub(in crate::app) fn comment_mark(&mut self, id: NodeId) {
        let all = self.s.map.threads(id);
        self.review.comment = all.iter().find(|t| !t.resolved()).or(all.first()).map(|t| (id, t.index));
        self.review.scroll = true;
        if !self.review.comments {
            self.review.balloon = if self.review.balloon == Some(id) { None } else { Some(id) };
        }
    }

    /// Gewählten Kommentar löschen (ein Thread geht mit seinen Antworten), sonst den letzten Thread
    /// des ausgewählten Punkts.
    pub(super) fn delete_comment(&mut self) {
        let Some(t) = self.current_thread() else { return };
        let index = self.review.comment.filter(|c| c.0 == t.id && t.holds(c.1)).map_or(t.index, |c| c.1);
        self.remove_comment(t.id, index);
    }

    fn remove_comment(&mut self, id: NodeId, index: usize) {
        if let Some(gone) = self.exec("node.commentRemove", json!({"id": id, "index": index})).and_then(|v| v["removed"].as_u64()) {
            self.review.shift_drafts(id, index, 0, gone as usize);
            self.review.comment = None;
        }
    }

    /// Alle Kommentare der ausgewählten Punkte (`comment.deleteTopic`), alle aufgelösten oder alle
    /// der Map löschen. Auf gesperrten Punkten bleiben sie stehen, das sagt ein Hinweis.
    pub(super) fn clear_comments(&mut self, id: &str) {
        self.review.comment = None;
        let resolved = id == "comment.deleteResolved";
        let whole = id != "comment.deleteTopic";
        let m = &self.s.map;
        let ids = if whole { m.preorder() } else { self.targets() };
        let ids: Vec<NodeId> = ids.into_iter().filter(|&i| m.threads(i).iter().any(|t| !resolved || t.resolved())).collect();
        let free: Vec<NodeId> = ids.iter().copied().filter(|&i| !m.nodes[i].locked()).collect();
        let held = ids.len() - free.len();
        if free.is_empty() {
            if held > 0 {
                self.refuse(gates::name_of(id), gates::LOCKED);
            }
            return;
        }
        let p = if resolved { json!({"resolved": true}) } else { json!({}) };
        let done = if whole { self.exec("comment.clear", p).is_some() } else { self.exec_for(&free, "comment.clear", p) };
        if done && held > 0 {
            self.left_out(gates::name_of(id).unwrap_or(id), held, ids.len(), gates::LOCKED);
        }
    }

    // ---------- Zeichnen ----------

    /// Karten zeichnen und danach ausführen, was angeklickt wurde.
    fn cards(&mut self, ui: &mut Ui, draw: impl FnOnce(&mut Cards, &mut Ui)) {
        let active = self.picked_thread();
        if ui.input(|i| i.pointer.primary_pressed()) {
            self.review.marked = false;
        }
        let mut review = std::mem::take(&mut self.review);
        let mut c = Cards { review: &mut review, map: &self.s.map, author: self.comment_author(), k: Tok::of(self.theme()), active, act: None };
        draw(&mut c, ui);
        let act = c.act;
        self.review = review;
        match act {
            None => {}
            Some(Act::Pick(id, index)) if self.review.balloon == Some(id) => self.review.comment = Some((id, index)),
            Some(Act::Pick(id, index)) => self.open_thread(id, index),
            Some(Act::Post(id, slot)) => self.post(id, slot),
            Some(Act::Cancel(id, slot)) => {
                self.review.drop_draft(id, slot);
            }
            Some(Act::Edit(id, index)) => self.start_comment_edit(id, index),
            Some(Act::Resolve(id, index, on)) => self.resolve(id, index, on),
            Some(Act::Remove(id, index)) => self.remove_comment(id, index),
        }
    }

    /// Kommentarbereich rechts neben der Arbeitsfläche.
    pub(in crate::app) fn comments_panel(&mut self, root: &mut Ui) {
        self.review.tidy_drafts(&self.s.map);
        self.review.links.clear();
        if self.view != View::Map {
            self.review.over = None;
        }
        self.follow_selection();
        let k = Tok::of(self.theme());
        let max = frame::pane_max(root, 300.0);
        side::Side::right("comments", 300.0).range(240.0, max).show(root, self.review.comments, &k, |ui| self.comments_list(ui, &k));
    }

    fn comments_list(&mut self, ui: &mut Ui, k: &Tok) {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.any_pressed())) {
            self.review.keys = ui.max_rect().expand(12.0).contains(p);
        }
        let all = self.s.map.all_threads();
        let shown: Vec<&Thread> = all.iter().filter(|t| self.review.filter.shows(t)).collect();
        let closed = pane_title(ui, "Kommentare", Some(shown.len()), "Kommentare schließen", |ui, k| {
            let b = small_menu(ui, k, Icon::CommentFilter, "", "Kommentare filtern", self.review.filter != Filter::All, true);
            popup(&b).show(|ui| {
                for (f, label) in Filter::ALL {
                    if ui.selectable_label(self.review.filter == f, tr(label)).clicked() {
                        self.review.filter = f;
                        ui.close();
                    }
                }
            });
            if small(ui, k, Icon::Comment, "", "Neuer Kommentar am ausgewählten Punkt", false, self.gate("node.commentEdit")).clicked() {
                self.run("node.commentEdit");
            }
        });
        if closed {
            self.review.comments = false;
        }
        ui.add_space(6.0);
        let filter = self.review.filter;
        let others = self.on_other_pages(|m| m.all_threads().iter().filter(|t| filter.shows(t)).map(|t| t.id).collect());
        if let Some((page, id)) = pane::elsewhere(ui, &others) {
            self.go_to_page(page, id);
            return;
        }
        // Karten in Leserichtung, angefangene Kommentare hinter denen ihres Punkts
        let ids: Vec<NodeId> = self.s.map.preorder().into_iter().filter(|&i| shown.iter().any(|t| t.id == i) || self.review.draft(i, Slot::New).is_some()).collect();
        if ids.is_empty() {
            let why = match self.review.filter {
                _ if all.is_empty() => self.why_no_comment(),
                Filter::Resolved => "Es gibt keine aufgelösten Kommentare.",
                _ => "Es gibt keine offenen Kommentare.",
            };
            ui.label(RichText::new(tr(why)).color(k.dim));
            ui.add_space(6.0);
            let g = self.gate("node.commentEdit");
            if pane_button_if(ui, g, Icon::Comment, tr("Neuer Kommentar"), tr("Kommentar mit Name und Datum an den ausgewählten Punkt hängen")).clicked() {
                self.run("node.commentEdit");
            }
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).follow(ui, |ui| {
            self.cards(ui, |c, ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for &id in &ids {
                    ui.add_space(2.0);
                    topic_name(ui, c, id);
                    for t in shown.iter().filter(|t| t.id == id) {
                        c.thread(ui, t);
                    }
                    if c.review.draft(id, Slot::New).is_some() {
                        c.new_comment(ui, id);
                    }
                }
            });
        });
    }

    /// Kommentare des Punkts direkt neben ihm; `node` ist seine Fläche im Fenster.
    pub(in crate::app) fn comment_balloon(&mut self, ctx: &egui::Context, node: Rect, area: Rect) {
        self.review.tidy_drafts(&self.s.map);
        let id = self.s.sel;
        let threads = self.s.map.threads(id);
        if threads.is_empty() && self.review.draft(id, Slot::New).is_none() {
            self.review.balloon = None;
            return;
        }
        let k = Tok::of(self.theme());
        // rechts vom Punkt, ohne Platz dort links
        let full = BALLOON + 26.0;
        let x = if node.right() + 10.0 + full <= area.right() || node.left() - 10.0 - full < area.left() { node.right() + 10.0 } else { node.left() - 10.0 - full };
        egui::Area::new(egui::Id::unique("pj_balloon")).order(egui::Order::Middle).fixed_pos(pos2(x, node.top())).constrain_to(area.shrink(4.0)).show(ctx, |ui| {
            let shadow = egui::epaint::Shadow { offset: [0, 2], blur: 10, spread: 0, color: Color32::from_black_alpha(50) };
            egui::Frame::NONE.fill(k.window).stroke(Stroke::new(1.0, k.border)).corner_radius(10).shadow(shadow).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                ui.set_width(BALLOON);
                // sonst bliebe die Fläche so hoch wie im ersten Bild und schnitte neue Zeilen ab
                ui.set_max_height(area.height());
                let closed = pane_title(ui, "Kommentare", None, "Kommentare schließen", |ui, k| {
                    if small(ui, k, Icon::CommentsShow, "", "Alle Kommentare der Map rechts als Liste zeigen", false, true).clicked() {
                        self.run("view.comments");
                    }
                    if small(ui, k, Icon::Comment, "", "Neuer Kommentar am ausgewählten Punkt", false, true).clicked() {
                        self.run("node.commentEdit");
                    }
                });
                if closed {
                    self.review.balloon = None;
                }
                egui::ScrollArea::vertical().max_height((area.height() - 90.0).clamp(80.0, 420.0)).follow(ui, |ui| {
                    self.cards(ui, |c, ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        topic_name(ui, c, id);
                        for t in &threads {
                            c.thread(ui, t);
                        }
                        if c.review.draft(id, Slot::New).is_some() {
                            c.new_comment(ui, id);
                        }
                    });
                    // steht schon neben seinem Punkt
                    self.review.links.clear();
                });
            });
        });
    }
}
