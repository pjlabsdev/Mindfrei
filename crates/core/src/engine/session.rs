//! Die Sitzung: Öffnen, Befehle ausführen, Punkte finden, Speichern.

use super::*;

impl Session {
    pub fn new(mut map: Map) -> Self {
        map.page_index = map.page_index.min(map.pages.len());
        let sel = map.root;
        Session { map, path: None, dirty: false, sel, undo: Vec::new(), redo: Vec::new(), clipboard: None, ui_requests: Vec::new(), quiet: false, password: None, new_document: false }
    }

    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            // fremde Formate einlesen; gespeichert wird dann als neue .mm-Datei
            return Ok(Session::new(crate::import::import_file(&path)?));
        }
        Self::open_with(path, None)
    }

    /// Öffnet eine .mm-Datei, auch eine mit Kennwort geschützte.
    pub fn open_with(path: impl Into<PathBuf>, password: Option<&str>) -> Result<Self> {
        let path = path.into();
        if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mm")) {
            return Self::open(path);
        }
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut s = Self::from_bytes(&data, password)?;
        s.path = Some(path);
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
        let text = String::from_utf8(text).map_err(|_| "Die Datei ist kein gültiges UTF-8".to_string())?;
        let map = mm::parse(&text).map_err(|e| e.0)?;
        let mut s = Session::new(map);
        s.password = password;
        Ok(s)
    }

    /// Inhalt der .mm-Datei, wie er gespeichert wird – mit Kennwort verschlüsselt.
    pub fn file_bytes(&self) -> Result<Vec<u8>> {
        let xml = mm::write(&self.map);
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
    }

    /// Ältere Schritte über der eingestellten Grenze fallen weg.
    pub fn trim_undo(&mut self) {
        self.trim_undo_to(undo_limit());
    }

    pub(super) fn trim_undo_to(&mut self, max: usize) {
        if self.undo.len() > max {
            self.undo.drain(..self.undo.len() - max);
        }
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

    /// Führt einen Befehl aus. Bei einem Fehler bleibt die Map unverändert.
    pub fn execute(&mut self, id: &str, params: Json) -> Result<Json> {
        let spec = find_command(id).ok_or_else(|| format!("unbekannter Befehl: {id}"))?;
        // `path` und `find` bedeuten je nach Befehl auch Dateipfad bzw. Suchtext: dann gilt die Auswahl
        // eine ungültige Zahl als id ist immer ein Fehler (sonst träfe der Befehl still die Auswahl)
        if params.get("id").is_some_and(|v| v.is_number()) {
            self.target(&params).map_err(|e| format!("{id}: {e}"))?;
        }
        let target = self.target(&params).unwrap_or(self.sel);
        (spec.enabled)(self, target).map_err(|e| format!("{id}: {e}"))?;
        if crate::more::LOCK_GUARDED.contains(&id) && crate::more::locked_in(&self.map, target, matches!(id, "node.delete" | "edit.cut")) {
            return Err(format!("{id}: das Thema ist gesperrt (Start → Sperren hebt es auf)"));
        }
        let before = spec.undoable.then(|| (self.map.clone(), self.sel, self.dirty));
        let path_before = self.path.clone();
        self.new_document = false;
        // ein Fehler im Befehl darf die Map nicht halb geändert zurücklassen
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (spec.run)(self, &params))).unwrap_or_else(|_| Err("interner Fehler".into()));
        match ran {
            Ok(v) => {
                if let Some((map, sel, _)) = &before {
                    if self.map.nodes.len() > map.nodes.len() || matches!(id, "node.reparent" | "node.indent") || id.starts_with("edit.") {
                        if let Err(e) = self.map.check_depth() {
                            self.map = map.clone();
                            self.sel = *sel;
                            return Err(format!("{id}: {e}"));
                        }
                    }
                }
                if let Some((map, _, _)) = &before {
                    if STRUCTURE_CMDS.contains(&id) {
                        drop_stale_bends(map, &mut self.map);
                    }
                }
                if let Some((map, _, _)) = before {
                    // nur echte Änderungen kommen in den Verlauf
                    // wechselt der Befehl die Datei (neues Dokument), gibt es nichts zurückzunehmen
                    if map != self.map && !self.quiet && self.path == path_before && !self.new_document {
                        self.undo.push((spec.label.to_string(), map));
                        self.trim_undo();
                        self.redo.clear();
                        self.dirty = true;
                    } else if map != self.map {
                        self.dirty = true;
                    }
                }
                self.fix_selection();
                Ok(v)
            }
            Err(e) => {
                if let Some((map, sel, dirty)) = before {
                    self.map = map;
                    self.sel = sel;
                    self.dirty = dirty;
                }
                Err(format!("{id}: {e}"))
            }
        }
    }

    /// Führt einen Befehl für mehrere Punkte aus – als ein einziger Schritt im Verlauf.
    pub fn execute_many(&mut self, ids: &[NodeId], id: &str, params: Json) -> Result<usize> {
        let before = self.map.clone();
        let mut ok = 0;
        self.quiet = true;
        let mut last_err = None;
        for &n in ids {
            if n >= self.map.nodes.len() || !self.map.nodes[n].alive {
                continue;
            }
            let mut p = params.clone();
            if let Some(o) = p.as_object_mut() {
                o.insert("id".into(), json!(n));
            }
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.execute(id, p))).unwrap_or_else(|_| Err("interner Fehler".into()));
            match r {
                Ok(_) => ok += 1,
                Err(e) => last_err = Some(e),
            }
        }
        self.quiet = false;
        if ok == 0 {
            return Err(last_err.unwrap_or_else(|| "nichts zu tun".into()));
        }
        if before != self.map {
            let label = find_command(id).map(|c| c.label).unwrap_or("Änderung");
            self.undo.push((format!("{label} ({ok}×)"), before));
            self.trim_undo();
            self.redo.clear();
            self.dirty = true;
        }
        Ok(ok)
    }

    /// Führt mehrere Befehle als einen Schritt im Verlauf aus – alle oder keinen.
    pub fn execute_steps(&mut self, label: &str, steps: Vec<(&str, Json)>) -> Result<Vec<Json>> {
        let (before, sel, dirty) = (self.map.clone(), self.sel, self.dirty);
        self.quiet = true;
        let ran: Result<Vec<Json>> = steps.into_iter().map(|(id, p)| self.execute(id, p)).collect();
        self.quiet = false;
        if ran.is_err() {
            (self.map, self.sel, self.dirty) = (before, sel, dirty);
        } else if before != self.map {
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
        let before = (self.map.clone(), self.sel, self.dirty);
        let was_quiet = std::mem::replace(&mut self.quiet, true);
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
        self.quiet = was_quiet;
        if res.is_err() {
            (self.map, self.sel, self.dirty) = before;
            return res;
        }
        if before.0 != self.map && !self.quiet {
            self.undo.push((label.to_string(), before.0));
            self.trim_undo();
            self.redo.clear();
            self.dirty = true;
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

    pub fn commands(&self) -> Vec<CommandInfo> {
        command_specs()
            .iter()
            .map(|c| {
                let e = (c.enabled)(self, self.sel);
                CommandInfo {
                    id: c.id,
                    label: c.label,
                    menu: c.menu.to_vec(),
                    shortcut: c.shortcut,
                    params: c.params,
                    enabled: e.is_ok(),
                    disabled_reason: e.err(),
                }
            })
            .collect()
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
        let mut cur = self.map.root;
        for part in path.split(['/', '.']).filter(|s| !s.is_empty()) {
            let i: usize = part.parse().map_err(|_| format!("ungültiger Pfad „{path}“"))?;
            cur = *self.map.nodes[cur].children.get(i).ok_or_else(|| format!("Pfad „{path}“ gibt es nicht"))?;
        }
        Ok(cur)
    }

    pub fn path_of(&self, id: NodeId) -> String {
        let mut parts = Vec::new();
        let mut cur = id;
        while let Some(p) = self.map.nodes[cur].parent {
            parts.push(self.map.nodes[p].children.iter().position(|&c| c == cur).unwrap_or(0).to_string());
            cur = p;
        }
        parts.reverse();
        parts.join("/")
    }

    pub fn node_json(&self, id: NodeId, deep: bool) -> Json {
        let n = &self.map.nodes[id];
        let mut v = json!({
            "id": id,
            "path": self.path_of(id),
            "text": n.text,
            "depth": self.map.depth(id),
        });
        let o = v.as_object_mut().unwrap();
        if !n.note.is_empty() {
            o.insert("note".into(), json!(n.note));
        }
        if let Some(l) = &n.link {
            o.insert("link".into(), json!(l));
        }
        if n.bold {
            o.insert("bold".into(), json!(true));
        } else if n.not_bold {
            o.insert("bold".into(), json!(false));
        }
        if n.folded {
            o.insert("folded".into(), json!(true));
        }
        if let Some(b) = &n.background {
            o.insert("background".into(), json!(b));
        }
        if let Some(c) = &n.color {
            o.insert("color".into(), json!(c));
        }
        if let Some(img) = &n.image {
            let shown = if let Some((b, mime)) = crate::media::data_uri_bytes(img) { format!("eingebettet ({mime}, {} KB)", b.len().div_ceil(1024)) } else { img.clone() };
            o.insert("image".into(), json!(shown));
            for (k, v) in [("imageLook", n.prop(crate::imaging::P_IMG_FX)), ("imageFrame", n.prop(crate::imaging::P_IMG_FRAME)), ("imageAlt", n.prop(crate::imaging::P_IMG_ALT))] {
                if let Some(v) = v {
                    o.insert(k.into(), json!(v));
                }
            }
        }
        if let Some(f) = &n.formula {
            o.insert("formula".into(), json!(f));
        }
        if let Some(t) = &n.table {
            o.insert("table".into(), json!(t));
        }
        if self.map.depth(id) == 1 {
            o.insert("side".into(), json!(if n.side == Side::Left { "left" } else { "right" }));
        }
        if deep {
            o.insert("children".into(), Json::Array(n.children.iter().map(|&c| crate::model::deep(|| self.node_json(c, true))).collect()));
        } else {
            o.insert("children".into(), json!(n.children.len()));
        }
        v
    }

    /// Speichert ohne die Arena umzubauen – alle gemerkten ids bleiben gültig.
    pub fn save_to(&mut self, mut path: PathBuf) -> Result<()> {
        use std::io::Write;
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);

        // Gilt auch für direkte Aufrufe aus dem nativen Speicherdialog.
        if path.extension().is_none() {
            path.set_extension("mm");
        }
        if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mm")) {
            return Err("„Speichern unter“ schreibt .mm-Dateien – für andere Formate bitte „Exportieren“ verwenden".into());
        }

        // Exklusiv im Zielverzeichnis anlegen. Parallele Speichervorgänge dürfen
        // weder dieselbe Zwischendatei beschreiben noch fremde Dateien löschen.
        let mut staging = None;
        for _ in 0..64 {
            let seq = NEXT.fetch_add(1, Ordering::Relaxed);
            let tmp = path.with_file_name(format!(".mindfrei-{}-{seq}.tmp", std::process::id()));
            match std::fs::File::create_new(&tmp) {
                Ok(file) => {
                    staging = Some((tmp, file));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
        let bytes = self.file_bytes()?;
        let (tmp, mut file) = staging.ok_or("Keine freie Zwischendatei zum Speichern gefunden")?;
        let result = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = result.and_then(|_| std::fs::rename(&tmp, &path)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("{}: {e}", path.display()));
        }
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }
}
