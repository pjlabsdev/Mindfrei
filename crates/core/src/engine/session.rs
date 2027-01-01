//! Die Sitzung: Öffnen, Befehle ausführen, Punkte finden, Speichern.

use super::*;

impl Session {
    pub fn new(mut map: Map) -> Self {
        map.page_index = map.page_index.min(map.pages.len());
        let sel = map.root;
        Session { map, path: None, came_from: None, homes: Vec::new(), dirty: false, on_disk: None, dirty_before: false, sel, undo: History::default(), redo: History::default(), clipboard: None, ui_requests: Vec::new(), quiet: false, bundled: false, password: None, read_only: false, shed_guard: None, new_document: false, unchanged: None, disk: None, line: Default::default(), recorder: None, last: None, noting: false, author: String::new(), tracked: None, switched: false }
    }

    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            // fremde Formate einlesen; gespeichert wird dann als neue .mm-Datei
            let map = crate::watch::task("Importieren", || crate::import::import_file(&path), |_| None)?;
            let mut s = Session::new(map);
            s.came_from = path.parent().map(PathBuf::from);
            return Ok(s);
        }
        Self::open_with(path, None)
    }

    /// Ordner, von dem aus relative Pfade von Bildern und Links gelten: der der Datei.
    pub fn folder(&self) -> Option<PathBuf> {
        self.path.as_ref().and_then(|p| p.parent()).map(PathBuf::from).or_else(|| self.came_from.clone())
    }

    /// Öffnet eine .mm-Datei, auch eine mit Kennwort geschützte.
    pub fn open_with(path: impl Into<PathBuf>, password: Option<&str>) -> Result<Self> {
        let path = path.into();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            return Self::open(path);
        }
        let data = crate::watch::task("Datei lesen", || crate::disk::read(&path), |r| r.as_ref().ok().map(Vec::len)).map_err(|e| crate::disk::failed(&path, &e))?;
        let mut s = crate::watch::task("Mindmap aufbauen", || Self::from_bytes(&data, password), |_| None)?;
        s.disk = Some((path.clone(), fingerprint(&data)));
        s.path = Some(path);
        s.on_disk = Some(s.password.clone());
        Ok(s)
    }

    /// Sitzung aus dem Inhalt einer .mm-Datei (geschützt oder nicht).
    pub fn from_bytes(data: &[u8], password: Option<&str>) -> Result<Self> {
        let (text, password) = if crate::crypt::is_encrypted(data) {
            let pw = password.filter(|p| !p.is_empty()).ok_or(crate::crypt::NEEDS_PASSWORD)?;
            (crate::crypt::decrypt(data, pw)?, Some(pw.to_string()))
        } else {
            (data.to_vec(), None)
        };
        let text = crate::disk::decode_xml(&text).ok_or("Die Datei ist kein gültiges UTF-8")?;
        let mut map = mm::parse(&text).map_err(|e| e.0)?;
        map.fill_uids(crate::merge::hash(&[text.as_bytes()]));
        let mut s = Session::new(map);
        s.password = password;
        s.line.opened(crate::merge::Stand::read(&text), &s.map);
        s.read_only = crate::props::is_guarded(&s.map);
        Ok(s)
    }

    /// Inhalt der .mm-Datei, wie er gespeichert wird – mit Kennwort verschlüsselt.
    pub fn file_bytes(&self) -> Result<Vec<u8>> {
        self.bytes_as(&self.line.copy(&self.map, &self.author))
    }

    fn bytes_as(&self, stand: &crate::merge::Stand) -> Result<Vec<u8>> {
        crate::watch::task("Mindmap zum Speichern aufbereiten", || self.packed(stand), |r| r.as_ref().ok().map(Vec::len))
    }

    fn packed(&self, stand: &crate::merge::Stand) -> Result<Vec<u8>> {
        let mut xml = mm::write(&self.map);
        stand.write_into(&mut xml);
        match self.password.as_deref() {
            Some(pw) => crate::crypt::encrypt(xml.as_bytes(), pw),
            None => Ok(xml.into_bytes()),
        }
    }

    /// Legt einen Verlaufsschritt an, bevor die Map direkt geändert wird.
    pub fn checkpoint(&mut self, label: &str) {
        self.undo.push((label.to_string(), self.map.clone()));
        self.trim_undo();
        self.redo.clear();
        self.dirty = true;
        self.rec_direct();
        crate::watch::direct(label);
    }

    /// Ältere Schritte über der eingestellten Grenze fallen weg.
    pub fn trim_undo(&mut self) {
        self.trim_undo_to(undo_limit());
    }

    pub(super) fn trim_undo_to(&mut self, max: usize) {
        self.undo.keep(max);
    }

    /// Ändert sich mit jedem Schritt im Verlauf, auch mit Rückgängig und Wiederholen: Vorher und
    /// nachher verglichen zeigt es, ob ein Befehl etwas geändert hat.
    pub fn revision(&self) -> (u64, u64) {
        (self.undo.pushed(), self.redo.pushed())
    }

    /// Übernimmt den Stand derselben Mindmap aus einem anderen Fenster; die Auswahl bleibt. `false`: Es ist schon
    /// derselbe.
    pub fn follow(&mut self, o: &Session) -> bool {
        let same_steps = self.revision() == o.revision();
        let same_file = self.path == o.path && self.dirty == o.dirty && self.password == o.password && self.read_only == o.read_only && self.disk == o.disk && self.on_disk == o.on_disk && self.recorder.is_some() == o.recorder.is_some() && self.line.same(&o.line);
        if same_steps && same_file && self.map == o.map {
            return false;
        }
        let (sel, wishes) = (self.sel, std::mem::take(&mut self.ui_requests));
        if same_steps {
            // mitten im Ziehen: Der Verlauf ist noch derselbe
            self.map = o.map.clone();
            (self.path, self.password, self.disk, self.on_disk, self.recorder) = (o.path.clone(), o.password.clone(), o.disk.clone(), o.on_disk.clone(), o.recorder.clone());
            (self.dirty, self.dirty_before, self.read_only, self.line) = (o.dirty, o.dirty_before, o.read_only, o.line.clone());
            self.shed_guard.clone_from(&o.shed_guard);
        } else {
            *self = o.clone();
        }
        (self.sel, self.ui_requests) = (sel, wishes);
        true
    }

    pub fn reset_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn fix_selection(&mut self) {
        if self.sel >= self.map.nodes.len() || !self.map.nodes[self.sel].alive {
            self.sel = self.map.root;
        }
    }

    /// Darf der Befehl jetzt laufen? Ergebnis: seine Beschreibung und der Punkt, für den er gilt.
    fn ready(&self, id: &str, params: &Json) -> Result<(&'static CommandSpec, NodeId)> {
        let spec = find_command(id).ok_or_else(|| format!("unbekannter Befehl: {id}"))?;
        // eine ungültige Zahl als id ist immer ein Fehler (sonst träfe der Befehl still die Auswahl)
        if params.get("id").is_some_and(|v| v.is_number()) {
            self.target(params).map_err(|e| format!("{id}: {e}"))?;
        }
        let target = match self.target(params) {
            Ok(t) => t,
            // sonst ginge es im Fehler um die Auswahl statt um den Punkt, den es nicht gibt
            Err(e) if spec.params.contains("id|path") => return Err(format!("{id}: {e}")),
            // `path` und `find` bedeuten je nach Befehl auch Dateipfad bzw. Suchtext: dann gilt die Auswahl
            Err(_) => self.sel,
        };
        // mehrere Punkte verschieben: gesperrte prüft der Befehl selbst, die Auswahl zählt nicht
        if !(id == "node.move" && params.get("ids").is_some_and(Json::is_array)) {
            self.check(spec, target).map_err(|e| format!("{id}: {e}"))?;
        }
        Ok((spec, target))
    }

    /// Geht der Befehl gerade für diesen Punkt? Wenn nicht: warum.
    pub(super) fn check(&self, spec: &CommandSpec, target: NodeId) -> Result<()> {
        (spec.enabled)(self, target)?;
        if crate::more::LOCK_GUARDED.contains(&spec.id) && crate::more::locked_in(&self.map, target, matches!(spec.id, "node.delete" | "edit.cut")) {
            return Err(LOCKED.into());
        }
        Ok(())
    }

    /// Führt einen Befehl aus. Bei einem Fehler bleibt die Map unverändert.
    pub fn execute(&mut self, id: &str, params: Json) -> Result<Json> {
        self.unchanged = None;
        let noted = params.clone();
        let run = |s: &mut Self| {
            crate::watch::command(id, params, 1, s.quiet, |params| {
                let (spec, target) = s.ready(id, &params)?;
                s.carry_out(spec, target, params)
            })
        };
        self.noting(vec![(id, &noted)], run, |v| v.get("id").and_then(Json::as_u64).map(|n| n as usize))
    }

    fn carry_out(&mut self, spec: &'static CommandSpec, target: NodeId, params: Json) -> Result<Json> {
        let id = spec.id;
        crate::watch::begun();
        let before = (spec.undoable && !self.bundled).then(|| (self.map.clone(), self.sel, self.dirty));
        let places = STRUCTURE_CMDS.contains(&id).then(|| self.map.clone());
        let (nodes, quiet, bundled) = (self.map.nodes.len(), self.quiet, self.bundled);
        let path_before = self.path.clone();
        self.new_document = false;
        if !self.quiet {
            self.rec_begin(id);
        }
        let ticket = self.rec_prepare(id, target, &params);
        // ein Fehler im Befehl darf die Map nicht halb geändert zurücklassen
        let ran = super::guard::caught(|| (spec.run)(self, &params)).unwrap_or_else(|_| Err("interner Fehler".into()));
        (self.quiet, self.bundled) = (quiet, bundled);
        match ran {
            Ok(v) => {
                if spec.undoable && (self.map.nodes.len() > nodes || matches!(id, "node.reparent" | "node.indent") || id.starts_with("edit.")) {
                    if let Err(e) = self.map.check_depth() {
                        if let Some(before) = before {
                            (self.map, self.sel, self.dirty) = before;
                        }
                        self.rec_failed(ticket);
                        return Err(format!("{id}: {e}"));
                    }
                }
                crate::standard::after_command(&mut self.map, id, &params, nodes);
                if let Some(places) = &places {
                    drop_stale_bends(places, &mut self.map);
                }
                // nur echte Änderungen kommen in den Verlauf
                let changed = before.as_ref().is_some_and(|(map, _, _)| *map != self.map);
                let same_file = self.path == path_before && !self.new_document;
                self.unchanged = (before.is_some() && !changed && same_file).then_some((spec.id, target));
                self.rec_done(ticket, &v, changed || crate::macros::NO_STEP.contains(&id));
                crate::watch::idle(self.unchanged.is_some(), self.idle_reason(id, target));
                if let Some((map, _, dirty)) = before.filter(|_| changed) {
                    self.dirty = true;
                    // wechselt der Befehl die Datei (neues Dokument), gibt es nichts zurückzunehmen
                    if !self.quiet && same_file {
                        self.undo.push((spec.label.to_string(), map));
                        self.dirty_before = dirty;
                        self.trim_undo();
                        self.redo.clear();
                        self.rec_undoable();
                    }
                }
                if !same_file {
                    if let Some(r) = &mut self.recorder {
                        r.new_document();
                    }
                }
                self.fix_selection();
                Ok(v)
            }
            Err(e) => {
                self.unchanged = None;
                self.rec_failed(ticket);
                if let Some(before) = before {
                    (self.map, self.sel, self.dirty) = before;
                }
                Err(format!("{id}: {e}"))
            }
        }
    }

    /// Führt einen Befehl für mehrere Punkte aus – als ein einziger Schritt im Verlauf, mit `quiet`
    /// (ein Regler wird gezogen) ohne eigenen.
    pub fn execute_many(&mut self, ids: &[NodeId], id: &str, params: Json) -> Result<usize> {
        self.execute_each(ids, id, params).map(|r| r.0)
    }

    /// Was ein Befehl aus der Map machen würde, ohne sie anzurühren: für die Vorschau beim Darüberfahren.
    /// `ids` leer: Befehl für die ganze Map. `None`, wenn er nicht ginge oder nichts änderte.
    pub(super) fn trial(map: &Map, sel: NodeId, ids: &[NodeId], id: &str, params: &Json) -> Option<Map> {
        // nur, was sich zurücknehmen lässt: Andere Befehle wirken auch außerhalb der Map
        find_command(id).filter(|c| c.undoable)?;
        let mut s = Session::new(map.clone());
        s.sel = sel;
        let ran = crate::watch::unwatched(|| if ids.is_empty() { s.execute(id, params.clone()).is_ok() } else { s.execute_each(ids, id, params.clone()).is_ok() });
        (ran && s.map != *map).then_some(s.map)
    }

    /// Wie `execute_many`, dazu der Grund, wenn es bei einem Teil der Punkte nicht ging.
    pub fn execute_each(&mut self, ids: &[NodeId], id: &str, params: Json) -> Result<(usize, Option<String>)> {
        let noted = params.clone();
        self.noting(vec![(id, &noted)], |s| crate::watch::command(id, params, ids.len(), s.quiet, |params| s.for_each(ids, id, params)), |_| None)
    }

    fn for_each(&mut self, ids: &[NodeId], id: &str, params: Json) -> Result<(usize, Option<String>)> {
        let before = self.map.clone();
        let (sel, dirty) = (self.sel, self.dirty);
        let was_quiet = std::mem::replace(&mut self.quiet, true);
        if !was_quiet {
            self.rec_begin(id);
        }
        // Zuerst ohne eigene Kopie der Map je Punkt. Scheitert einer mittendrin, von vorn und mit
        // Kopien: Dann bleibt nur dieser eine, wie er war. Bilder umzurechnen dauert länger als jede
        // Kopie, das soll nie zweimal nötig sein.
        self.bundled = self.recorder.is_none() && !matches!(id, "image.transform" | "image.compress");
        let quick = if self.bundled { self.each(ids, id, &params) } else { None };
        let (ok, last_err) = quick.unwrap_or_else(|| {
            if std::mem::take(&mut self.bundled) {
                (self.map, self.sel, self.dirty) = (before.clone(), sel, dirty);
            }
            self.each(ids, id, &params).unwrap_or_default()
        });
        (self.quiet, self.bundled) = (was_quiet, false);
        if ok == 0 {
            return Err(last_err.unwrap_or_else(|| "nichts zu tun".into()));
        }
        let changed = before != self.map;
        crate::watch::idle(!changed, if let [one] = ids { self.idle_reason(id, *one) } else { None });
        if changed {
            self.dirty = true;
            if !self.quiet {
                let label = find_command(id).map(|c| c.label).unwrap_or("Änderung");
                self.rec_undoable();
                self.undo.push((format!("{label} ({ok}×)"), before));
                self.trim_undo();
                self.redo.clear();
            }
        }
        Ok((ok, last_err))
    }

    /// Derselbe Befehl für jeden Punkt. Ergebnis: wie oft er gelang und der letzte Fehler; `None`,
    /// wenn er gebündelt mittendrin scheiterte und die Map deshalb halb geändert ist.
    fn each(&mut self, ids: &[NodeId], id: &str, params: &Json) -> Option<(usize, Option<String>)> {
        let (mut ok, mut last_err) = (0, None);
        for &n in ids {
            if n >= self.map.nodes.len() || !self.map.nodes[n].alive {
                continue;
            }
            let mut p = params.clone();
            if let Some(o) = p.as_object_mut() {
                o.insert("id".into(), json!(n));
            }
            let mut begun = false;
            let ran = super::guard::caught(|| {
                let (spec, target) = self.ready(id, &p)?;
                begun = true;
                self.carry_out(spec, target, p)
            });
            match ran.unwrap_or_else(|_| Err("interner Fehler".into())) {
                Ok(_) => ok += 1,
                // steht der Fehler schon vorher fest (gesperrt, passt hier nicht), ist nichts geändert
                Err(_) if begun && self.bundled => return None,
                Err(e) => last_err = Some(e),
            }
        }
        Some((ok, last_err))
    }

    /// Führt mehrere Befehle als einen Schritt im Verlauf aus – alle oder keinen.
    pub fn execute_steps(&mut self, label: &str, steps: Vec<(&str, Json)>) -> Result<Vec<Json>> {
        let noted = steps.clone();
        self.noting(noted.iter().map(|(id, p)| (*id, p)).collect(), |s| s.in_steps(label, steps), |_| None)
    }

    fn in_steps(&mut self, label: &str, steps: Vec<(&str, Json)>) -> Result<Vec<Json>> {
        let (before, sel, dirty) = (self.map.clone(), self.sel, self.dirty);
        let first = steps.iter().map(|s| s.0).find(|c| crate::macros::allowed(c)).unwrap_or_default().to_string();
        self.rec_begin(&first);
        (self.quiet, self.bundled) = (true, self.recorder.is_none());
        let ran: Result<Vec<Json>> = steps.into_iter().map(|(id, p)| self.execute(id, p)).collect();
        (self.quiet, self.bundled) = (false, false);
        if ran.is_err() {
            self.rec_rollback(&first);
            (self.map, self.sel, self.dirty) = (before, sel, dirty);
        } else if before != self.map {
            self.rec_undoable();
            self.undo.push((label.to_string(), before));
            self.trim_undo();
            self.redo.clear();
            self.dirty = true;
        }
        ran
    }

    /// Mehrere Befehle als ein Verlaufsschritt (OK in einem Dialog). Jeder Schritt gilt für alle
    /// `ids`, ohne `ids` einmal für die ganze Map. Schlägt einer fehl, bleibt die Map unverändert.
    pub fn execute_batch(&mut self, label: &str, ids: &[NodeId], steps: &[(&str, Json)]) -> Result<()> {
        self.noting(steps.iter().map(|(id, p)| (*id, p)).collect(), |s| s.in_batch(label, ids, steps), |_| None)
    }

    fn in_batch(&mut self, label: &str, ids: &[NodeId], steps: &[(&str, Json)]) -> Result<()> {
        let before = (self.map.clone(), self.sel, self.dirty);
        let first = steps.iter().map(|s| s.0).find(|c| crate::macros::allowed(c)).unwrap_or_default().to_string();
        self.rec_begin(&first);
        let was_quiet = std::mem::replace(&mut self.quiet, true);
        self.bundled = self.recorder.is_none();
        let mut res = Ok(());
        'steps: for (id, params) in steps {
            let targets: Vec<Option<NodeId>> = if ids.is_empty() { vec![None] } else { ids.iter().copied().map(Some).collect() };
            for t in targets {
                let mut p = params.clone();
                if let (Some(n), Some(o)) = (t, p.as_object_mut()) {
                    o.insert("id".into(), json!(n));
                }
                if let Err(e) = self.execute(id, p) {
                    res = Err(e);
                    break 'steps;
                }
            }
        }
        (self.quiet, self.bundled) = (was_quiet, false);
        if res.is_err() {
            self.rec_rollback(&first);
            (self.map, self.sel, self.dirty) = before;
            return res;
        }
        if before.0 != self.map {
            self.dirty = true;
            if !self.quiet {
                self.rec_undoable();
                self.undo.push((label.to_string(), before.0));
                self.trim_undo();
                self.redo.clear();
            }
        }
        Ok(())
    }

    /// Für Aufrufer ohne Oberfläche (CLI, MCP): Dateidialoge sind dort Fehler.
    pub fn execute_headless(&mut self, id: &str, params: Json) -> Result<Json> {
        let r = self.execute(id, params)?;
        let asked = std::mem::take(&mut self.ui_requests).into_iter().any(|q| matches!(q, UiRequest::Dialog(_)));
        if asked {
            return Err(format!("{id}: `path` fehlt – ohne Oberfläche öffnet sich kein Dateidialog"));
        }
        Ok(r)
    }

    pub fn can(&self, id: &str) -> bool {
        find_command(id).is_some_and(|c| (c.enabled)(self, self.sel).is_ok())
    }

    /// Der Punkt, den `params` meint: `id` (Zahl), `path` („2/1“ = 3. Hauptast, dessen 2. Unterpunkt)
    /// oder `find` (erster Punkt mit genau diesem Text); sonst die Auswahl.
    /// Punkt aus einem Parameter (Zahl = id, Text = Pfad), geprüft.
    pub fn node_ref(&self, v: Option<&Json>) -> Result<NodeId> {
        match v {
            Some(Json::Number(n)) => {
                let id = n.as_u64().ok_or("ungültige id")? as usize;
                if id < self.map.nodes.len() && self.map.nodes[id].alive { Ok(id) } else { Err(format!("kein Punkt mit id {id}")) }
            }
            Some(Json::String(p)) => self.resolve_path(p),
            _ => Err("Punkt fehlt".into()),
        }
    }

    /// Punkt, den `key` auf der Seite `page` nennt (Nummer oder Pfad). `None`: keine oder die offene Seite.
    pub(crate) fn other_page_ref(&self, p: &Json, key: &str) -> Result<Option<(usize, NodeId)>> {
        let page = match p.get("page") {
            None | Some(Json::Null) => return Ok(None),
            Some(v) => v.as_u64().map(|j| j as usize).ok_or("`page`: Zahl ab 0 erwartet")?,
        };
        if page == self.map.page_index.min(self.map.pages.len()) {
            return Ok(None);
        }
        let other = self.map.page(page).ok_or_else(|| format!("Seite {page} gibt es nicht"))?;
        let id = match p.get(key) {
            Some(Json::String(path)) => node_at(other, path)?,
            Some(v) => {
                let id = v.as_u64().map(|t| t as usize).filter(|&t| other.nodes.get(t).is_some_and(|n| n.alive));
                id.ok_or_else(|| format!("{key}: den Punkt gibt es auf dieser Seite nicht"))?
            }
            None => return Err(format!("`{key}` fehlt")),
        };
        Ok(Some((page, id)))
    }

    pub fn target(&self, p: &Json) -> Result<NodeId> {
        let id_num = match p.get("id") {
            // negative oder gebrochene Zahlen sind ein Fehler, nicht „die Auswahl“
            Some(Json::Number(n)) => Some(n.as_u64().ok_or_else(|| format!("ungültige id {n}"))?),
            Some(Json::String(s)) => Some(s.trim().parse::<u64>().map_err(|_| format!("ungültige id „{s}“"))?),
            Some(Json::Null) | None => None,
            Some(_) => return Err("ungültige id".into()),
        };
        if let Some(id) = id_num {
            let id = id as usize;
            if id < self.map.nodes.len() && self.map.nodes[id].alive {
                return Ok(id);
            }
            return Err(format!("kein Punkt mit id {id}"));
        }
        if let Some(path) = p.get("path").and_then(Json::as_str) {
            return self.resolve_path(path);
        }
        if let Some(t) = p.get("find").and_then(Json::as_str) {
            return self.map.preorder().into_iter().find(|&i| self.map.nodes[i].text == t).ok_or_else(|| format!("kein Punkt mit Text „{t}“"));
        }
        Ok(self.sel)
    }

    pub fn resolve_path(&self, path: &str) -> Result<NodeId> {
        node_at(&self.map, path)
    }

    pub fn path_of(&self, id: NodeId) -> String {
        self.map.path_of(id)
    }

    /// Speichert ohne die Arena umzubauen – alle gemerkten ids bleiben gültig.
    /// Hat ein anderes Programm die Datei seit dem letzten Lesen oder Schreiben geändert,
    /// bleibt sie unberührt ([`CHANGED_ON_DISK`]). Liegt sie nicht mehr an ihrem Ort, entsteht sie
    /// dort nicht still ein zweites Mal ([`GONE_FROM_DISK`]).
    pub fn save_to(&mut self, path: PathBuf) -> Result<()> {
        if self.gone_from_disk(&path) {
            return Err(GONE_FROM_DISK.into());
        }
        if self.changed_on_disk(&path) {
            return Err(CHANGED_ON_DISK.into());
        }
        self.save_over(path)
    }

    /// Merkt sich den jetzigen Inhalt der eigenen Datei als bekannt.
    pub(super) fn remember_disk(&mut self) {
        self.disk = self.path.clone().and_then(|p| crate::disk::read(&p).ok().map(|b| (p, fingerprint(&b))));
    }

    /// Eine Sicherung wird fortgesetzt: Diese Prüfsumme hatte die Datei, als die alte Sitzung sie zuletzt sah.
    pub fn last_knew(&mut self, path: PathBuf, print: u64) {
        self.disk = Some((path, print));
    }

    /// Steht in der Datei etwas anderes, als diese Sitzung zuletzt gelesen oder geschrieben hat?
    pub fn changed_on_disk(&self, path: &std::path::Path) -> bool {
        match &self.disk {
            // eine gelöschte oder unlesbare Datei hat keinen Inhalt, der verloren gehen könnte
            Some((known, print)) if same_file(known, path) => crate::disk::read(path).is_ok_and(|b| fingerprint(&b) != *print),
            _ => false,
        }
    }

    /// Hat jemand die Datei dieser Sitzung verschoben, umbenannt oder gelöscht? Fehlt schon ihr Ordner,
    /// etwa auf einem getrennten Laufwerk, sagt das Speichern das selbst.
    pub fn gone_from_disk(&self, path: &std::path::Path) -> bool {
        let known = self.disk.as_ref().is_some_and(|(known, _)| known == path);
        let missing = || matches!(std::fs::metadata(path), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        known && missing() && path.parent().is_some_and(|d| d.as_os_str().is_empty() || d.is_dir())
    }

    /// Wie [`Session::save_to`], ersetzt aber auch eine inzwischen geänderte Datei und legt eine
    /// verschwundene neu an.
    pub fn save_over(&mut self, mut path: PathBuf) -> Result<()> {
        // Gilt auch für direkte Aufrufe aus dem nativen Speicherdialog.
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mm")) {
            return Err("„Speichern unter“ schreibt .mm-Dateien – für andere Formate bitte „Exportieren“ verwenden".into());
        }

        let guarded = self.read_only.then(|| self.map.clone());
        if self.read_only {
            if self.path.as_deref().is_some_and(|own| same_file(own, &path)) {
                return Err(crate::props::READ_ONLY.into());
            }
            // die Kopie gehört dem, der sie anlegt
            crate::props::put(&mut self.map, crate::props::P_MODIFY, None);
        }
        // in einem anderen Ordner fänden Bilder und Links mit relativem Pfad ihr Ziel nicht mehr
        let left = self.folder().filter(|old| path.parent().is_some_and(|new| old != new && !same_file(old, new)));
        let before = left.as_deref().and_then(|old| crate::links::rehome(&mut self.map, old, path.parent()));
        let written = self.write_file(&path);
        if written.is_err() {
            // die bisherige Datei ist noch offen, also gelten auch ihre Pfade und ihr Schutz weiter
            if let Some(map) = guarded.as_ref().or(before.as_ref()) {
                self.map.clone_from(map);
            }
        }
        let (stand, bytes) = written?;
        if let Some(map) = guarded {
            self.read_only = false;
            self.shed_guard = crate::props::get(&map, crate::props::P_MODIFY).map(String::from);
        }
        self.line.saved(stand, &self.map);
        self.disk = Some((path.clone(), fingerprint(&bytes)));
        self.path = Some(path);
        self.homes.extend(left);
        self.dirty = false;
        self.on_disk = Some(self.password.clone());
        // von jetzt an weicht jede Änderung, auch das Zurücknehmen, von der Datei ab
        self.dirty_before = true;
        Ok(())
    }

    /// Steht genau diese Map schon so in der Datei? Dann hat Rückgängig oder Wiederholen sie zum
    /// gespeicherten Stand zurückgeführt, und es gibt nichts zu speichern.
    pub(super) fn as_saved(&self) -> bool {
        self.path.is_some() && self.on_disk.as_ref() == Some(&self.password) && self.line.is_saved(&self.map)
    }

    /// Schreibt die Datei und gibt zurück, welche Fassung mit welchem Inhalt jetzt darin steht.
    fn write_file(&mut self, path: &std::path::Path) -> Result<(crate::merge::Stand, Vec<u8>)> {
        // erst den Inhalt bilden: scheitert das, bleibt keine Zwischendatei liegen
        self.map.name_nodes();
        let stand = self.line.next(&self.map, &self.author);
        let bytes = self.bytes_as(&stand)?;
        crate::watch::task("Datei schreiben", || crate::disk::replace(path, &bytes), |_| Some(bytes.len())).map_err(|e| crate::disk::failed(path, &e))?;
        Ok((stand, bytes))
    }
}

/// Meldung von [`Session::save_to`], wenn die Datei nicht mehr an ihrem Ort liegt.
pub const GONE_FROM_DISK: &str = "Die Datei wurde inzwischen verschoben, umbenannt oder gelöscht und deshalb nicht neu angelegt – unter anderem Namen speichern (file.saveAs) oder mit `overwrite: true` hier neu anlegen";

/// Meldung, wenn die Datei seit dem Öffnen von anderer Stelle geändert wurde.
pub const CHANGED_ON_DISK: &str = "Die Datei wurde inzwischen von einem anderen Programm geändert und deshalb nicht überschrieben – beide Fassungen zusammenführen (file.mergeVersions oder `merge: true`), neu öffnen (file.open), unter anderem Namen speichern (file.saveAs) oder mit `overwrite: true` ersetzen";

/// Prüfsumme des Dateiinhalts (nur innerhalb eines Programmlaufs verglichen).
pub(crate) fn fingerprint(data: &[u8]) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    h.write(data);
    h.finish()
}

/// Meinen beide Pfade dieselbe Datei (auch relativ, über Verknüpfungen …)?
pub(crate) fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

/// Punkt an einem Pfad wie „2/0“; leer = zentrales Thema.
pub(crate) fn node_at(map: &Map, path: &str) -> Result<NodeId> {
    let mut cur = map.root;
    for part in path.split(['/', '.']).filter(|s| !s.is_empty()) {
        let i: usize = part.parse().map_err(|_| format!("ungültiger Pfad „{path}“"))?;
        cur = *map.nodes[cur].children.get(i).ok_or_else(|| format!("Pfad „{path}“ gibt es nicht"))?;
    }
    Ok(cur)
}
