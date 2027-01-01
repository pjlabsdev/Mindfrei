//! Rückgängig, Text bearbeiten, Punkte anlegen, Navigation.

use super::*;

/// Seite, ausgewählter Punkt und ob gerade in ihm oder einer Zelle geschrieben wird.
pub(super) struct TbFrom {
    page: (u32, usize),
    sel: NodeId,
    writing: bool,
    cell: bool,
}

impl Mindfrei {
    // ---------- Bearbeiten ----------

    pub(super) fn undo(&mut self) {
        self.commit_edit();
        if self.step_history("edit.undo", json!({})) {
            self.status = "Rückgängig".into();
        }
    }

    pub(super) fn redo(&mut self) {
        self.commit_edit();
        if self.step_history("edit.redo", json!({})) {
            self.status = "Wiederholt".into();
        }
    }

    /// Nach einem Klick ins Leere der Map oder auf eine Beziehung ist kein Punkt ausgewählt, bis
    /// wieder einer gewählt wird. Die übrigen Ansichten zeigen immer einen ausgewählten Punkt.
    pub(super) fn no_topic(&self) -> bool {
        self.view == View::Map && self.deselected == Some(self.s.sel) && self.multi.is_empty() && self.edit.is_none()
    }

    /// Ist gar nichts ausgewählt, auch keine Beziehung?
    pub(super) fn nothing_selected(&self) -> bool {
        self.no_topic() && self.sel_arrow.is_none()
    }

    /// Auswahl aufheben. Befehle für die ganze Map gehen weiter; was einen Punkt braucht, sagt es.
    pub(super) fn deselect(&mut self) {
        self.commit_written();
        self.sel_arrow = None;
        self.multi.clear();
        self.s.sel = self.s.map.root;
        self.deselected = Some(self.s.sel);
        self.mini_hidden_for = Some(self.s.sel);
    }

    /// Beziehung der Map auswählen. Sie ist dann allein ausgewählt, sonst träfe „Löschen“ den Punkt.
    pub(super) fn pick_arrow(&mut self, i: usize) {
        self.deselect();
        self.sel_arrow = Some(i);
    }

    /// Lässt sich der Text von `id` bearbeiten (vorhanden, aktiv, nicht gesperrt)?
    fn editable(&mut self, id: NodeId) -> bool {
        let Some(n) = self.s.map.nodes.get(id).filter(|n| n.alive) else { return false };
        if n.locked() {
            self.refuse(Some("Text ändern"), gates::LOCKED);
            return false;
        }
        true
    }

    pub(super) fn start_edit(&mut self, id: NodeId, created: bool, initial: Option<String>) {
        self.born = None;
        self.deselected = None;
        self.commit_edit();
        if !self.editable(id) {
            return;
        }
        let text = initial.unwrap_or_else(|| self.s.map.nodes[id].text.clone());
        if self.edit_in_view(id, &text) {
            return;
        }
        self.pick_topic(id);
        self.edit = Some(Edit { id, text, focus: true, created });
        self.center_on = Some(id);
    }

    /// Schriftkopf einschalten und sein Kontext-Register zeigen; `field` gleich bearbeiten.
    pub(super) fn open_title_block(&mut self, field: Option<usize>) {
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        // auch ein eingeschalteter Schriftkopf fehlt, solange die Arbeitsfläche kein Blatt hat
        if !ps.canvas || !ps.title_block.visible() {
            self.exec_sheet("style.paper", json!({"titleBlock": {"on": true}}));
        }
        self.page_tools = false;
        self.grid_tools = false;
        self.tb_tools = true;
        self.ribbon_tab = ribbon::TB_TAB;
        self.ribbon_collapsed = false;
        if let Some(f) = field {
            self.start_tb_edit(f);
        }
    }

    /// Register „Schriftkopf“ in der Leiste wie ein Kontextregister in Office: direkt nach dem
    /// Einfügen und danach nur, solange der Schriftkopf angeklickt ist.
    pub(super) fn tb_tab_shown(&self) -> bool {
        self.tb_tools
    }

    /// Kontext-Register Format: nur solange ein Punkt ausgewählt ist, dessen Aussehen es
    /// ändert (wie „Formformat“ in Office). Nach einem Klick ins Leere, bei gewählter Beziehung
    /// und beim Bearbeiten des Schriftkopfs verschwindet es.
    pub(super) fn pt_tab_shown(&self) -> bool {
        let has_topic = self.s.map.nodes.get(self.s.sel).is_some_and(|n| n.alive);
        if self.tb_tools || !has_topic {
            return false;
        }
        // gewählte Beziehungen gibt es nur auf der Map-Arbeitsfläche
        let arrow_only = self.view == View::Map && self.sel_arrow.is_some() && self.multi.is_empty();
        !arrow_only && !self.no_topic()
    }

    /// Ausgewählte Beziehung der Map-Arbeitsfläche.
    pub(super) fn picked_arrow(&self) -> Option<usize> {
        self.sel_arrow.filter(|&i| self.view == View::Map && i < self.s.map.arrows.len())
    }

    /// Kontext-Register Linienformat: nur solange eine Beziehung ausgewählt ist.
    pub(super) fn line_tab_shown(&self) -> bool {
        !self.tb_tools && self.picked_arrow().is_some()
    }

    /// Ausgewählte Beziehung hinter Themen und Text legen oder wieder davor.
    pub(super) fn layer_arrow(&mut self, id: &str) {
        match self.picked_arrow() {
            Some(i) => {
                self.exec("arrow.style", json!({"index": i, "back": id == "arrow.back"}));
            }
            None => self.refuse(gates::name_of(id), gates::NO_RELATION),
        }
    }

    pub(super) fn remove_arrow(&mut self, i: usize) {
        self.exec("arrow.remove", json!({"index": i}));
        self.sel_arrow = None;
    }

    /// Kontext-Register Bildformat: nur solange der ausgewählte Punkt ein Bild oder Clipart hat.
    /// Bilder zeigt nur die Mindmap.
    pub(super) fn im_tab_shown(&self) -> bool {
        self.view == View::Map && self.pt_tab_shown() && self.s.map.nodes[self.s.sel].image.is_some()
    }

    /// Register Bildformat aufschlagen (nach dem Einfügen und beim Doppelklick auf ein Bild).
    pub(super) fn open_picture_tab(&mut self) {
        if self.im_tab_shown() {
            self.ribbon_tab = ribbon::IM_TAB;
            self.ribbon_collapsed = false;
        }
    }

    /// Punkt in einer Nebenansicht (Gliederung, Gantt) wählen: hebt eine leere Auswahl und
    /// eine gewählte Beziehung der Map auf.
    pub(super) fn pick_topic(&mut self, id: NodeId) {
        self.s.sel = id;
        self.deselected = None;
        self.sel_arrow = None;
    }

    /// Seitenleiste mit den Eigenschaften des Punkts zeigen, damit ein Befehl in ein Feld darin führen
    /// kann: Vollbild und Schriftkopf-Werkzeuge verdecken sie sonst.
    pub(super) fn open_topic_pane(&mut self) {
        if self.zen {
            self.run("view.zen");
        }
        if self.tb_tools {
            self.close_title_block();
        }
        self.backstage = None;
        self.show_panel = true;
    }

    /// Formatbereich auf einer Seite öffnen.
    pub(super) fn open_format_pane(&mut self, page: inspector::Page) {
        self.commit_edit();
        self.open_topic_pane();
        self.pane_page = page;
    }

    /// Ist der Formatbereich zu sehen (nicht der Reiter „Inhalt“)?
    pub(super) fn format_pane_open(&self) -> bool {
        self.show_panel && !self.tb_tools && self.pane_page != inspector::Page::Content
    }

    /// Vollbild verlassen, wenn der Befehl einen Bereich zeigt, den es dort nicht gibt; `true`, wenn der
    /// Bereich schon offen war und der Befehl ihn nur wieder schließen würde.
    pub(super) fn leave_zen_for(&mut self, id: &str) -> bool {
        let open = match id {
            "find" | "help.manual" | "comment.next" | "comment.prev" => false,
            "node.commentEdit" | "comment.reply" | "comment.edit" => false,
            "view.comments" => self.review.comments,
            "view.changes" => self.review.changes,
            "view.slides" => self.slides.open,
            "view.panel" => self.show_panel,
            _ => return false,
        };
        self.run("view.zen");
        open
    }

    /// Kontext-Register schließen, offene Bearbeitung übernehmen.
    pub(super) fn close_title_block(&mut self) {
        self.commit_tb_edit();
        self.tb_tools = false;
        self.tb_sel = None;
        if self.ribbon_tab == ribbon::TB_TAB {
            self.ribbon_tab = self.core_tab;
        }
    }

    /// Ein Befehl führt von den Schriftkopf-Werkzeugen zu einem Punkt oder in eine Tabelle: Dann gilt deren
    /// Register und Seitenleiste, wie nach einem Klick darauf.
    pub(super) fn title_block_tick(&mut self) {
        let now = self.tb_tools.then(|| TbFrom { page: (self.document, self.s.map.page_index), sel: self.s.sel, writing: self.edit.is_some(), cell: self.cell_cursor().is_some() });
        if let (Some(was), Some(now)) = (&self.tb_from, &now) {
            if was.page == now.page && (was.sel != now.sel || now.writing && !was.writing || now.cell && !was.cell) {
                self.close_title_block();
                self.tb_from = None;
                return;
            }
        }
        self.tb_from = now;
    }

    pub(super) fn start_tb_edit(&mut self, field: usize) {
        self.commit_tb_edit();
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        if let Some((l, v)) = ps.title_block.fields.get(field) {
            self.commit_edit();
            self.tb_sel = Some(field);
            self.tb_edit = Some(TbEdit { field, label: crate::i18n::tr_dyn(l).to_string(), value: v.clone(), focus: true, typed: false });
        }
    }

    /// Bearbeitetes Feld übernehmen (ein Rückgängig-Schritt).
    pub(super) fn commit_tb_edit(&mut self) {
        let Some(e) = self.tb_edit.take() else { return };
        let ps = self.s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
        let Some((ol, ov)) = ps.title_block.fields.get(e.field) else { return };
        // unveränderte Bezeichnung behält ihren deutschen Schlüssel (wird übersetzt gezeichnet)
        let label = if crate::i18n::tr_dyn(ol) == e.label.as_str() { ol.clone() } else { e.label.trim().to_string() };
        if label != *ol || e.value != *ov {
            self.exec("style.paper", json!({"titleBlock": {"set": {"index": e.field, "label": label, "value": e.value}}}));
        }
    }

    /// Wie `commit_edit`, für einen Klick daneben: Ein eben angelegter Punkt ohne Text verschwindet
    /// gleich danach mit seinem Feld, statt leer stehen zu bleiben.
    pub(super) fn commit_written(&mut self) {
        if !self.edit.as_ref().is_some_and(|e| e.created && e.text.trim().is_empty()) {
            self.commit_edit();
        }
    }

    /// Das Schreiben an `id` beenden. Ist inzwischen ein anderer Punkt ausgewählt, etwa der eben
    /// angeklickte, bleibt er es; sonst träfe „Löschen“ den falschen.
    pub(super) fn end_writing(&mut self, id: NodeId, end: impl FnOnce(&mut Self)) {
        let chosen = (self.s.sel != id).then(|| (self.s.sel, self.multi.clone(), self.deselected));
        end(self);
        if let Some((sel, multi, deselected)) = chosen.filter(|c| self.alive(c.0)) {
            (self.s.sel, self.multi, self.deselected) = (sel, multi, deselected);
            self.sanitize_ids();
        }
    }

    pub(super) fn commit_edit(&mut self) {
        // auch der Text einer Karte: Druck und Export zeigten sonst noch den alten
        if self.board.edit.is_some() {
            self.finish_card(true);
        }
        self.flush_cell();
        self.commit_label_edit();
        let Some(mut e) = self.edit.take() else { return };
        self.auto_finish(e.id, &mut e.text);
        // inzwischen gelöscht oder gesperrt: die Eingabe verwerfen, ohne Verlaufseintrag
        if !self.editable(e.id) {
            return;
        }
        let new = e.text.trim_end().to_string();
        if new == self.s.map.nodes[e.id].text {
            return;
        }
        if e.created {
            // eben angelegt: Anlegen und erster Text sind ein gemeinsamer Rückgängig-Schritt
            self.s.map.nodes[e.id].text = new.clone();
            self.s.dirty = true;
            self.s.rec_append("node.edit", e.id, json!({"newText": new}));
            self.run_search();
        } else {
            self.end_writing(e.id, |app| {
                app.exec("node.edit", json!({"id": e.id, "newText": new}));
            });
        }
    }

    /// Esc beendet das Schreiben und behält den Text, wie in Word; Strg+Z nimmt ihn zurück. Ein leeres
    /// Feld lässt alles, wie es war.
    pub(super) fn cancel_edit(&mut self) {
        if self.edit.as_ref().is_some_and(|e| !e.text.trim().is_empty()) {
            return self.commit_edit();
        }
        if let Some(e) = self.edit.take() {
            self.end_writing(e.id, |app| app.drop_new(&e));
        }
    }

    /// Eben angelegt und nichts eingegeben: den Punkt wieder wegnehmen.
    fn drop_new(&mut self, e: &Edit) {
        let n = &self.s.map.nodes[e.id];
        if e.created && n.text.is_empty() {
            // eben angelegt und nichts eingegeben: den Schritt „Anlegen“ ganz zurücknehmen
            let was_new = self.s.undo.last().is_some_and(|(_, m)| m.nodes.len() <= e.id || !m.nodes[e.id].alive);
            // zurück zum Punkt, von dem aus angelegt wurde
            let from = self.born.take().filter(|b| b.0 == e.id).map(|b| b.1).filter(|&i| self.alive(i));
            let back_to = from.or(n.children.first().copied()).or(n.parent).unwrap_or(self.s.map.root);
            if was_new {
                if let Some((_, m)) = self.s.undo.pop() {
                    self.s.map = m;
                    self.s.sel = back_to;
                    // die Map ist wieder wie vor dem Anlegen, also auch nicht mehr geändert als vorher
                    self.s.dirty = self.s.dirty_before;
                    self.s.rec_undone();
                }
            } else if n.children.is_empty() {
                if let Some(next) = self.s.map.remove(e.id) {
                    self.s.sel = next;
                }
            }
            self.s.fix_selection();
            self.sanitize_ids();
        }
    }

    pub(super) fn add_child(&mut self) {
        self.add_and_edit("node.addChild", json!({}));
    }

    pub(super) fn add_sibling(&mut self) {
        self.add_and_edit("node.addSibling", json!({}));
    }

    /// Löscht die ausgewählte Beziehung, sonst die ausgewählten Punkte.
    pub(super) fn delete_selected(&mut self) {
        match self.picked_arrow() {
            Some(i) => self.remove_arrow(i),
            None => self.exec_sel("node.delete", json!({})),
        }
    }

    pub(super) fn toggle_fold(&mut self, id: NodeId) {
        if self.s.map.nodes[id].children.is_empty() || id == self.s.map.root {
            return;
        }
        self.pick_topic(id);
        self.exec("node.toggleFold", json!({"id": id}));
    }

    pub(super) fn set_fold_all(&mut self, folded: bool) {
        self.commit_edit();
        self.fold_by(if folded { "view.collapseAll" } else { "view.expandAll" }, json!({}));
    }

    /// Ein Befehl, der viele Äste ein- oder ausklappt. Was danach verschwunden ist, bleibt nicht
    /// ausgewählt, sonst löschte die nächste Taste es ungesehen.
    pub(super) fn fold_by(&mut self, cmd: &str, params: serde_json::Value) {
        let was = (self.s.sel, self.multi.clone());
        if self.exec(cmd, params).is_some() {
            (self.s.sel, self.multi) = was;
            self.leave_folded();
        }
        self.fit_next = true;
    }

    pub(super) fn reveal(&mut self, id: NodeId) {
        let mut p = self.s.map.nodes[id].parent;
        while let Some(x) = p {
            self.s.map.nodes[x].folded = false;
            p = self.s.map.nodes[x].parent;
        }
    }

    pub(super) fn run_search(&mut self) {
        // dieselbe Suche nach einem Befehl: Der nächste Treffer bleibt der nächste
        let old = if self.review.searched == self.search { self.hit_pos } else { 0 };
        let shown = old.checked_sub(1).and_then(|i| self.review.stops.get(i)).copied();
        self.review.searched.clone_from(&self.search);
        self.review.found = self.s.map.search_pages(&self.search, Default::default(), self.every_page);
        self.review.stops = self.review.found.iter().map(|h| (h.page, h.id)).collect();
        self.review.stops.dedup();
        let (stops, here) = (&self.review.stops, self.s.map.page_index);
        // auf der Zeichnung stehen nur die der offenen Seite
        self.hits = stops.iter().filter(|s| s.0 == here).map(|s| s.1).collect();
        self.review.first = stops.iter().position(|s| s.0 >= here).unwrap_or(0);
        // ist der gezeigte keiner mehr, rückt der nächste an seine Stelle
        self.hit_pos = shown.map_or(0, |id| stops.iter().position(|&h| h == id).map_or(old - 1, |i| i + 1).min(stops.len()));
    }

    pub(super) fn next_hit(&mut self) {
        if self.has_hits("Nächster Treffer") {
            let next = if self.hit_pos == 0 { self.review.first } else { self.hit_pos };
            self.show_hit(next % self.review.stops.len());
        }
    }

    /// Gibt es Treffer? Sonst sagt ein Hinweis, warum nicht.
    fn has_hits(&mut self, what: &str) -> bool {
        let g = self.gate("find.next");
        if let Some(why) = g.reason() {
            self.refuse(Some(what), why);
        }
        g.open()
    }

    pub(super) fn prev_hit(&mut self) {
        let n = self.review.stops.len();
        if self.has_hits("Voriger Treffer") {
            // vor dem ersten Treffer geht es am Ende weiter
            let shown = if self.hit_pos == 0 { self.review.first } else { self.hit_pos - 1 };
            self.show_hit((shown + n - 1) % n);
        }
    }

    /// Treffer Nummer `i` zeigen; `hit_pos` ist danach der nächste.
    fn show_hit(&mut self, i: usize) {
        let (page, id) = self.review.stops[i];
        self.hit_pos = i + 1;
        self.go_to_page(page, id);
    }

    /// Pfeiltasten: in der Map räumlich zum nächsten Punkt in dieser Richtung, in der Gliederung zeilenweise.
    pub(super) fn navigate(&mut self, key: Key) {
        if self.no_topic() {
            // erster Pfeil nach einem Klick ins Leere zeigt wieder das zentrale Thema
            self.deselected = None;
            self.sel_arrow = None;
            return;
        }
        match self.view {
            View::Gantt => return self.navigate_gantt(key),
            View::Kanban | View::Brainstorm => return self.navigate_board(key),
            View::Map | View::Outline => {}
        }
        // mehrere ausgewählt: wie in Office bleibt danach nur der Punkt, zu dem die Taste führt
        self.multi.clear();
        if self.view != View::Map {
            let order = self.visible_order();
            let Some(pos) = order.iter().position(|&i| i == self.s.sel) else { return };
            let t = match key {
                Key::ArrowUp => pos.checked_sub(1).map(|p| order[p]),
                Key::ArrowDown => order.get(pos + 1).copied(),
                Key::ArrowLeft => self.s.map.nodes[self.s.sel].parent,
                Key::ArrowRight => self.s.map.nodes[self.s.sel].children.first().copied().filter(|_| !self.s.map.nodes[self.s.sel].folded),
                _ => None,
            };
            if let Some(t) = t {
                self.pick_shown(t);
            }
            return;
        }
        let Some(layout) = &self.last_layout else { return };
        let Some(cur) = layout.get(self.s.sel) else { return };
        let (cx, cy) = cur.rect.center();
        let (dx, dy) = match key {
            Key::ArrowRight => (1.0, 0.0),
            Key::ArrowLeft => (-1.0, 0.0),
            Key::ArrowDown => (0.0, 1.0),
            _ => (0.0, -1.0),
        };
        let mut best: Option<(f32, NodeId)> = None;
        for p in &layout.placed {
            if p.id == self.s.sel {
                continue;
            }
            let (px, py) = p.rect.center();
            let (vx, vy) = (px - cx, py - cy);
            let along = vx * dx + vy * dy;
            if along <= 4.0 {
                continue;
            }
            let across = (vx * dy - vy * dx).abs();
            let score = along + across * 2.5;
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, p.id));
            }
        }
        if let Some((_, t)) = best {
            self.s.sel = t;
            self.center_on = Some(t);
        }
    }

    /// Sichtbare Punkte in Lesereihenfolge (für Gliederung und Tastatur).
    pub(super) fn visible_order(&self) -> Vec<NodeId> {
        let seen = self.seen_map();
        let map = seen.as_deref().unwrap_or(&self.s.map);
        let mut out = Vec::new();
        let mut stack = vec![self.view_root.unwrap_or(map.root)];
        while let Some(n) = stack.pop() {
            out.push(n);
            if !map.nodes[n].folded {
                for &c in map.nodes[n].children.iter().rev() {
                    stack.push(c);
                }
            }
        }
        out
    }
}

impl Mindfrei {
    pub(super) fn finish_edit(&mut self, finish: Option<bool>, then_child: bool) {
        match finish {
            Some(true) => {
                let id = self.edit.as_ref().map(|e| e.id);
                let created = self.edit.as_ref().map(|e| e.created).unwrap_or(false);
                let empty = self.edit.as_ref().map(|e| e.text.trim().is_empty()).unwrap_or(false);
                if created && empty {
                    self.cancel_edit();
                } else {
                    self.commit_edit();
                    if then_child {
                        if let Some(id) = id {
                            self.s.sel = id;
                            self.add_child();
                        }
                    }
                }
            }
            Some(false) => self.cancel_edit(),
            None => {}
        }
    }
}
