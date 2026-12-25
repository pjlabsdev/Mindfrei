//! Aufzeichnen: Die Sitzung meldet jeden gelungenen Befehl und jeden Schritt im Verlauf.

use super::*;

/// Eine laufende Aufnahme.
#[derive(Clone, Debug, Default)]
pub struct Recorder {
    /// Was Rückgängig zusammen zurücknimmt, steht in einer Gruppe.
    groups: Vec<Group>,
    /// zurückgenommene Gruppen, für Wiederholen
    undone: Vec<Vec<Group>>,
    /// Thema des letzten Schritts; `None` nach einem Wechsel des Dokuments
    focus: Option<NodeId>,
    /// ein Befehl läuft gerade: was er selbst aufruft, gehört zu ihm
    busy: bool,
    /// Seite, auf der `focus` liegt
    page: usize,
}

#[derive(Clone, Debug, Default)]
struct Group {
    steps: Vec<Recorded>,
    /// ergab einen Schritt im Verlauf
    undo: bool,
    /// direkte Änderung ohne Befehl (z. B. mit der Maus gezogen)
    skipped: bool,
    /// Thema vor und nach der Gruppe
    before: Option<NodeId>,
    after: Option<NodeId>,
}

#[derive(Clone, Debug)]
struct Recorded {
    step: Step,
    target: NodeId,
    /// Live-Schritt eines Reglers: Der nächste gleiche ersetzt ihn.
    live: bool,
}

/// Quittung für einen laufenden Befehl; `None` innen = läuft in einem anderen oder ohne Aufnahme.
#[must_use]
pub(crate) struct Ticket(Option<Option<Pending>>);

/// Was vor dem Ausführen eines Befehls feststeht.
struct Pending {
    step: Step,
    target: NodeId,
    parent: Option<NodeId>,
    focus: NodeId,
    nodes: usize,
}

impl Recorder {
    pub fn new(s: &Session) -> Self {
        Recorder { focus: Some(s.sel), page: s.map.page_index, ..Default::default() }
    }

    pub fn steps(&self) -> Vec<Step> {
        self.groups.iter().flat_map(|g| g.steps.iter().map(|r| r.step.clone())).collect()
    }

    /// Zahl der aufgezeichneten Schritte
    pub fn len(&self) -> usize {
        self.groups.iter().map(|g| g.steps.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Änderungen, die sich nicht aufzeichnen ließen
    pub fn skipped(&self) -> usize {
        self.groups.iter().filter(|g| g.skipped).count()
    }

    /// Die Aufnahme geht in einem anderen Dokument weiter.
    pub fn new_document(&mut self) {
        self.focus = None;
        self.undone.clear();
        // Rückgängig reicht nicht in das alte Dokument zurück
        self.groups.iter_mut().for_each(|g| g.undo = false);
    }

    fn begin(&mut self) {
        self.groups.push(Group { before: self.focus, after: self.focus, ..Default::default() });
    }

    fn undo(&mut self) {
        let mut gone = Vec::new();
        if !self.groups.iter().any(|g| g.undo) {
            return;
        }
        while let Some(g) = self.groups.pop() {
            let last = g.undo;
            self.focus = g.before;
            gone.push(g);
            if last {
                break;
            }
        }
        self.undone.push(gone);
    }

    fn redo(&mut self) {
        if let Some(gone) = self.undone.pop() {
            self.groups.extend(gone.into_iter().rev());
            self.focus = self.groups.last().and_then(|g| g.after);
        }
    }
}

/// Meldungen der Sitzung an eine laufende Aufnahme.
impl Session {
    /// Neue Gruppe: ein Befehl oder mehrere, die zusammen ein Verlaufsschritt werden.
    pub(crate) fn rec_begin(&mut self, cmd: &str) {
        if let Some(r) = self.recorder.as_mut().filter(|r| !r.busy && allowed(cmd)) {
            r.begin();
        }
    }

    /// Die letzte Gruppe hat einen Schritt im Verlauf ergeben.
    pub(crate) fn rec_undoable(&mut self) {
        if let Some(r) = self.recorder.as_mut().filter(|r| !r.busy) {
            r.undone.clear();
            if let Some(g) = r.groups.last_mut() {
                g.undo = true;
            }
        }
    }

    /// Alles oder nichts: Die Gruppe wurde nicht ausgeführt.
    pub(crate) fn rec_rollback(&mut self, cmd: &str) {
        if let Some(r) = self.recorder.as_mut().filter(|r| !r.busy && allowed(cmd)) {
            if let Some(g) = r.groups.pop() {
                r.focus = g.before;
            }
        }
    }

    /// Eine direkte Änderung ohne Befehl.
    pub(crate) fn rec_direct(&mut self) {
        if let Some(r) = self.recorder.as_mut().filter(|r| !r.busy) {
            r.begin();
            r.undone.clear();
            if let Some(g) = r.groups.last_mut() {
                (g.undo, g.skipped) = (true, true);
            }
        }
    }

    /// Die Oberfläche hat den letzten Verlaufsschritt selbst zurückgenommen.
    pub fn rec_undone(&mut self) {
        self.last = None;
        if let Some(r) = self.recorder.as_mut().filter(|r| !r.busy) {
            r.undo();
            r.undone.pop();
        }
    }

    /// Die Oberfläche hat den letzten Verlaufsschritt mit dem vorigen vereint.
    pub fn rec_merged(&mut self) {
        if let Some(g) = self.recorder.as_mut().and_then(|r| r.groups.last_mut()) {
            g.undo = false;
        }
    }

    /// Schritt, den die Oberfläche ohne Befehl ausgeführt hat; er gehört zum letzten Verlaufsschritt.
    pub fn rec_append(&mut self, cmd: &str, id: NodeId, params: Json) {
        self.note_typed(cmd, id, &params);
        let ticket = self.rec_prepare(cmd, id, &with_id(cmd, id, params));
        self.rec_done(ticket, &Json::Null, true);
    }

    /// Die Oberfläche hat gerade etwas ohne Befehl geändert (Tippen, Ziehen): als diesen Befehl
    /// aufzeichnen. Er gehört zum letzten Verlaufsschritt; beim Weitertippen zählt nur der letzte Stand.
    pub fn rec_typed(&mut self, cmd: &str, id: NodeId, params: Json) {
        self.note_typed(cmd, id, &params);
        let Some((steps, page)) = self.recorder.as_ref().filter(|r| !r.busy).map(|r| (r.len(), r.page)) else { return };
        let ticket = self.rec_prepare(cmd, id, &with_id(cmd, id, params));
        if let (Some(Some(w)), Some(r)) = (&ticket.0, self.recorder.as_mut()) {
            // die Nummer eines Themas gilt nur auf seiner Seite
            let last = r.groups.last_mut().filter(|_| page == r.page).and_then(|g| g.steps.last_mut());
            if let Some(x) = last.filter(|x| x.target == id && x.step.cmd == cmd && same_property(&x.step.params, &w.step.params)) {
                x.step.params.clone_from(&w.step.params);
                r.busy = false;
                return;
            }
        }
        self.rec_done(ticket, &Json::Null, true);
        if let Some(r) = self.recorder.as_mut().filter(|r| r.len() > steps) {
            if let Some(g) = r.groups.last_mut() {
                g.skipped = false;
            }
        }
    }

    /// Vor einem Befehl: den Schritt vormerken, solange die Themen noch an ihrer alten Stelle sind.
    pub(crate) fn rec_prepare(&mut self, cmd: &str, target: NodeId, params: &Json) -> Ticket {
        let map = &self.map;
        let Some(r) = self.recorder.as_mut().filter(|r| !r.busy) else { return Ticket(None) };
        r.busy = true;
        if !allowed(cmd) {
            return Ticket(Some(None));
        }
        if std::mem::replace(&mut r.page, map.page_index) != map.page_index {
            r.focus = None;
        }
        let alive = |n: NodeId| n < map.nodes.len() && map.nodes[n].alive;
        let focus = r.focus.filter(|&n| alive(n)).unwrap_or(target);
        let has_id = !own_id(cmd) && params.get("id").is_some_and(|v| !v.is_null());
        let mut p = params.clone();
        if let Some(o) = p.as_object_mut() {
            if !own_id(cmd) {
                o.remove("id");
            }
            // Als Pfad oder Text genannt (Kommandozeile, MCP): auch das gilt nur an dieser Stelle.
            // Bei Befehlen für die ganze Map sind `path` und `find` etwas anderes (Datei, Suchtext).
            if !for_map(cmd) {
                o.retain(|k, _| k != "path" && k != "find");
            }
            refs::to_ways(map, cmd, focus, o);
            if has_id && for_map(cmd) {
                o.insert("id".into(), json!({"at": Way::between(map, focus, target)}));
            }
        }
        let at = if for_map(cmd) { Way::default() } else { Way::between(map, focus, target) };
        let parent = map.nodes[target].parent;
        Ticket(Some(Some(Pending { step: Step { cmd: cmd.into(), at, params: p }, target, parent, focus, nodes: map.nodes.len() })))
    }

    /// Nach dem Befehl; `changed` = er hat etwas bewirkt.
    pub(crate) fn rec_done(&mut self, ticket: Ticket, out: &Json, changed: bool) {
        let quiet = self.quiet;
        let map = &self.map;
        let (Some(pending), Some(r)) = (ticket.0, self.recorder.as_mut()) else { return };
        r.busy = false;
        let Some(w) = pending.filter(|_| changed) else { return };
        r.page = map.page_index;
        let live = quiet && w.nodes == map.nodes.len();
        if live {
            // Regler melden jeden Zwischenwert: nur der letzte zählt
            let same = |x: &Recorded| x.target == w.target && x.step.cmd == w.step.cmd && only_values_differ(&x.step.params, &w.step.params);
            let last = r.groups.iter_mut().rev().flat_map(|g| g.steps.iter_mut().rev()).take_while(|x| x.live).find(|x| same(x));
            if let Some(x) = last {
                x.step.params = w.step.params;
                return;
            }
        }
        if r.groups.is_empty() {
            r.begin();
        }
        let full = r.len() >= MAX_STEPS;
        let next = next_focus(map, &w.step.cmd, out, w.focus, w.target, w.parent);
        if let Some(g) = r.groups.last_mut() {
            if full {
                g.skipped = true;
                return;
            }
            g.steps.push(Recorded { step: w.step, target: w.target, live });
            g.after = Some(next);
        }
        r.focus = Some(next);
    }

    /// Der Befehl schlug fehl.
    pub(crate) fn rec_failed(&mut self, ticket: Ticket) {
        if let (Some(_), Some(r)) = (ticket.0, self.recorder.as_mut()) {
            r.busy = false;
        }
    }

    pub(crate) fn rec_undo(&mut self) {
        if let Some(r) = self.recorder.as_mut() {
            r.undo();
        }
    }

    pub(crate) fn rec_redo(&mut self) {
        if let Some(r) = self.recorder.as_mut() {
            r.redo();
        }
    }
}

/// Nennt das Thema in den Parametern, wenn der Befehl an einem hängt.
fn with_id(cmd: &str, id: NodeId, mut params: Json) -> Json {
    if let Some(o) = params.as_object_mut().filter(|_| !for_map(cmd)) {
        o.insert("id".into(), json!(id));
    }
    params
}

/// Dieselben Parameter, nur mit anderen Zahlen oder Farben (wie beim Ziehen an einem Regler)?
fn only_values_differ(a: &Json, b: &Json) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return false };
    let value = |v: &Json| v.is_number() || v.as_str().is_some_and(|s| s.starts_with('#'));
    !a.is_empty() && a.len() == b.len() && a.iter().all(|(k, x)| b.get(k).is_some_and(|y| x == y || value(x) && value(y))) && a != b
}

/// Beschreiben beide Angaben dieselbe Eigenschaft (dieselben Namen, dieselbe Beziehung)?
fn same_property(a: &Json, b: &Json) -> bool {
    let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else { return false };
    a.len() == b.len() && a.keys().all(|k| b.contains_key(k)) && a.get("index") == b.get("index")
}
