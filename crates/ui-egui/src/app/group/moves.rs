//! Mehrere ausgewählte Punkte verschieben, ein- und ausklappen, duplizieren und an ihre übliche
//! Stelle zurücksetzen.

use super::*;

const AT_THE_TOP: &str = "Die ausgewählten Punkte stehen schon ganz oben";
const AT_THE_END: &str = "Die ausgewählten Punkte stehen schon ganz unten";

impl Mindfrei {
    /// Reihe, in der man `id` sieht: in der Zeichnung die Äste derselben Seite, sonst die Zeilen
    /// der Gliederung.
    pub(in crate::app) fn row(&self, id: NodeId) -> Vec<NodeId> {
        match self.s.map.nodes[id].parent {
            Some(p) if self.view != View::Map => self.s.map.nodes[p].children.clone(),
            _ => self.s.map.row_of(id),
        }
    }

    /// Nachbarn, die diese Ansicht nicht zeigt: Aufgaben ohne Termin im Gantt-Diagramm, gefilterte
    /// Karten im Kanban. Ist `id` selbst nicht zu sehen, zählen alle.
    fn hidden_beside(&self, id: NodeId, row: &[NodeId]) -> HashSet<NodeId> {
        let shown: HashSet<NodeId> = match (self.view, self.s.map.nodes[id].parent) {
            (View::Gantt, _) => self.gantt_rows().iter().map(|r| r.id).collect(),
            (View::Kanban, Some(p)) if self.board_place(id).is_some_and(|b| b.1 == Some(id)) => self.cards_shown(p).into_iter().collect(),
            _ => return HashSet::new(),
        };
        if !shown.contains(&id) {
            return HashSet::new();
        }
        row.iter().copied().filter(|c| !shown.contains(c)).collect()
    }

    /// Punkte, die sich in ihrer Reihe noch bewegen lassen, und um wie viele Plätze, bis man es
    /// sieht: Nachbarn, die die Ansicht nicht zeigt, zählen mit. Wer am Rand steht, bleibt, ebenso
    /// ausgewählte direkt dahinter. So behält ein Block seine Reihenfolge.
    fn movable(&self, forward: bool) -> Vec<(NodeId, usize)> {
        let mut ids = self.top_targets();
        if forward {
            ids.reverse();
        }
        let chosen: HashSet<NodeId> = ids.iter().copied().collect();
        let places = |i: NodeId| {
            let mut row = self.row(i);
            if forward {
                row.reverse();
            }
            let hidden = self.hidden_beside(i, &row);
            let pos = row.iter().position(|&c| c == i)?;
            let ahead = row[..pos].iter().rev().filter(|c| !chosen.contains(c));
            let mut n = 0;
            for c in ahead {
                n += 1;
                if !hidden.contains(c) {
                    return Some((i, n));
                }
            }
            None
        };
        ids.into_iter().filter_map(places).collect()
    }

    /// Ein Platz nach oben oder unten.
    pub(in crate::app) fn move_group(&mut self, id: &str) {
        let down = id == "node.down";
        let cmd = if down { "node.moveDown" } else { "node.moveUp" };
        let steps: Vec<_> = self.movable(down).into_iter().flat_map(|(i, n)| std::iter::repeat_n((cmd, self.in_view(i)), n)).collect();
        if steps.is_empty() {
            self.refuse(gates::name_of(id), if down { AT_THE_END } else { AT_THE_TOP });
        } else if self.run_steps(id, steps).is_some() {
            self.center_on = Some(self.s.sel);
        }
    }

    /// Parameter eines Befehls, der nach der Reihe geht, in der man den Punkt gerade sieht
    fn in_view(&self, id: NodeId) -> Value {
        if self.view == View::Map { json!({"id": id}) } else { json!({"id": id, "list": true}) }
    }

    /// An die erste oder letzte Stelle; mehrere behalten ihre Reihenfolge.
    pub(in crate::app) fn move_group_to_end(&mut self, id: &str) {
        let first = id == "node.moveTop";
        let mut ids = self.top_targets();
        if first {
            ids.reverse();
        }
        match self.run_steps(id, ids.into_iter().map(|i| (id, json!({"id": i}))).collect()) {
            Some(true) => self.center_on = Some(self.s.sel),
            Some(false) => self.refuse(gates::name_of(id), if first { AT_THE_TOP } else { AT_THE_END }),
            None => {}
        }
    }

    /// Eine Ebene tiefer oder höher.
    pub(in crate::app) fn shift_group(&mut self, id: &str) {
        let deeper = id == "node.indent";
        // (Punkt, Plätze bis zum Nachbarn davor)
        let mut ids: Vec<(NodeId, usize)> = if deeper { self.movable(false) } else { self.top_targets().into_iter().filter(|&i| self.s.map.depth(i) > 1).map(|i| (i, 1)).collect() };
        if ids.is_empty() {
            self.refuse(gates::name_of(id), if deeper { gates::NO_PREV } else { gates::TOP_LEVEL });
            return;
        }
        if !deeper {
            // jeder landet direkt hinter seinem Elternpunkt: von hinten, dann bleibt die Reihenfolge
            ids.reverse();
        }
        let steps = ids.into_iter().flat_map(|(i, n)| {
            let p = if deeper { self.in_view(i) } else { json!({"id": i}) };
            // an Nachbarn vorbei, die man hier nicht sieht: nicht unter einen von ihnen hängen
            std::iter::repeat_n(("node.moveUp", p.clone()), n - 1).chain([(id, p)])
        });
        let steps = steps.collect();
        if self.run_steps(id, steps).is_some() {
            self.center_on = Some(self.s.sel);
        }
    }

    /// Einklappen; sind schon alle eingeklappt, ausklappen.
    pub(in crate::app) fn fold_group(&mut self, id: &str) {
        let ids: Vec<NodeId> = self.foldable().collect();
        let open: Vec<NodeId> = ids.iter().copied().filter(|&i| !self.s.map.nodes[i].folded).collect();
        let go = if open.is_empty() { ids } else { open };
        if go.is_empty() {
            return self.refuse(gates::name_of(id), gates::NO_KIDS);
        }
        self.run_steps(id, go.into_iter().map(|i| ("node.toggleFold", json!({"id": i}))).collect());
        self.leave_folded();
    }

    /// Ausgewählte Punkte, die jetzt in einem eingeklappten stecken, sieht man nicht mehr: Die
    /// Auswahl geht auf den eingeklappten über.
    pub(in crate::app) fn leave_folded(&mut self) {
        // Gantt und Tafel zeigen Punkte auch, wenn ihr Ast in der Mindmap eingeklappt ist
        if !matches!(self.view, View::Map | View::Outline) {
            return;
        }
        let m = &self.s.map;
        let shown = |mut i: NodeId| {
            let mut at = i;
            while let Some(p) = m.nodes[i].parent {
                if m.nodes[p].folded {
                    at = p;
                }
                i = p;
            }
            at
        };
        let sel = shown(self.s.sel);
        let multi: HashSet<NodeId> = self.multi.iter().map(|&i| shown(i)).filter(|&i| i != sel).collect();
        self.s.sel = sel;
        self.multi = multi.into_iter().collect();
    }

    /// Kopie direkt hinter jedem Punkt; ausgewählt sind danach die Kopien.
    pub(in crate::app) fn duplicate_group(&mut self) {
        self.commit_edit();
        let sel = self.s.sel;
        let ids = self.top_targets();
        let steps = ids.iter().map(|i| ("edit.duplicate", json!({"id": i}))).collect();
        let Some((out, _)) = self.steps_out("edit.duplicate", steps) else { return };
        self.pick_copies(&out, &ids, sel);
        self.center_on = Some(self.s.sel);
    }

    /// Nach dem Kopieren von `ids` sind die Kopien ausgewählt, die von `lead` zuerst.
    pub(in crate::app) fn pick_copies(&mut self, out: &[Value], ids: &[NodeId], lead: NodeId) {
        let copies: Vec<NodeId> = out.iter().filter_map(|v| v["id"].as_u64()).map(|i| i as usize).collect();
        let main = ids.iter().position(|&i| i == lead).and_then(|p| copies.get(p)).or(copies.first());
        if let Some(&main) = main {
            self.s.sel = main;
            self.multi = copies.into_iter().filter(|&c| c != main).collect();
            self.sanitize_ids();
        }
    }

    /// Verschobene Punkte zurück an ihre übliche Stelle: der ausgewählten Teilbäume oder (`all`)
    /// der ganzen Map.
    pub(in crate::app) fn reset_place(&mut self, all: bool) {
        if all {
            self.commit_edit();
            self.exec("node.resetPosition", json!({"all": true}));
        } else {
            self.exec_sel("node.resetPosition", json!({}));
        }
    }

    /// Von Hand gebogene Linien wieder von selbst führen: die ausgewählte Beziehung, die der
    /// ausgewählten Teilbäume oder (`all`) alle.
    pub(in crate::app) fn reset_lines(&mut self, all: bool) {
        if all {
            self.commit_edit();
            self.exec("line.reset", json!({"all": true}));
        } else if self.picked_arrow().is_some() {
            self.run("arrow.resetBend");
        } else {
            self.exec_sel("line.reset", json!({}));
        }
    }

    /// Ausgewählte Punkte frei verschieben (Tasten); Unterpunkte gehen mit.
    pub(in crate::app) fn nudge(&mut self, dx: f64, dy: f64) {
        // die übrigen Ansichten zeigen die freie Lage nicht: nichts ungesehen verschieben
        if self.view != View::Map {
            return self.refuse(Some("Verschieben"), gates::MAP_ONLY);
        }
        if self.no_topic() {
            return self.refuse(Some("Verschieben"), self.why_no_topic());
        }
        let mut ids = self.top_targets();
        if ids.is_empty() {
            ids.push(self.s.sel);
        }
        self.run_steps("node.move", ids.into_iter().map(|i| ("node.move", json!({"id": i, "dx": dx, "dy": dy}))).collect());
    }

    /// Tasten, die einen Punkt brauchen, wenn keiner ausgewählt ist: sagen, was fehlt, statt einen
    /// unsichtbaren zu ändern.
    pub(in crate::app) fn keys_without_topic(&mut self, ctx: &egui::Context) {
        const KEYS: [(Key, &str); 7] = [
            (Key::Tab, "Unterpunkt"),
            (Key::Insert, "Unterpunkt"),
            (Key::Enter, "Nachbarpunkt"),
            (Key::F2, "Text ändern"),
            (Key::Delete, "Löschen"),
            (Key::Backspace, "Löschen"),
            (Key::Space, "Ein-/Ausklappen"),
        ];
        let what = ctx.input(|i| {
            let key = KEYS.iter().find(|(k, _)| i.modifiers.is_none() && i.key_pressed(*k)).map(|k| k.1);
            key.or_else(|| i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if !t.trim().is_empty())).then_some("Text ändern"))
        });
        match what {
            Some("Löschen") if self.picked_arrow().is_some() => self.run("node.delete"),
            Some(_) => self.refuse(what, self.why_no_topic()),
            None => {}
        }
    }
}
