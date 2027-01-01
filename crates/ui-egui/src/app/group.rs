//! Befehle an mehreren ausgewählten Punkten: Schalter bei gemischter Auswahl wie in Word,
//! Verschieben in der richtigen Reihenfolge, alles als ein Schritt im Verlauf.

use super::*;
use crate::model::Node;
use serde_json::Value;
use std::collections::HashSet;

mod moves;

/// Unterstreichen ohne die Leerzeichen, wie Strg+Umschalt+W in Word
pub(super) const WORDS_ONLY: &str = "node.underline.words";

/// Eigenschaften der Schrift, die `node.font` als Schalter kennt
const FONT_FLAGS: [(&str, &str); 4] = [("node.bold", "bold"), ("node.italic", "italic"), ("node.underline", "underline"), ("node.strike", "strike")];

impl Mindfrei {
    /// Befehle, die alle ausgewählten Punkte gemeinsam betreffen; `false`: nicht zuständig.
    pub(super) fn run_group(&mut self, id: &str) -> bool {
        if let Some((_, key)) = FONT_FLAGS.iter().find(|f| f.0 == id) {
            let on = !self.is_on(id);
            self.exec_sel("node.font", json!({ *key: on }));
            return true;
        }
        match id {
            WORDS_ONLY => {
                let on = !self.is_on(id);
                self.exec_sel("node.font", json!({"underline": if on { json!("words") } else { json!(false) }}));
            }
            "align.left" | "align.center" | "align.right" => {
                // wie in Word: noch einmal drücken stellt die übliche Ausrichtung wieder her
                let to = &id["align.".len()..];
                let v = if self.targets().into_iter().all(|i| self.s.map.nodes[i].align.as_deref() == Some(to)) { Value::Null } else { json!(to) };
                self.exec_sel("node.font", json!({"align": v}));
            }
            "node.lock" | "node.shadow" => {
                let on = !self.is_on(id);
                self.exec_sel(id, json!({ if id == "node.lock" { "locked" } else { "shadow" }: on }));
            }
            "node.callout" => self.toggle_drawn(id, |n| n.callout.is_some()),
            "node.boundary" => self.toggle_drawn(id, |n| n.boundary.is_some()),
            "node.summary" => self.toggle_drawn(id, |n| n.summary.is_some()),
            "node.up" | "node.down" => self.move_group(id),
            "node.moveTop" | "node.moveBottom" => self.move_group_to_end(id),
            "node.indent" | "node.outdent" => self.staying_seen(|a| a.shift_group(id)),
            "node.fold" => self.fold_group(id),
            "node.sortChildren" | "node.sortChildren.desc" => {
                let down = id.ends_with(".desc");
                if let Some((parent, ids)) = self.chosen_row() {
                    let step = ("node.sortChildren", json!({"id": parent, "ids": ids, "desc": down}));
                    if self.run_steps("node.sortChildren", vec![step]) == Some(false) {
                        self.no_change(gates::name_of(id), if down { "Die ausgewählten Punkte stehen schon von Z bis A" } else { "Die ausgewählten Punkte stehen schon in alphabetischer Reihenfolge" });
                    }
                    return true;
                }
                let with = |i| if down { json!({"id": i, "desc": true}) } else { json!({"id": i}) };
                let steps = self.meant(id).into_iter().map(|i| ("node.sortChildren", with(i))).collect();
                if self.run_steps("node.sortChildren", steps) == Some(false) {
                    self.no_change(gates::name_of(id), if down { "Die Unterpunkte stehen schon von Z bis A" } else { "Die Unterpunkte stehen schon in alphabetischer Reihenfolge" });
                }
            }
            "edit.duplicate" => self.duplicate_group(),
            "node.attach" => {
                let steps = self.meant(id).into_iter().map(|i| (id, json!({"id": i}))).collect();
                self.run_steps(id, steps);
                // er steht jetzt woanders, oft außerhalb des Bildes
                self.center_on = Some(self.s.sel);
            }
            "node.detach" => {
                // mehrere stehen gestaffelt, sonst lägen sie übereinander
                let free = |i: &NodeId| self.s.map.nodes[*i].free.is_none();
                let ids: Vec<NodeId> = self.top_targets().into_iter().filter(free).collect();
                let at = |i: usize| (280.0 + 40.0 * i as f64, -240.0 - 60.0 * i as f64);
                let steps = ids.into_iter().enumerate().map(|(i, n)| ("node.float", json!({"id": n, "x": at(i).0, "y": at(i).1}))).collect();
                self.run_steps(id, steps);
                self.center_on = Some(self.s.sel);
            }
            "task.milestone" => {
                let on = !self.is_on(id);
                self.exec_sel(id, json!({"on": on}));
            }
            "task.unlink" => {
                let linked = |i: &NodeId| self.s.map.nodes[*i].prop(crate::model::P_AFTER).is_some_and(|v| !v.trim().is_empty());
                let steps = self.targets().into_iter().filter(linked).map(|i| (id, json!({"to": i}))).collect();
                self.run_steps(id, steps);
            }
            "node.resetPosition" => {
                self.reset_place(false);
                self.center_on = Some(self.s.sel);
            }
            "line.reset" => self.reset_lines(false),
            _ => match id.strip_prefix("node.icon.") {
                Some(name) => {
                    recent_icons::remember(name);
                    self.toggle_group("node.icon", json!({"icon": name}), |n| n.icons.iter().any(|i| i == name));
                }
                None => return false,
            },
        }
        true
    }

    /// Eingerastet? Bei mehreren Punkten nur, wenn es für alle gilt (wie in Word); steht die
    /// Einfügemarke in einer Tabelle, zählt die Zelle.
    pub(super) fn is_on(&self, id: &str) -> bool {
        if self.no_topic() {
            return false;
        }
        if let Some(on) = self.label_is_on(id) {
            return on;
        }
        let align = id.strip_prefix("align.");
        if self.cell_cursor().is_some() {
            let cells = |f: &dyn Fn(&mindfrei_core::table::Look) -> bool| self.cell_common(|l| f(l)) == Some(true);
            match id {
                "node.bold" => return cells(&|l| l.bold),
                "node.italic" => return cells(&|l| l.italic),
                "node.underline" => return cells(&|l| l.underline),
                "node.strike" => return cells(&|l| l.strike),
                _ if align.is_some() => return cells(&|l| align == Some(l.h.id())),
                _ => {}
            }
        }
        if let Some(which) = id.strip_prefix("table.border.") {
            return self.border_on(which);
        }
        let m = &self.s.map;
        let all = |f: &dyn Fn(NodeId, &Node) -> bool| self.targets().into_iter().all(|i| f(i, &m.nodes[i]));
        match id {
            "node.bold" => all(&|i, _| m.is_bold(i, m.depth(i))),
            "node.italic" => all(&|_, n| n.italic),
            "node.underline" => all(&|_, n| n.underline),
            WORDS_ONLY => all(&|_, n| mindfrei_core::look::underline(n) == Some(mindfrei_core::look::Underline::Words)),
            "node.strike" => all(&|_, n| n.strike),
            "track.set" => m.tracking(),
            "node.lock" => all(&|_, n| n.locked()),
            "node.shadow" => all(&|_, n| n.prop(crate::model::P_SHADOW) == Some("true")),
            "node.boundary" => all(&|_, n| n.boundary.is_some()),
            "node.summary" => all(&|_, n| n.summary.is_some()),
            "node.callout" => all(&|_, n| n.callout.is_some()),
            "task.milestone" => all(&|_, n| crate::more::is_milestone(n)),
            "image.shadow" => self.meant(id).into_iter().all(|i| mindfrei_core::imaging::Frame::of(&m.nodes[i]).shadow),
            _ => match (align, id.strip_prefix("node.icon.")) {
                (Some(a), _) => all(&|i, n| n.align.as_deref().unwrap_or(if self.centered(i) { "center" } else { "left" }) == a),
                (_, Some(name)) => all(&|_, n| n.icons.iter().any(|i| i == name)),
                _ => false,
            },
        }
    }

    /// Steht der Text von sich aus mittig? So zeichnet ihn `draw/node_inner.rs`.
    fn centered(&self, id: NodeId) -> bool {
        use crate::layout::Dir;
        let m = &self.s.map;
        let dir = || self.layout_cache.as_ref().and_then(|c| c.layout.get(id)).map(|p| p.dir);
        m.depth(id) <= 1 || m.nodes[id].free.is_some() || matches!(dir(), Some(Dir::Down | Dir::Up | Dir::Spine))
    }

    /// Was alle ausgewählten Punkte gemeinsam haben; `None`, wenn sie sich unterscheiden.
    pub(super) fn common<T: PartialEq>(&self, f: impl Fn(&Self, NodeId) -> T) -> Option<T> {
        let mut ids = self.targets().into_iter();
        let first = f(self, ids.next()?);
        ids.all(|i| f(self, i) == first).then_some(first)
    }

    /// Schriftgröße (pt) der Auswahl für Größenfelder; NaN bei verschiedenen: Das Feld bleibt
    /// dann leer, wie in Word.
    pub(super) fn shown_size(&self) -> f32 {
        if let Some(pt) = self.label_size() {
            return pt;
        }
        let tenth = |v: f32| (v * 10.0).round() / 10.0;
        let size = if self.cell_cursor().is_some() {
            self.cell_common(|l| tenth(l.size.unwrap_or(mindfrei_core::table::CELL_SIZE)))
        } else {
            self.common(|a, i| tenth(crate::model::base_font_size(a.s.map.depth(i)) * a.s.map.nodes[i].font_scale.unwrap_or(1.0)))
        };
        size.unwrap_or(f32::NAN)
    }

    /// `super` oder `sub`, wenn alles Hoch- und Tiefstellbare in der Auswahl so steht, sonst `normal`.
    pub(super) fn shown_script(&self) -> &'static str {
        let texts = self.targets().into_iter().map(|i| self.s.map.nodes[i].text.as_str());
        let mut modes = texts.filter(|t| crate::more::scriptable(t)).map(crate::more::script_mode);
        let first = modes.next().unwrap_or("normal");
        if modes.all(|m| m == first) { first } else { "normal" }
    }

    /// Schriftart der Auswahl und ob sie die der Map ist; leer bei verschiedenen.
    pub(super) fn shown_font(&self) -> (String, bool) {
        let map = self.s.map.style.font.as_deref().unwrap_or(crate::fonts::DEFAULT);
        let own = |a: &Self, i: NodeId| a.s.map.nodes[i].font.clone();
        let name = self.common(|a, i| own(a, i).unwrap_or_else(|| map.into())).unwrap_or_default();
        (name, self.common(|a, i| own(a, i).is_none()) == Some(true))
    }

    /// Ausgewählte Punkte in der Reihenfolge der Map
    pub(super) fn targets_in_order(&self) -> Vec<NodeId> {
        let chosen: HashSet<NodeId> = self.targets().into_iter().collect();
        self.s.map.preorder().into_iter().filter(|i| chosen.contains(i)).collect()
    }

    /// Ausgewählte Punkte in der Reihenfolge der Map, ohne das zentrale Thema und ohne Punkte, die
    /// mit einem anderen ausgewählten ohnehin mitgehen.
    pub(super) fn top_targets(&self) -> Vec<NodeId> {
        let m = &self.s.map;
        let chosen: HashSet<NodeId> = self.targets().into_iter().collect();
        let mut out = Vec::new();
        let mut stack = vec![m.root];
        while let Some(n) = stack.pop() {
            if n != m.root && chosen.contains(&n) {
                out.push(n);
            } else {
                stack.extend(m.nodes[n].children.iter().rev());
            }
        }
        out
    }

    /// Mehrere ausgewählte Punkte nebeneinander, von denen keiner selbst etwas zu sortieren hat: Dann gilt
    /// das Sortieren ihnen, wie ausgewählten Absätzen in Word.
    pub(super) fn chosen_row(&self) -> Option<(NodeId, Vec<NodeId>)> {
        let ids = self.targets();
        let nodes = &self.s.map.nodes;
        let parent = nodes[ids[0]].parent?;
        let row = ids.len() > 1 && ids.iter().all(|&i| nodes[i].parent == Some(parent) && nodes[i].children.len() < 2);
        row.then_some((parent, ids))
    }

    /// Ausgewählte Punkte, mit denen der Befehl etwas anfangen kann: Sind auch andere dabei
    /// (Punkte ohne Bild, das zentrale Thema beim Löschen), lässt er die einfach aus.
    pub(super) fn meant(&self, cmd: &str) -> Vec<NodeId> {
        let mut ids = self.targets();
        if ids.len() < 2 {
            return ids;
        }
        if cmd == "node.delete" {
            // nur die obersten löschen – Unterpunkte gehen mit
            let top = self.top_targets();
            return if top.is_empty() { ids } else { top };
        }
        let spec = mindfrei_core::engine::find_command(cmd);
        let fits = |i: NodeId| {
            let n = &self.s.map.nodes[i];
            match cmd {
                "node.split" => i != self.s.map.root && n.text.lines().filter(|l| !l.trim().is_empty()).count() > 1,
                "node.sortChildren" | "node.sortChildren.desc" => n.children.len() > 1,
                "node.summary" => !n.children.is_empty(),
                "node.attach" => n.free.is_some(),
                "node.clearIcons" => !n.icons.is_empty(),
                _ if cmd.starts_with("image.") => n.image.is_some(),
                _ => spec.is_none_or(|c| (c.enabled)(&self.s, i).is_ok()),
            }
        };
        if ids.iter().any(|&i| fits(i)) {
            ids.retain(|&i| fits(i));
        }
        ids
    }

    /// Schalter: Haben ihn erst einige Punkte, bekommen ihn alle; sonst wechseln alle.
    fn toggle_group(&mut self, cmd: &str, params: Value, on: impl Fn(&Node) -> bool) {
        self.commit_edit();
        let ids = self.meant(cmd);
        let off: Vec<NodeId> = ids.iter().copied().filter(|&i| !on(&self.s.map.nodes[i])).collect();
        self.exec_for(if off.is_empty() { &ids } else { &off }, cmd, params);
    }

    /// Schalter für etwas, was nur die Mindmap zeichnet: Wer es anderswo einschaltet, sieht es dort,
    /// so wie Word für Formen aus der Gliederung ins Seitenlayout wechselt.
    fn toggle_drawn(&mut self, cmd: &str, on: impl Fn(&Node) -> bool) {
        let count = |a: &Self| a.targets().into_iter().filter(|&i| on(&a.s.map.nodes[i])).count();
        let before = count(self);
        self.toggle_group(cmd, json!({}), &on);
        if count(self) > before && self.view != View::Map {
            let multi = std::mem::take(&mut self.multi);
            self.show_on_map(self.s.sel);
            self.multi = multi;
        }
    }

    /// Die Schritte des Befehls `id` als einer im Verlauf; die Auswahl bleibt, wie sie war.
    /// Gesperrte Punkte bleiben, wie sie sind, das sagt dann ein Hinweis. Ergebnis: ob sich etwas
    /// geändert hat, `None`, wenn es nicht ging.
    pub(super) fn run_steps(&mut self, id: &str, steps: Vec<(&str, Value)>) -> Option<bool> {
        self.commit_edit();
        let (sel, multi) = (self.s.sel, self.multi.clone());
        let out = self.steps_out(id, steps)?;
        (self.s.sel, self.multi) = (sel, multi);
        self.sanitize_ids();
        Some(out.1)
    }

    /// Wie `run_steps`, ohne die Auswahl wiederherzustellen; dazu die Ergebnisse der Befehle.
    pub(super) fn steps_out(&mut self, id: &str, steps: Vec<(&str, Value)>) -> Option<(Vec<Value>, bool)> {
        let label = gates::name_of(id).unwrap_or(id);
        let all = steps.len();
        let locked = |s: &(&str, Value)| {
            let i = s.1["id"].as_u64().map_or(self.s.sel, |i| i as usize);
            crate::more::LOCK_GUARDED.contains(&s.0) && crate::more::locked_in(&self.s.map, i, false)
        };
        let (held, steps): (Vec<_>, Vec<_>) = steps.into_iter().partition(locked);
        // ein einzelner Befehl meldet sich selbst, auch den Grund, wenn es nicht geht
        let before = self.s.revision();
        let own = steps.iter().any(|s| self.names_selected(&s.1));
        let out = match (<[_; 1]>::try_from(steps), held.first()) {
            (Ok([(cmd, p)]), _) => vec![self.exec(cmd, p)?],
            (Err(s), Some((cmd, p))) if s.is_empty() => {
                self.exec(cmd, p.clone());
                return None;
            }
            (Err(s), _) => {
                let out = self.exec_steps(label, s)?;
                self.sel_arrow = None;
                if own {
                    self.deselected = None;
                }
                out
            }
        };
        if !held.is_empty() {
            self.left_out(label, held.len(), all, gates::LOCKED);
        }
        Some((out, self.s.revision() != before))
    }
}

#[cfg(test)]
mod tests;
