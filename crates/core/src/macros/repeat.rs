//! „Letzten Schritt wiederholen“ wie mit F4 in Word: Die Sitzung merkt sich den letzten Befehl an
//! einem Thema ohne dessen Nummer und führt ihn am nächsten Thema noch einmal aus.

use super::*;
use crate::engine::cmd;

/// Der letzte Schritt. Ziele in den Parametern (etwa das neue Elternthema) bleiben dieselben.
#[derive(Clone, Debug)]
pub struct Last {
    steps: Vec<Step>,
    /// vom ersten Schritt angelegtes Thema: Sein erster Text gehört dazu
    made: Option<NodeId>,
    /// Nummern gelten nur auf ihrer Seite
    page: usize,
}

impl Last {
    /// Name des Schritts, wie er im Menüband steht.
    pub fn label(&self) -> &str {
        self.steps.first().map_or("", |s| label(&s.cmd))
    }
}

/// Derselbe Schritt für andere Zellen: `cells` nennt die Zellen, die an die Stelle der alten treten.
fn at_cells(step: &Step, cells: &Json) -> Step {
    let mut step = step.clone();
    if !step.cmd.starts_with("table.") {
        return step;
    }
    if let Some(o) = step.params.as_object_mut() {
        // „darunter“ und „rechts“ gelten hinter der letzten Zelle
        let after = o.get("after").and_then(Json::as_bool) == Some(true);
        let n = |key: &str| cells.get(key).and_then(Json::as_u64);
        for (key, size) in [("row", "rows"), ("col", "cols")] {
            if let (true, Some(at)) = (o.contains_key(key), n(key)) {
                o.insert(key.into(), json!(if after { at + n(size).unwrap_or(1).max(1) - 1 } else { at }));
            }
            if let (true, Some(size_now)) = (o.contains_key(size), n(size)) {
                o.insert(size.into(), json!(size_now));
            }
        }
    }
    step
}

/// Der Befehl ohne das Thema, an dem er hing; `None`, wenn er an keinem hängt oder nichts ändert.
fn step(cmd: &str, params: &Json) -> Option<Step> {
    if !allowed(cmd) || cmd == "edit.copy" || for_map(cmd) || own_id(cmd) {
        return None;
    }
    let mut params = params.clone();
    if let Some(o) = params.as_object_mut() {
        for key in ["id", "ids", "path", "find"] {
            o.remove(key);
        }
    }
    Some(Step { cmd: cmd.into(), at: Way::default(), params })
}

impl Session {
    /// Der Schritt, den `edit.repeat` wiederholt.
    fn last_step(&self) -> Option<Last> {
        let last = self.last.as_ref()?;
        if last.page == self.map.page_index {
            return Some(last.clone());
        }
        let steps = last.steps.iter().map(|s| refs::for_other_page(s, last.page)).collect::<Option<Vec<_>>>()?;
        Some(Last { steps, made: None, page: self.map.page_index })
    }

    /// Gibt es einen Schritt, der sich hier wiederholen lässt? In jedem Bild gefragt, daher ohne Kopie.
    pub fn repeats(&self) -> bool {
        self.last.as_ref().is_some_and(|l| l.page == self.map.page_index || l.steps.iter().all(|s| refs::reaches_pages(&s.cmd) || !refs::names_topic(s)))
    }

    /// Führt `run` als einen Schritt aus und merkt ihn sich, wenn er gelang. Was er selbst aufruft,
    /// gehört zu ihm.
    pub(crate) fn noting<T>(&mut self, steps: Vec<(&str, &Json)>, run: impl FnOnce(&mut Self) -> Result<T>, made: impl FnOnce(&T) -> Option<NodeId>) -> Result<T> {
        if self.noting {
            return run(self);
        }
        let mut found: Vec<Step> = Vec::new();
        let mut ids: Vec<&Json> = steps.iter().filter_map(|(_, p)| p.get("id")).collect();
        ids.dedup();
        let names: Vec<&str> = steps.iter().map(|s| s.0).collect();
        for (cmd, params) in steps {
            // derselbe Befehl an mehreren Themen ist ein Schritt
            if let Some(s) = step(cmd, params).filter(|s| !found.contains(s)) {
                found.push(s);
            }
        }
        let nodes = self.map.nodes.len();
        let skip = names.iter().any(|n| crate::track::is_no_edit(n));
        self.noting = true;
        let pages = (self.map.page_index, self.map.page_count());
        let out = self.tracked_step(skip, run);
        self.noting = false;
        // neue, gelöschte oder verschobene Seiten: Ein genanntes Thema läge jetzt woanders
        if out.is_ok() && names.iter().any(|n| matches!(*n, "page.add" | "page.delete" | "page.move")) || pages.1 != self.map.page_count() {
            self.last = self.last.take().filter(|l| l.steps.iter().all(|s| !refs::names_topic(s)));
        }
        if out.is_ok() && ids.len() > 1 && found.len() > 1 {
            // jedes Thema bekam etwas anderes: Daraus wird für ein weiteres nichts Sinnvolles
            self.last = None;
        } else if let (Ok(v), false) = (&out, found.is_empty()) {
            self.last = Some(Last { steps: found, made: made(v).filter(|&id| id >= nodes), page: self.map.page_index });
        }
        out
    }

    /// Text oder Wert, den die Oberfläche ohne Befehl eingetragen hat.
    pub(super) fn note_typed(&mut self, cmd: &str, id: NodeId, params: &Json) {
        let Some(new) = step(cmd, params).filter(|_| !self.noting) else { return };
        let page = self.map.page_index;
        match self.last.as_mut().filter(|l| l.made == Some(id) && l.page == page) {
            Some(l) => {
                l.steps.retain(|s| s.cmd != new.cmd);
                l.steps.push(new);
            }
            None => self.last = Some(Last { steps: vec![new], made: None, page: self.map.page_index }),
        }
    }
}

pub(super) fn spec() -> CommandSpec {
    cmd!("edit.repeat", "Letzten Schritt wiederholen", ["Start", "Verlauf"], Some("F4"), "{id|path|find?: Thema, ids?: [id|path], cells?: {row, col, rows?, cols?} (Zellen einer Tabelle statt der vorigen)} – den letzten Befehl an einem Thema (Format, neues Thema, Symbol …) an diesem noch einmal ausführen", can_repeat, |s, p| {
        if s.recorder.is_some() {
            return Err("Während der Aufnahme eines Makros lässt sich kein Schritt wiederholen".into());
        }
        let last = s.last_step().ok_or(NOTHING)?;
        let starts = match p.get("ids").and_then(Json::as_array) {
            Some(list) => list.iter().map(|v| s.node_ref(Some(v))).collect::<Result<Vec<_>>>()?,
            None => vec![s.target(p)?],
        };
        let (sel, requests) = (s.sel, s.ui_requests.len());
        // gilt bis zum Ende dieses Befehls, danach stellt `execute` den alten Zustand her
        (s.quiet, s.bundled) = (true, true);
        let mut focus = sel;
        let mut topics = 0;
        for &start in &starts {
            // ein früherer Durchgang kann das Thema gelöscht haben
            if !s.map.nodes[start].alive {
                continue;
            }
            focus = start;
            topics += 1;
            for step in &last.steps {
                let moved = p.get("cells").map(|c| at_cells(step, c));
                focus = play::one(s, moved.as_ref().unwrap_or(step), focus)?;
            }
        }
        s.ui_requests.truncate(requests);
        // mehrere Themen: Die Auswahl bleibt, wie sie war
        s.sel = if starts.len() > 1 && s.map.nodes[sel].alive { sel } else { focus };
        Ok(json!({"id": s.sel, "repeated": last.label(), "topics": topics}))
    })
}

const NOTHING: &str = "Es gibt noch keinen Schritt, der sich wiederholen lässt";

fn can_repeat(s: &Session, _: NodeId) -> Result<()> {
    if s.repeats() { Ok(()) } else { Err(NOTHING.into()) }
}

#[cfg(test)]
mod tests;
