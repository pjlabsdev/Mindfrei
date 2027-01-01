//! Tastatur und Texteingabe in Gantt, Kanban und Brainstorming: Pfeile gehen durch das, was die
//! Ansicht zeigt, F2 und Enter schreiben an Ort und Stelle.

use super::*;
use crate::model::{TASK_END, TASK_START};

mod stay;

/// Dauer einer neuen Aufgabe in Arbeitstagen (ein einziger Tag wäre ein Meilenstein)
const NEW_TASK_DAYS: i64 = 5;

/// Der `n`-te Arbeitstag ab `day`; `day` selbst zählt, wenn er einer ist.
fn workday(mut day: i64, n: i64) -> i64 {
    // 1970-01-01 war ein Donnerstag: Wochentag 0 = Montag
    let weekend = |d: i64| (d + 3).rem_euclid(7) >= 5;
    let mut left = n;
    loop {
        if !weekend(day) {
            left -= 1;
            if left <= 0 {
                return day;
            }
        }
        day += 1;
    }
}

/// Grund, wenn „Auswählen“ in dieser Ansicht nichts trifft
pub(super) const NOTHING_SEEN: &str = "Hier ist nichts zu sehen, was sich auswählen lässt";

impl Mindfrei {
    /// Zeilen der Gantt-Ansicht (ohne laufendes Ziehen).
    /// Menüband, Tasten und Diagramm fragen in jedem Bild danach: Gerechnet wird nur nach einer Änderung.
    pub(super) fn gantt_rows(&self) -> Rc<Vec<crate::plan::Row>> {
        let result = self.result_map();
        let map = result.as_deref().unwrap_or(&self.s.map);
        let closed = &self.gantt_view.closed;
        let mut memo = self.gantt_view.rows.borrow_mut();
        if let Some(m) = memo.as_ref().filter(|m| m.root == map.root && m.closed == *closed && m.nodes == map.nodes) {
            return m.rows.clone();
        }
        let rows = Rc::new(crate::plan::rows(map, |id| crate::plan::dates_of(&map.nodes[id]), closed));
        *memo = Some(views::RowMemo { root: map.root, nodes: map.nodes.clone(), closed: closed.clone(), rows: rows.clone() });
        rows
    }

    /// Spalte der Tafel und, falls `id` keine Spalte ist, die Karte darin, zu der `id` gehört.
    pub(super) fn board_place(&self, id: NodeId) -> Option<(NodeId, Option<NodeId>)> {
        let root = self.s.map.root;
        let (mut card, mut cur) = (None, id);
        loop {
            let p = self.s.map.nodes.get(cur)?.parent?;
            if p == root {
                return Some((cur, card));
            }
            card = Some(cur);
            cur = p;
        }
    }

    /// Ist genau dieser Punkt auf der Tafel zu sehen (als Spalte oder Karte)?
    pub(super) fn on_board(&self, id: NodeId) -> bool {
        self.board_place(id).is_some_and(|(col, card)| card.is_none_or(|c| c == id) && (card.is_some() || col == id))
    }

    /// Spalten der Tafel, ohne als gelöscht markierte.
    pub(super) fn columns(&self) -> Vec<NodeId> {
        let result = self.result_map();
        let map = result.as_deref().unwrap_or(&self.s.map);
        map.nodes[map.root].children.clone()
    }

    /// Karten einer Spalte, wie sie der Filter gerade zeigt.
    pub(super) fn cards_shown(&self, col: NodeId) -> Vec<NodeId> {
        let filter = if self.view == View::Kanban { self.board.filter.trim().to_lowercase() } else { String::new() };
        let result = self.result_map();
        let map = result.as_deref().unwrap_or(&self.s.map);
        map.nodes[col].children.iter().copied().filter(|&c| filter.is_empty() || objects::card_matches(&map.nodes[c], &filter)).collect()
    }

    /// Pfeiltasten auf der Tafel: in der Spalte auf und ab, seitlich zur Karte auf gleicher Höhe.
    pub(super) fn navigate_board(&mut self, key: Key) {
        let cols = self.columns();
        let Some((col, card)) = self.board_place(self.s.sel) else {
            // das zentrale Thema steht nicht auf der Tafel
            if let Some(&c) = cols.first() {
                self.pick_shown(c);
            }
            return;
        };
        if card.is_some_and(|c| c != self.s.sel) {
            // tiefer liegender Punkt: zuerst zu der Karte, die ihn enthält
            return self.pick_shown(card.unwrap_or(col));
        }
        // Stelle in der Spalte: 0 ist ihr Kopf
        let cards = self.cards_shown(col);
        let at = card.map_or(0, |c| cards.iter().position(|&x| x == c).map_or(0, |i| i + 1));
        let get = |col: NodeId, cards: &[NodeId], i: usize| if i == 0 { col } else { cards.get(i - 1).copied().unwrap_or(col) };
        let next = match key {
            Key::ArrowUp => at.checked_sub(1).map(|i| get(col, &cards, i)),
            Key::ArrowDown => (at < cards.len()).then(|| get(col, &cards, at + 1)),
            _ => {
                let i = cols.iter().position(|&c| c == col).unwrap_or(0);
                let to = if key == Key::ArrowLeft { i.checked_sub(1) } else { Some(i + 1) };
                to.and_then(|i| cols.get(i)).map(|&c| {
                    let there = self.cards_shown(c);
                    get(c, &there, at.min(there.len()))
                })
            }
        };
        if let Some(n) = next {
            self.pick_shown(n);
        }
    }

    /// Pfeiltasten im Gantt-Diagramm: zeilenweise, seitlich auf- und zuklappen wie in MS Project.
    pub(super) fn navigate_gantt(&mut self, key: Key) {
        let rows = self.gantt_rows();
        let Some(pos) = rows.iter().position(|r| r.id == self.s.sel) else {
            if let Some(r) = rows.first() {
                self.pick_shown(r.id);
            }
            return;
        };
        let r = rows[pos];
        let open = r.parent && !self.gantt_view.closed.contains(&r.id);
        let next = match key {
            Key::ArrowUp => pos.checked_sub(1),
            Key::ArrowDown => Some(pos + 1),
            Key::ArrowLeft if open => return self.gantt_toggle(r.id),
            Key::ArrowLeft => self.s.map.nodes[r.id].parent.and_then(|p| rows.iter().position(|x| x.id == p)),
            Key::ArrowRight if r.parent && !open => return self.gantt_toggle(r.id),
            Key::ArrowRight if open => Some(pos + 1),
            _ => None,
        };
        if let Some(n) = next.and_then(|i| rows.get(i)) {
            self.pick_shown(n.id);
        }
    }

    /// Was die Ansicht zeigt, der Reihe nach: Zeilen, oder Spalten mit ihren Karten.
    pub(super) fn topics_shown(&self) -> Vec<NodeId> {
        match self.view {
            View::Map | View::Outline => self.visible_order(),
            View::Gantt => self.gantt_rows().iter().map(|r| r.id).collect(),
            View::Kanban | View::Brainstorm => self.columns().into_iter().flat_map(|c| std::iter::once(c).chain(self.cards_shown(c))).collect(),
        }
    }

    /// Was sich in Gantt, Kanban und Brainstorming gemeinsam auswählen lässt: nur, was man dort sieht.
    /// Filtert die Tafel, bleiben die Spalten draußen, denn mit ihnen träfe Löschen auch die
    /// ausgeblendeten Karten.
    pub(super) fn selectable(&self) -> Vec<NodeId> {
        let mut all = self.topics_shown();
        if self.view == View::Kanban && !self.board.filter.trim().is_empty() {
            let cols = self.columns();
            all.retain(|i| !cols.contains(i));
        }
        all
    }

    /// „Alles auswählen“ in diesen Ansichten. `false`: Hier ist nichts zu sehen.
    pub(super) fn select_shown(&mut self) -> bool {
        let all = self.selectable();
        let Some(&first) = all.first() else { return false };
        if !all.contains(&self.s.sel) {
            self.s.sel = first;
        }
        self.multi = all.into_iter().filter(|&i| i != self.s.sel).collect();
        (self.sel_arrow, self.deselected) = (None, None);
        self.say_selected();
        true
    }

    /// Pos1 und Strg+Ende: zum ersten oder letzten Punkt, den die Ansicht zeigt. Das zentrale Thema
    /// steht weder auf der Tafel noch ohne Termine im Gantt-Diagramm; dort ist es die erste Spalte
    /// oder Zeile.
    pub(super) fn go_to_edge(&mut self, last: bool) {
        let to = match self.view {
            View::Map | View::Outline if !last => return self.run("node.home"),
            View::Map | View::Outline => self.visible_order().last().copied(),
            _ => {
                let all = self.topics_shown();
                if last { all.last() } else { all.first() }.copied()
            }
        };
        if let Some(id) = to {
            self.pick_shown(id);
        }
    }

    /// Auswählen und ins Bild rollen.
    pub(super) fn pick_shown(&mut self, id: NodeId) {
        self.pick_topic(id);
        self.multi.clear();
        self.center_on = Some(id);
    }

    /// Klick auf eine Zeile oder Karte wie in Word und Excel: mit Strg/⌘ einzeln dazu, mit Umschalt
    /// alles dazwischen (in der gezeigten Reihenfolge `order`), sonst nur sie allein.
    pub(super) fn select_row(&mut self, id: NodeId, order: &[NodeId], m: Modifiers) {
        self.deselected = None;
        self.sel_arrow = None;
        let at = |x: NodeId| order.iter().position(|&o| o == x);
        match (at(self.s.sel), at(id)) {
            (Some(a), Some(b)) if m.shift && !m.command => {
                // der zuerst gewählte Punkt bleibt der Ausgangspunkt für die nächste Umschalt-Auswahl
                self.multi = order[a.min(b)..=a.max(b)].iter().copied().filter(|&x| x != self.s.sel).collect();
            }
            _ => self.select_click(id, m.command, false),
        }
    }

    /// Rechtsklick: Auf einem ausgewählten Punkt bleibt die ganze Auswahl, sonst gilt nur er. Was nur
    /// einen Punkt betrifft (Notiz, Kommentar, Link), gilt immer dem angeklickten.
    pub(super) fn select_for_menu(&mut self, id: NodeId) {
        if self.multi.remove(&id) {
            self.multi.insert(self.s.sel);
        } else if id != self.s.sel {
            self.multi.clear();
        }
        self.pick_topic(id);
    }

    /// Tasten für Text und Aufgaben in Gantt, Kanban und Brainstorming.
    pub(super) fn view_keys(&mut self, ctx: &egui::Context) {
        let plain = |k: Key| ctx.input_mut(|i| exact::take(i, Modifiers::NONE, k));
        // was die Ansicht nicht zeigt, ändern die Tasten auch nicht
        let gantt = self.view == View::Gantt;
        let shown = if gantt { self.gantt_rows().iter().any(|r| r.id == self.s.sel) } else { self.on_board(self.s.sel) };
        if !shown || egui::Popup::is_any_open(ctx) {
            return;
        }
        // eine ausgewählte oder entstehende Verknüpfung nimmt Entf für sich
        let linking = gantt && (self.gantt_links.sel.is_some() || self.gantt_links.from.is_some());
        if plain(Key::F2) {
            self.run("node.edit");
        } else if plain(Key::Enter) {
            // auf dem Kopf einer Spalte: erste Karte darin
            let head = !gantt && self.board_place(self.s.sel).is_some_and(|p| p.1.is_none());
            self.run(if head { "node.child" } else { "node.sibling" });
        } else if plain(Key::Insert) {
            self.run("node.child");
        } else if !linking && (plain(Key::Delete) || plain(Key::Backspace)) {
            self.run("node.delete");
        }
    }

    /// Bearbeiten dort beginnen, wo die Ansicht den Punkt zeigt. `false`: Es geht wie in der Map weiter.
    pub(super) fn edit_in_view(&mut self, id: NodeId, text: &str) -> bool {
        match self.view {
            View::Map | View::Outline => false,
            View::Kanban | View::Brainstorm if self.on_board(id) => {
                self.unfilter_for(id);
                self.board.edit = Some((id, text.to_string(), true));
                self.pick_shown(id);
                true
            }
            View::Gantt if self.gantt_rows().iter().any(|r| r.id == id) => false,
            // hier nicht zu sehen: die Map zeigt, was man schreibt
            _ => {
                self.view = View::Map;
                false
            }
        }
    }

    /// Neuer Punkt im Gantt-Diagramm: ohne Termin wäre er dort nicht zu sehen. Er beginnt nach der
    /// Aufgabe `after`, sonst mit seinem Elternpunkt, sonst heute, und gehört zum Schritt „Anlegen“.
    fn date_new_task(&mut self, id: NodeId, after: Option<NodeId>) {
        let own = |i: NodeId| {
            let (s, e) = crate::plan::dates_of(&self.s.map.nodes[i]);
            s.or(e).zip(e.or(s))
        };
        let from = after
            .and_then(own)
            .map(|d| d.1 + 1)
            .or_else(|| self.s.map.nodes[id].parent.and_then(own).map(|d| d.0))
            .or_else(views::current_day)
            .unwrap_or(0);
        let start = workday(from, 1);
        let (start, end) = (crate::plan::day_iso(start), crate::plan::day_iso(workday(start, NEW_TASK_DAYS)));
        let n = &mut self.s.map.nodes[id];
        n.set_attr(TASK_START, Some(&start));
        n.set_attr(TASK_END, Some(&end));
        self.s.rec_append("node.task", id, json!({"start": start, "end": end}));
    }

    /// Mit `cmd` Punkte einfügen, so dass man sie sieht: Auf der Tafel und im Gantt-Diagramm kommt es hinter die
    /// ausgewählte Karte oder Aufgabe, unter ihr wäre es verborgen. Aufgaben ohne Termin bekommen einen.
    pub(super) fn insert_into_view(&mut self, cmd: &str, mut p: serde_json::Value) -> Option<serde_json::Value> {
        let sel = self.s.sel;
        let behind = match self.view {
            View::Map | View::Outline => false,
            View::Gantt => self.gantt_rows().iter().any(|r| r.id == sel && !r.summary),
            View::Kanban | View::Brainstorm => self.board_place(sel).is_some_and(|b| b.1 == Some(sel)),
        };
        if behind {
            p["behind"] = true.into();
        }
        let first = self.s.map.nodes.len();
        let done = self.exec(cmd, p)?;
        if self.view == View::Gantt {
            let fresh: Vec<NodeId> = (first..self.s.map.nodes.len()).filter(|&i| self.alive(i) && self.s.map.nodes[i].parent.is_some_and(|p| p < first)).collect();
            let mut after = behind.then_some(sel);
            for id in fresh {
                self.s.map.nodes[id].parent.map(|p| self.gantt_view.closed.remove(&p));
                if !self.gantt_rows().iter().any(|r| r.id == id) {
                    self.date_new_task(id, after);
                }
                after = Some(id);
            }
        }
        self.unfilter_for(self.s.sel);
        Some(done)
    }

    /// Blendet der Filter der Tafel den neuen oder zu ändernden Punkt aus, endet er: Sonst schriebe
    /// man ungesehen, und Eingefügtes schiene zu fehlen.
    fn unfilter_for(&mut self, id: NodeId) {
        if self.view == View::Kanban && self.on_board(id) && !self.topics_shown().contains(&id) {
            self.board.filter.clear();
        }
    }

    /// Punkt mit `cmd` anlegen und gleich beschriften.
    pub(super) fn add_and_edit(&mut self, cmd: &str, p: serde_json::Value) {
        self.commit_edit();
        self.finish_card(true);
        let from = self.s.sel;
        let Some(v) = self.exec(cmd, p) else { return };
        let Some(id) = v["id"].as_u64().map(|i| i as usize).filter(|&i| self.alive(i)) else { return };
        if self.view == View::Gantt && cmd != "node.addParent" {
            let parent = self.s.map.nodes[id].parent;
            // zugeklappt sähe man die neue Aufgabe nicht
            parent.map(|p| self.gantt_view.closed.remove(&p));
            self.date_new_task(id, Some(from).filter(|&f| Some(f) != parent));
        }
        self.start_edit(id, true, None);
        self.born = Some((id, from));
    }

    /// Schaltfläche „Neue Aufgabe“ im Register Gantt: nach der ausgewählten, unter einem Sammelbalken.
    pub(super) fn add_task(&mut self) {
        let rows = self.gantt_rows();
        match rows.iter().find(|r| r.id == self.s.sel).or(rows.last()) {
            Some(r) if r.summary => {
                self.s.sel = r.id;
                self.run("node.child");
            }
            Some(r) => {
                self.s.sel = r.id;
                self.run("node.sibling");
            }
            None => {
                self.s.sel = self.s.map.root;
                self.run("node.child");
            }
        }
    }

    /// Text einer Karte übernehmen (`keep`) oder verwerfen. Eine eben angelegte Karte ohne Text
    /// verschwindet wieder, Anlegen und erster Text sind ein Schritt im Verlauf.
    pub(super) fn finish_card(&mut self, keep: bool) {
        let Some((id, text, _)) = self.board.edit.take() else { return };
        if !self.alive(id) {
            return;
        }
        let text = text.trim().to_string();
        // auch Esc behält, was geschrieben ist
        let keep = keep || !text.is_empty();
        if self.s.map.nodes[id].text.is_empty() {
            self.edit = Some(Edit { id, text: text.clone(), focus: false, created: true });
            if keep && !text.is_empty() {
                self.commit_edit();
            } else {
                self.cancel_edit();
            }
        } else if keep && !text.is_empty() && text != self.s.map.nodes[id].text {
            self.end_writing(id, |app| {
                app.exec("node.edit", json!({"id": id, "newText": text}));
            });
        }
    }

    /// Ansicht gewechselt: angefangene Eingaben der vorigen gelten.
    pub(super) fn settle_view(&mut self) {
        if self.view != View::Outline {
            self.outline_drag = None;
        }
        let board = matches!(self.view, View::Kanban | View::Brainstorm);
        if !board && self.board.edit.is_some() {
            self.finish_card(true);
        }
        if board && self.edit.is_some() {
            self.commit_edit();
        }
        // die Sprechblase mit den Kommentaren hängt an der Zeichnung; ungesehen nähme sie neue Kommentare auf
        if self.view != View::Map {
            self.review.balloon = None;
        }
        self.arrive();
    }
}

#[cfg(test)]
mod tests;
