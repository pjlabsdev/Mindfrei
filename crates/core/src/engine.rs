//! Engine: Sitzung, Befehls-Registry, Verlauf und Zwischenablage.
//!
//! Aufbau nach GridCraft (`crates/engine`, MIT/Apache-2.0): Jede Aktion ist ein benannter Befehl
//! (`node.addChild`, `format.bold`, `file.save` …) mit JSON-Parametern. Oberfläche,
//! Kommandozeile und MCP-Server rufen dieselben Befehle über [`Session::execute`] auf, sodass
//! alles, was ein Knopf im Menüband kann, auch per Skript oder KI-Agent geht.

use crate::model::{Arrow, Direction, LayoutKind, LineStyle, Map, NodeId, Shape, Side, TAGS, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};
use crate::{export, mm};
use serde::Serialize;
use serde_json::{json, Value as Json};
use std::path::PathBuf;

pub const MAX_UNDO: usize = 200;

/// Zeichnet Bild-, SVG- und PDF-Exporte: `(Sitzung, Format, Seiten)` → Dateiinhalte (PDF: eins für
/// alle Seiten; Bilder und SVG: eins je Seite). Der Kern hat keinen Zeichenkern; die Oberfläche
/// meldet ihren mit [`set_renderer`] an (App und `mindfrei-cli` tun das beim Start).
pub type Renderer = fn(&Session, &str, crate::export::Scope) -> Result<Vec<Vec<u8>>>;

static RENDERER: std::sync::OnceLock<Renderer> = std::sync::OnceLock::new();

pub fn set_renderer(r: Renderer) {
    let _ = RENDERER.set(r);
}

pub fn renderer() -> Option<Renderer> {
    RENDERER.get().copied()
}

pub type Result<T> = std::result::Result<T, String>;
pub type Run = fn(&mut Session, &Json) -> Result<Json>;
pub type Enabled = fn(&Session, NodeId) -> Result<()>;

/// Ein registrierter Befehl.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// Platz im Menüband, z. B. `["Start", "Punkte"]`; leer = nicht im Menü.
    pub menu: &'static [&'static str],
    /// Portable Schreibweise: `Cmd` ist ⌘ auf macOS und Strg sonst.
    pub shortcut: Option<&'static str>,
    pub params: &'static str,
    pub enabled: Enabled,
    pub run: Run,
    /// Ändert die Map und kommt in den Verlauf.
    pub undoable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommandInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub menu: Vec<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<&'static str>,
    pub params: &'static str,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<String>,
}

/// Wünsche an die Oberfläche, die die Engine selbst nicht erfüllen kann (Dateidialoge).
#[derive(Clone, Debug, PartialEq)]
pub enum UiRequest {
    Dialog(&'static str),
    Edit(NodeId),
}

/// Die geöffnete Mindmap mit allem, was dazugehört.
#[derive(Clone)]
pub struct Session {
    pub map: Map,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub sel: NodeId,
    pub undo: Vec<(String, Map)>,
    pub redo: Vec<(String, Map)>,
    /// Ausgeschnittener oder kopierter Teilbaum (Wurzel = kopierter Punkt).
    pub clipboard: Option<Clip>,
    pub ui_requests: Vec<UiRequest>,
    /// während `execute_many`: Einzelschritte nicht in den Verlauf
    pub quiet: bool,
    /// Kennwort, mit dem die Datei verschlüsselt gespeichert wird (`None` = ungeschützt)
    pub password: Option<String>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Map::new("Zentrales Thema"))
    }
}

impl Session {
    pub fn new(mut map: Map) -> Self {
        map.page_index = map.page_index.min(map.pages.len());
        let sel = map.root;
        Session { map, path: None, dirty: false, sel, undo: Vec::new(), redo: Vec::new(), clipboard: None, ui_requests: Vec::new(), quiet: false, password: None }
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
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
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
                    if map != self.map && !self.quiet {
                        self.undo.push((spec.label.to_string(), map));
                        if self.undo.len() > MAX_UNDO {
                            self.undo.remove(0);
                        }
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
            if self.undo.len() > MAX_UNDO {
                self.undo.remove(0);
            }
            self.redo.clear();
            self.dirty = true;
        }
        Ok(ok)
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

// ---------- Teilbäume ----------

/// Inhalt der Zwischenablage: der Teilbaum samt Beziehungen in ihm, beim Ausschneiden
/// auch die Beziehungen nach draußen, damit Ausschneiden + Einfügen nichts verliert.
#[derive(Clone, Debug)]
pub struct Clip {
    pub map: Map,
    /// Beziehungen zwischen Punkten im Teilbaum und Punkten außerhalb (nur beim Ausschneiden)
    pub outer: Vec<OuterArrow>,
    /// ausgeschnitten statt kopiert: das erste Einfügen verschiebt (Kennungen bleiben)
    pub cut: bool,
}

impl Clip {
    pub fn copy(map: Map) -> Self {
        Clip { map, outer: Vec::new(), cut: false }
    }
}

/// Eine Beziehung zwischen dem Teilbaum in der Zwischenablage und einem Punkt außerhalb.
#[derive(Clone, Debug)]
pub struct OuterArrow {
    /// Beschriftung, Farbe und Biegung; `from`/`to` werden beim Einfügen neu gesetzt
    pub arrow: Arrow,
    /// Punkt im Teilbaum (Index in `Clip::map`)
    pub inner: NodeId,
    /// Kennung (`uid`) des Punkts außerhalb
    pub other: String,
    /// die Beziehung geht vom Teilbaum aus
    pub outgoing: bool,
}

/// Kopiert den Teilbaum ab `id` in eine eigene Map, mit den Beziehungen, die ganz in ihm liegen.
pub fn subtree(map: &Map, id: NodeId) -> Map {
    subtree_ids(map, id).0
}

/// Wie [`subtree`], liefert zusätzlich die Zuordnung alter Index → Index in der Kopie.
fn subtree_ids(map: &Map, id: NodeId) -> (Map, Vec<Option<NodeId>>) {
    let mut out = Map::new("");
    let mut ids = vec![None; map.nodes.len()];
    out.nodes[0] = map.nodes[id].clone();
    out.nodes[0].parent = None;
    out.nodes[0].children.clear();
    ids[id] = Some(0);
    fn copy(map: &Map, from: NodeId, out: &mut Map, to: NodeId, ids: &mut Vec<Option<NodeId>>) {
        for &c in &map.nodes[from].children {
            let mut n = map.nodes[c].clone();
            n.parent = Some(to);
            n.children.clear();
            out.nodes.push(n);
            let nid = out.nodes.len() - 1;
            out.nodes[to].children.push(nid);
            if let Some(slot) = ids.get_mut(c) {
                *slot = Some(nid);
            }
            crate::model::deep(|| copy(map, c, out, nid, ids));
        }
    }
    copy(map, id, &mut out, 0, &mut ids);
    let at = |n: NodeId| ids.get(n).copied().flatten();
    for a in &map.arrows {
        if let (Some(from), Some(to)) = (at(a.from), at(a.to)) {
            out.arrows.push(Arrow { from, to, ..a.clone() });
        }
    }
    (out, ids)
}

/// Schneidet den Teilbaum ab `id` aus: entfernt ihn aus der Map und gibt ihn mit allen
/// Beziehungen zurück, auch denen nach draußen. Gibt außerdem den neu zu wählenden Punkt zurück.
pub fn cut_subtree(map: &mut Map, id: NodeId) -> Option<(Clip, NodeId)> {
    map.nodes[id].parent?;
    // Kennungen sichern: die Wurzel (erkennt beim Einfügen das Verschieben) und die Punkte
    // außerhalb, mit denen Beziehungen bestehen
    map.ensure_uid(id);
    let (_, ids) = subtree_ids(map, id);
    let inside = |n: NodeId| ids.get(n).copied().flatten();
    let crossing: Vec<(Arrow, NodeId, NodeId, bool)> = map
        .arrows
        .iter()
        .filter_map(|a| match (inside(a.from), inside(a.to)) {
            (Some(i), None) => Some((a.clone(), i, a.to, true)),
            (None, Some(i)) => Some((a.clone(), i, a.from, false)),
            _ => None,
        })
        .collect();
    let mut outer = Vec::with_capacity(crossing.len());
    for (arrow, inner, other, outgoing) in crossing {
        let other = map.ensure_uid(other);
        outer.push(OuterArrow { arrow, inner, other, outgoing });
    }
    let sub = subtree(map, id);
    let next = map.remove(id)?;
    Some((Clip { map: sub, outer, cut: true }, next))
}

/// Fügt die Zwischenablage unter `parent` ein. Das erste Einfügen nach dem Ausschneiden
/// verschiebt: Kennungen (Ziele von Links) bleiben, Beziehungen nach draußen kommen zurück.
/// Sonst entsteht eine Kopie mit eigenen Kennungen; Links und Beziehungen innerhalb der
/// Kopie zeigen auf die kopierten Punkte.
pub fn paste_clip(map: &mut Map, parent: NodeId, clip: &Clip, index: Option<usize>) -> NodeId {
    let root_uid = &clip.map.nodes[clip.map.root].uid;
    let alive = |map: &Map, uid: &str| map.nodes.iter().position(|n| n.alive && n.uid == uid);
    let moving = clip.cut && !root_uid.is_empty() && alive(map, root_uid).is_none();
    let ids = graft_ids(map, parent, &clip.map, index, moving);
    if moving {
        for o in &clip.outer {
            let (Some(other), Some(&inner)) = (alive(map, &o.other), ids.get(o.inner)) else { continue };
            let (from, to) = if o.outgoing { (inner, other) } else { (other, inner) };
            if !map.arrows.iter().any(|a| a.from == from && a.to == to) {
                map.arrows.push(Arrow { from, to, ..o.arrow.clone() });
            }
        }
    }
    ids[clip.map.root]
}

/// Hängt `sub` als letztes Kind unter `parent` ein und gibt die neue Wurzel zurück.
/// Beziehungen und Links innerhalb von `sub` zeigen danach auf die eingefügten Punkte.
pub fn graft(map: &mut Map, parent: NodeId, sub: &Map, index: Option<usize>) -> NodeId {
    graft_ids(map, parent, sub, index, false)[sub.root]
}

/// Wie [`graft`], liefert die Zuordnung Index in `sub` → neuer Index. Mit `keep_uids` behalten
/// die Punkte ihre Kennung, sofern kein lebender Punkt sie schon trägt (Verschieben).
fn graft_ids(map: &mut Map, parent: NodeId, sub: &Map, index: Option<usize>, keep_uids: bool) -> Vec<NodeId> {
    fn put(map: &mut Map, parent: NodeId, sub: &Map, sid: NodeId, index: Option<usize>, ids: &mut Vec<NodeId>) -> NodeId {
        let mut n = sub.nodes[sid].clone();
        n.parent = Some(parent);
        n.children.clear();
        n.alive = true;
        // Kopien bekommen eine eigene Kennung (wird unten bei Bedarf vergeben)
        n.uid.clear();
        // frei schweben nur Hauptpunkte
        if parent != map.root || sid != sub.root {
            n.free = None;
        }
        map.nodes.push(n);
        let id = map.nodes.len() - 1;
        if let Some(slot) = ids.get_mut(sid) {
            *slot = id;
        }
        let ch = &mut map.nodes[parent].children;
        match index {
            Some(i) if i <= ch.len() => ch.insert(i, id),
            _ => ch.push(id),
        }
        for &c in &sub.nodes[sid].children {
            crate::model::deep(|| put(map, id, sub, c, None, ids));
        }
        id
    }
    let mut ids = vec![usize::MAX; sub.nodes.len()];
    let id = put(map, parent, sub, sub.root, index, &mut ids);
    if keep_uids {
        for (sid, &nid) in ids.iter().enumerate() {
            let uid = &sub.nodes[sid].uid;
            if nid != usize::MAX && !uid.is_empty() && !map.nodes.iter().any(|n| n.alive && n.uid == *uid) {
                map.nodes[nid].uid = uid.clone();
            }
        }
    }
    // Links innerhalb des Teilbaums auf die eingefügten Punkte umbiegen
    let targets: Vec<(NodeId, String)> = ids
        .iter()
        .enumerate()
        .filter(|&(sid, &nid)| nid != usize::MAX && !sub.nodes[sid].uid.is_empty() && map.nodes[nid].uid != sub.nodes[sid].uid)
        .map(|(sid, &nid)| (nid, format!("#{}", sub.nodes[sid].uid)))
        .collect();
    for (nid, old) in targets {
        let users: Vec<NodeId> = ids.iter().copied().filter(|&u| u != usize::MAX && map.nodes[u].link.as_deref() == Some(old.as_str())).collect();
        if users.is_empty() {
            continue;
        }
        let new = format!("#{}", map.ensure_uid(nid));
        for u in users {
            map.nodes[u].link = Some(new.clone());
        }
    }
    // Beziehungen innerhalb des Teilbaums
    let at = |n: NodeId| ids.get(n).copied().filter(|&x| x != usize::MAX);
    for a in &sub.arrows {
        if let (Some(from), Some(to)) = (at(a.from), at(a.to)) {
            map.arrows.push(Arrow { from, to, ..a.clone() });
        }
    }
    if parent == map.root {
        // Seiten ohne den neuen Punkt zählen
        let others = || map.nodes[map.root].children.iter().filter(|&&c| c != id);
        let left = others().filter(|&&c| map.nodes[c].side == Side::Left).count();
        let right = others().count() - left;
        map.nodes[id].side = if left < right { Side::Left } else { Side::Right };
    }
    ids
}

/// Liest eine eingerückte Gliederung (Tabs, Leerzeichen, „- “, „* “, „# “) als Teilbäume.
pub fn parse_outline(text: &str) -> Vec<Map> {
    let mut roots: Vec<Map> = Vec::new();
    // Stapel: (Einrückung, Knoten im letzten Baum)
    let mut stack: Vec<(usize, NodeId)> = Vec::new();
    let mut heading_base: Option<usize> = None;
    for raw in text.lines() {
        if raw.trim().is_empty() {
            continue;
        }
        let expanded = raw.replace('\t', "    ");
        let mut indent = expanded.len() - expanded.trim_start().len();
        let mut t = expanded.trim_start();
        if let Some(h) = t.strip_prefix('#') {
            let level = 1 + h.chars().take_while(|&c| c == '#').count();
            indent = (level - 1) * 1000;
            heading_base = Some(indent);
            t = h.trim_start_matches('#').trim_start();
        } else {
            if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("• ")) {
                t = r;
            }
            // Listen unter einer Überschrift gehören zu ihr
            if let Some(b) = heading_base {
                indent += b + 500;
            }
        }
        let t = t.trim_end();
        while stack.last().is_some_and(|&(i, _)| i >= indent) {
            stack.pop();
        }
        match stack.last() {
            None => {
                roots.push(Map::new(t));
                stack.clear();
                stack.push((indent, 0));
            }
            Some(&(_, parent)) => {
                let m = roots.last_mut().unwrap();
                let id = m.add_child(parent, t);
                stack.push((indent, id));
            }
        }
    }
    roots
}

/// Gliederung als Text, zwei Leerzeichen pro Ebene – für die System-Zwischenablage.
pub fn outline_text(map: &Map, id: NodeId) -> String {
    fn walk(map: &Map, id: NodeId, d: usize, out: &mut String) {
        out.push_str(&"  ".repeat(d));
        out.push_str(&map.nodes[id].text.replace('\n', " "));
        out.push('\n');
        for &c in &map.nodes[id].children {
            crate::model::deep(|| walk(map, c, d + 1, out));
        }
    }
    let mut s = String::new();
    walk(map, id, 0, &mut s);
    s
}

// ---------- Registry ----------

macro_rules! cmd {
    ($id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: true }
    };
    (query $id:literal, $label:literal, [$($m:literal),*], $sc:expr, $params:literal, $en:expr, $run:expr) => {
        CommandSpec { id: $id, label: $label, menu: &[$($m),*], shortcut: $sc, params: $params, enabled: $en, run: $run, undoable: false }
    };
}
pub(crate) use cmd;

/// Überträgt das Aussehen von `from` auf `to` (Pinsel „Format übertragen“). Die Schriftgröße wird
/// in Punkt übernommen, weil die Grundgröße je Ebene verschieden ist; die Astfarbe so, wie sie an
/// der Quelle sichtbar ist (eigene oder die des Hauptasts).
/// `auto`: Ausrichtung ohne eigene Angabe an Quelle und Ziel ("left" | "center"); sie hängt an der
/// Anordnung und kommt deshalb von der Oberfläche.
fn copy_format(map: &mut Map, from: NodeId, to: NodeId, palette: &[String], auto: [Option<&str>; 2]) {
    if from == to {
        return;
    }
    let (fd, td) = (map.depth(from), map.depth(to));
    let src = &map.nodes[from];
    let pt = crate::model::base_font_size(fd) * src.font_scale.unwrap_or(1.0);
    // 6–96 pt wie bei „Schrift“; im Bereich, den die Datei kennt, damit Speichern nichts ändert
    let scale = (pt.clamp(6.0, 96.0) / crate::model::base_font_size(td)).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX);
    // sichtbare Ausrichtung der Quelle; fest gesetzt nur, wo das Ziel sie nicht ohnehin hätte.
    // Ohne Angabe der automatischen Ausrichtungen bleibt die gespeicherte Angabe unverändert.
    let align = match (src.align.clone(), auto[0], auto[1]) {
        (Some(a), _, Some(t)) if a == t => None,
        (Some(a), _, _) => Some(a),
        (None, Some(f), Some(t)) if f != t => Some(f.to_string()),
        (None, _, _) => None,
    };
    let (font, bold, italic, underline, strike, text_color, background) =
        (src.font.clone(), src.bold, src.italic, src.underline, src.strike, src.text_color.clone(), src.background.clone());
    // automatische Farbe eines Hauptasts aus der Farbreihe des Designs
    let auto = |m: &Map, b: NodeId| -> Option<String> {
        let idx = if m.style.rainbow { m.nodes[m.root].children.iter().position(|&c| c == b).unwrap_or(0) } else { 0 };
        palette.get(idx % palette.len().max(1)).cloned()
    };
    // Farbe des Hauptasts: gespeichert oder automatisch
    let branch = |m: &Map, id: NodeId| -> Option<String> {
        let b = m.branch_of(id)?;
        m.nodes[b].color.clone().or_else(|| auto(m, b))
    };
    let color = (fd >= 1 && td >= 1).then(|| {
        // sichtbare Astfarbe der Quelle (eigene, sonst die ihres Hauptasts)
        let want = map.nodes[from].color.clone().or_else(|| branch(map, from));
        // was das Ziel ohne eigene Farbe zeigen würde
        let inherited = if td >= 2 { branch(map, to) } else { auto(map, to) };
        let same = want.as_deref().map(str::to_ascii_lowercase) == inherited.as_deref().map(str::to_ascii_lowercase);
        if same { None } else { want }
    });
    let n = &mut map.nodes[to];
    n.font = font;
    n.font_scale = ((scale - 1.0).abs() > 1e-3).then_some(scale);
    n.bold = bold;
    n.italic = italic;
    n.underline = underline;
    n.strike = strike;
    n.align = align;
    n.text_color = text_color;
    n.background = background;
    if let Some(c) = color {
        n.color = c;
    }
}

pub fn always(_: &Session, _: NodeId) -> Result<()> {
    Ok(())
}
pub(crate) fn not_root(s: &Session, t: NodeId) -> Result<()> {
    if t == s.map.root { Err("das zentrale Thema ist ausgewählt".into()) } else { Ok(()) }
}
/// Befehle, die Punkte umhängen, die Seite wechseln oder die Anordnung ändern.
const STRUCTURE_CMDS: &[&str] = &["node.reparent", "node.indent", "node.outdent", "node.set", "node.float", "layout.balance", "style.set", "style.design", "layout.direction"];

/// Von Hand gebogene Äste sind als Versatz zu Anfang und Ende der Linie gespeichert. Hängt ein
/// Punkt woanders, wechselt er die Seite oder ändert sich die Anordnung, zeigte die alte Biegung
/// in die falsche Richtung (Schleife über den Elternpunkt): dann führt die Linie wieder automatisch.
fn drop_stale_bends(before: &Map, after: &mut Map) {
    let relayout = before.style.layout != after.style.layout;
    let stale: Vec<NodeId> = (0..after.nodes.len())
        .filter(|&i| after.nodes[i].alive && after.nodes[i].bend.is_some())
        .filter(|&i| {
            let n = &after.nodes[i];
            // umgehängt, gelöst/eingefügt oder auf der anderen Seite (Seite des Hauptasts)
            relayout || before.nodes.get(i).is_none_or(|o| !o.alive || o.parent != n.parent || o.free.is_some() != n.free.is_some() || before.side_of(i) != after.side_of(i))
        })
        .collect();
    for i in stale {
        after.nodes[i].bend = None;
    }
}

fn prev_sibling(s: &Session, id: NodeId) -> Option<NodeId> {
    let parent = s.map.nodes[id].parent?;
    let kids = &s.map.nodes[parent].children;
    let pos = kids.iter().position(|&c| c == id)?;
    let prev = kids[..pos].iter().rev().copied().find(|&c| s.map.nodes[c].side == s.map.nodes[id].side || parent != s.map.root)?;
    Some(prev)
}
fn has_prev_sibling(s: &Session, t: NodeId) -> Result<()> {
    if prev_sibling(s, t).is_some() { Ok(()) } else { Err("kein Nachbarpunkt davor".into()) }
}
fn deep(s: &Session, t: NodeId) -> Result<()> {
    if s.map.depth(t) >= 2 { Ok(()) } else { Err("nur für Unterpunkte ab Ebene 2".into()) }
}
/// Farbparameter: `#rrggbb`, `"none"` (keine Farbe) oder fehlend/null (automatisch).
pub(crate) fn color_param(p: &Json, key: &str) -> Result<Option<String>> {
    match p.get(key).and_then(Json::as_str) {
        None => Ok(None),
        Some(c) => crate::theme::valid_color(c).map(Some).ok_or_else(|| "Farbe als #rrggbb oder none".into()),
    }
}
pub(crate) fn has_branch(s: &Session, t: NodeId) -> Result<()> {
    if s.map.depth(t) >= 1 { Ok(()) } else { Err("kein Ast ausgewählt".into()) }
}
fn foldable(s: &Session, t: NodeId) -> Result<()> {
    not_root(s, t)?;
    if s.map.nodes[t].children.is_empty() { Err("keine Unterpunkte".into()) } else { Ok(()) }
}
pub fn can_undo(s: &Session, _: NodeId) -> Result<()> {
    if s.undo.is_empty() { Err("nichts rückgängig zu machen".into()) } else { Ok(()) }
}
pub fn can_redo(s: &Session, _: NodeId) -> Result<()> {
    if s.redo.is_empty() { Err("nichts zu wiederholen".into()) } else { Ok(()) }
}

/// Hauptast (Spalte/Gruppe) per id oder Name; fehlt er, wird er unter der Mitte angelegt.
fn column_ref(s: &mut Session, v: Option<&Json>, default: &str) -> Result<NodeId> {
    let root = s.map.root;
    let name = match v {
        Some(Json::Number(_)) => {
            let id = s.node_ref(v)?;
            if s.map.nodes[id].parent != Some(root) {
                return Err("die Spalte muss ein Hauptast sein".into());
            }
            return Ok(id);
        }
        Some(Json::String(t)) if !t.trim().is_empty() => t.trim().to_string(),
        _ => default.to_string(),
    };
    if let Some(&c) = s.map.nodes[root].children.iter().find(|&&c| s.map.nodes[c].text.trim() == name) {
        return Ok(c);
    }
    Ok(s.map.add_child(root, &name))
}

/// Bilddatei einlesen (relativ zur Map-Datei) und als data:-Adresse zurückgeben.
pub(crate) fn embed_image(s: &Session, file: &str) -> Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = std::path::Path::new(file.trim_start_matches("file:"));
        let path = match (path.is_relative(), s.path.as_ref().and_then(|p| p.parent())) {
            (true, Some(dir)) if dir.join(path).exists() => dir.join(path),
            _ => path.to_path_buf(),
        };
        crate::media::embed_file(&path)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (s, file);
        Err("Bilder einbetten geht hier nicht".into())
    }
}

/// Größte erlaubte Lage auf der Arbeitsfläche (verhindert inf/NaN aus riesigen Werten).
const COORD_MAX: f32 = 1.0e6;

/// Koordinate aus den Parametern: endlich und begrenzt, sonst der Vorgabewert.
/// Kollisionsschutz ohne Oberfläche: Anordnung mit geschätzten Größen (wie die
/// Kommandozeile) und derselben Prüfung wie beim Ziehen in der App.
fn avoid_move(map: &Map, id: NodeId, delta: (f32, f32)) -> (f32, f32) {
    let measure = |n: NodeId, depth: usize| {
        let size = crate::model::base_font_size(depth) * map.nodes[n].font_scale.unwrap_or(1.0);
        let lines = map.nodes[n].text.lines().count().max(1) as f32;
        let width = map.nodes[n].text.lines().map(crate::layout::estimate_text_width).fold(0.0, f32::max) * size / 13.0;
        (width + 24.0, lines * size * 1.3 + 14.0)
    };
    let layout = crate::layout::compute(map, map.style.layout, &measure);
    crate::layout::drag_delta(map, &layout, id, delta, std::iter::empty(), 0.0).map_or((0.0, 0.0), |h| (h.zug.versatz.0 as f32, h.zug.versatz.1 as f32))
}

pub(crate) fn coord(p: &Json, key: &str, default: f64) -> f32 {
    p.get(key).and_then(Json::as_f64).filter(|v| v.is_finite()).unwrap_or(default).clamp(-COORD_MAX as f64, COORD_MAX as f64) as f32
}

/// Ziehpunkte `[[x1, y1], [x2, y2]]`; `null` hebt die eigene Form auf.
fn bend_param(p: &Json, key: &str) -> std::result::Result<Option<[(f32, f32); 2]>, String> {
    let v = p.get(key).ok_or(format!("`{key}` fehlt"))?;
    if v.is_null() {
        return Ok(None);
    }
    let pt = |q: Option<&Json>| -> Option<(f32, f32)> {
        let a = q?.as_array()?;
        let f = |i: usize| a.get(i)?.as_f64().filter(|x| x.is_finite()).map(|x| x.clamp(-COORD_MAX as f64, COORD_MAX as f64) as f32);
        Some((f(0)?, f(1)?))
    };
    let arr = v.as_array().ok_or(format!("`{key}` muss [[x, y], [x, y]] oder null sein"))?;
    match (arr.len(), pt(arr.first()), pt(arr.get(1))) {
        (2, Some(a), Some(b)) => Ok(Some([a, b])),
        _ => Err(format!("`{key}` muss [[x, y], [x, y]] oder null sein")),
    }
}

pub(crate) fn str_param<'a>(p: &'a Json, k: &str) -> Option<&'a str> {
    p.get(k).and_then(Json::as_str)
}

fn set_extras(s: &mut Session, id: NodeId, p: &Json) {
    if let Some(n) = str_param(p, "note") {
        s.map.nodes[id].note = n.into();
    }
    if let Some(l) = str_param(p, "link").filter(|l| !l.is_empty()) {
        s.map.nodes[id].link = Some(l.into());
    }
}

fn set_text(s: &mut Session, id: NodeId, p: &Json) {
    if let Some(t) = str_param(p, "text") {
        s.map.nodes[id].text = crate::model::clean_text(t);
    }
}

pub fn command_specs() -> &'static [CommandSpec] {
    static SPECS: std::sync::OnceLock<Vec<CommandSpec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(|| {
        vec![
            // ----- Punkte -----
            cmd!("node.addChild", "Unterpunkt anlegen", ["Start", "Punkte"], Some("Tab"), "{id|path|find?: Elternpunkt, text?: string, note?: string, link?: string}", always, |s, p| {
                let parent = s.target(p)?;
                let id = s.map.add_child(parent, str_param(p, "text").unwrap_or(""));
                s.map.nodes[parent].folded = false;
                set_extras(s, id, p);
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.addSibling", "Nachbarpunkt anlegen", ["Start", "Punkte"], Some("Enter"), "{id|path|find?: Bezugspunkt, text?: string}", always, |s, p| {
                let at = s.target(p)?;
                let id = if at == s.map.root { s.map.add_child(at, "") } else { s.map.add_sibling(at, "").ok_or("kein Elternpunkt")? };
                set_text(s, id, p);
                set_extras(s, id, p);
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.addBefore", "Thema davor", ["Start", "Punkte"], None, "{id|path|find?: Bezugspunkt, text?: string} – neuer Nachbarpunkt vor dem Bezugspunkt", not_root, |s, p| {
                let at = s.target(p)?;
                let parent = s.map.nodes[at].parent.ok_or("kein Elternpunkt")?;
                let id = s.map.add_child(parent, "");
                // an die Stelle vor `at` rücken
                let kids = &mut s.map.nodes[parent].children;
                kids.retain(|&c| c != id);
                let pos = kids.iter().position(|&c| c == at).unwrap_or(0);
                kids.insert(pos, id);
                s.map.nodes[id].side = s.map.nodes[at].side;
                set_text(s, id, p);
                set_extras(s, id, p);
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.addParent", "Elternthema einfügen", ["Start", "Punkte"], None, "{id|path|find?, text?: string} – neuer Punkt zwischen dem Punkt und seinem Elternpunkt", not_root, |s, p| {
                let at = s.target(p)?;
                let parent = s.map.nodes[at].parent.ok_or("kein Elternpunkt")?;
                let id = s.map.add_child(parent, "");
                let kids = &mut s.map.nodes[parent].children;
                kids.retain(|&c| c != id);
                let pos = kids.iter().position(|&c| c == at).unwrap_or(0);
                kids[pos] = id;
                s.map.nodes[id].side = s.map.nodes[at].side;
                // freie Lage und Verschiebung wandern zum neuen Elternpunkt
                s.map.nodes[id].free = s.map.nodes[at].free.take();
                s.map.nodes[id].offset = s.map.nodes[at].offset.take();
                s.map.nodes[at].parent = Some(id);
                s.map.nodes[id].children.push(at);
                set_text(s, id, p);
                set_extras(s, id, p);
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.addMain", "Hauptast anlegen", ["Start", "Punkte"], None, "{text?: string, side?: \"left\"|\"right\"}", always, |s, p| {
                let root = s.map.root;
                let id = s.map.add_child(root, str_param(p, "text").unwrap_or(""));
                match str_param(p, "side") {
                    Some("left") => s.map.nodes[id].side = Side::Left,
                    Some("right") => s.map.nodes[id].side = Side::Right,
                    _ => {}
                }
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.edit", "Text ändern", ["Start", "Punkte"], Some("F2"), "{id|path?, newText: string}", always, |s, p| {
                let id = s.target(p)?;
                let t = str_param(p, "newText").ok_or("`newText` fehlt")?;
                s.map.nodes[id].text = t.to_string();
                s.sel = id;
                Ok(json!({"id": id}))
            }),
            cmd!("node.set", "Punkt ändern", [], None, "{id|path|find?: Punkt, newText?, note?, link?, bold?, background?, color?, folded?, side?}", always, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                if let Some(t) = str_param(p, "newText") {
                    n.text = t.into();
                }
                if let Some(t) = str_param(p, "note") {
                    n.note = t.into();
                }
                if let Some(v) = p.get("link") {
                    n.link = v.as_str().filter(|s| !s.is_empty()).map(String::from);
                }
                if let Some(b) = p.get("bold").and_then(Json::as_bool) {
                    n.bold = b;
                }
                if p.get("background").is_some() {
                    n.background = color_param(p, "background")?;
                }
                if p.get("color").is_some() {
                    n.color = color_param(p, "color")?;
                }
                if let Some(b) = p.get("folded").and_then(Json::as_bool) {
                    n.folded = b && n.parent.is_some();
                }
                match str_param(p, "side") {
                    Some("left") => n.side = Side::Left,
                    Some("right") => n.side = Side::Right,
                    _ => {}
                }
                Ok(s.node_json(id, false))
            }),
            cmd!("node.delete", "Punkt löschen", ["Start", "Punkte"], Some("Delete"), "{id|path|find?}", always, |s, p| {
                let id = s.target(p)?;
                if id == s.map.root {
                    return Err("das zentrale Thema kann nicht gelöscht werden".into());
                }
                let next = s.map.remove(id).unwrap_or(s.map.root);
                s.sel = next;
                Ok(json!({"selected": next}))
            }),
            cmd!("node.moveUp", "Nach oben", ["Start", "Anordnen"], Some("Cmd+Up"), "{id|path?}", not_root, |s, p| {
                let id = s.target(p)?;
                s.map.move_within(id, -1);
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.moveDown", "Nach unten", ["Start", "Anordnen"], Some("Cmd+Down"), "{id|path?}", not_root, |s, p| {
                let id = s.target(p)?;
                s.map.move_within(id, 1);
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.outdent", "Eine Ebene höher", ["Start", "Anordnen"], Some("Shift+Tab"), "{id|path?} – Punkt wird Nachbar seines Elternpunkts (direkt dahinter)", deep, |s, p| {
                let id = s.target(p)?;
                let parent = s.map.nodes[id].parent.ok_or("kein Elternpunkt")?;
                let grand = s.map.nodes[parent].parent.ok_or("schon auf der obersten Ebene")?;
                s.map.nodes[parent].children.retain(|&c| c != id);
                let pos = s.map.nodes[grand].children.iter().position(|&c| c == parent).map_or(s.map.nodes[grand].children.len(), |i| i + 1);
                s.map.nodes[grand].children.insert(pos, id);
                s.map.nodes[id].parent = Some(grand);
                s.map.nodes[id].side = s.map.nodes[parent].side;
                s.map.nodes[id].free = None;
                s.map.nodes[id].offset = None;
                s.sel = id;
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.indent", "Eine Ebene tiefer", ["Start", "Anordnen"], Some("Cmd+Right"), "{id|path?} – Punkt wird letzter Unterpunkt des Nachbarn davor", has_prev_sibling, |s, p| {
                let id = s.target(p)?;
                let prev = prev_sibling(s, id).ok_or("kein Nachbarpunkt davor")?;
                if !s.map.reparent(id, prev) {
                    return Err("dorthin kann der Punkt nicht".into());
                }
                s.map.nodes[id].free = None;
                s.map.nodes[id].offset = None;
                s.sel = id;
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.reparent", "Umhängen", [], None, "{id|path: Punkt, parent: id|path}", always, |s, p| {
                let id = s.target(p)?;
                let parent = s.node_ref(p.get("parent")).map_err(|e| format!("parent: {e}"))?;
                if !s.map.reparent(id, parent) {
                    return Err("dorthin kann der Punkt nicht".into());
                }
                s.map.nodes[id].free = None;
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.toggleFold", "Ein-/Ausklappen", ["Start", "Anordnen"], Some("Space"), "{id|path?}", foldable, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                n.folded = !n.folded;
                Ok(json!({"folded": n.folded}))
            }),
            CommandSpec {
                id: "node.select",
                label: "Auswählen",
                menu: &[],
                shortcut: None,
                params: "{id|path|find}",
                enabled: always,
                run: |s, p| {
                    s.sel = s.target(p)?;
                    Ok(s.node_json(s.sel, false))
                },
                undoable: false,
            },
            // ----- Format -----
            cmd!("format.bold", "Fett", ["Start", "Format"], Some("Cmd+B"), "{id|path?}", deep, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                n.bold = !n.bold;
                Ok(json!({"bold": n.bold}))
            }),
            cmd!("format.marker", "Markierung", ["Start", "Format"], None, "{color: \"#rrggbb\"|\"none\"|null} – none: keine Füllung, null: wie das Design", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].background = color_param(p, "color")?;
                Ok(json!({}))
            }),
            cmd!("format.branchColor", "Astfarbe", ["Format", "Astfarbe"], None, "{color: \"#rrggbb\"|\"none\"|null} – none: keine Farbe (neutral, ohne Füllung), null: automatisch", has_branch, |s, p| {
                let id = s.target(p)?;
                let b = s.map.branch_of(id).ok_or("kein Ast")?;
                s.map.nodes[b].color = color_param(p, "color")?;
                Ok(json!({}))
            }),
            // ----- Verlauf und Zwischenablage -----
            cmd!(query "edit.undo", "Rückgängig", ["Start", "Verlauf"], Some("Cmd+Z"), "{steps?: number}", can_undo, |s, p| {
                let n = p.get("steps").and_then(Json::as_u64).unwrap_or(1).max(1);
                for _ in 0..n {
                    let Some((label, m)) = s.undo.pop() else { break };
                    let cur = std::mem::replace(&mut s.map, m);
                    s.redo.push((label, cur));
                }
                s.dirty = true;
                s.fix_selection();
                Ok(json!({}))
            }),
            cmd!(query "edit.redo", "Wiederholen", ["Start", "Verlauf"], Some("Cmd+Shift+Z"), "{steps?: number}", can_redo, |s, p| {
                let n = p.get("steps").and_then(Json::as_u64).unwrap_or(1).max(1);
                for _ in 0..n {
                    let Some((label, m)) = s.redo.pop() else { break };
                    let cur = std::mem::replace(&mut s.map, m);
                    s.undo.push((label, cur));
                }
                s.dirty = true;
                s.fix_selection();
                Ok(json!({}))
            }),
            cmd!(query "edit.copy", "Kopieren", ["Start", "Zwischenablage"], Some("Cmd+C"), "{id|path?}", always, |s, p| {
                let id = s.target(p)?;
                s.clipboard = Some(Clip::copy(subtree(&s.map, id)));
                Ok(json!({"text": outline_text(&s.map, id)}))
            }),
            cmd!("edit.cut", "Ausschneiden", ["Start", "Zwischenablage"], Some("Cmd+X"), "{id|path?}", not_root, |s, p| {
                let id = s.target(p)?;
                if id == s.map.root {
                    return Err("das zentrale Thema kann nicht ausgeschnitten werden".into());
                }
                let text = outline_text(&s.map, id);
                let (clip, next) = cut_subtree(&mut s.map, id).ok_or("kein Elternpunkt")?;
                s.clipboard = Some(clip);
                s.sel = next;
                Ok(json!({"text": text}))
            }),
            cmd!("edit.paste", "Einfügen", ["Start", "Zwischenablage"], Some("Cmd+V"), "{id|path?: Ziel, text?: Gliederung}", always, |s, p| {
                let parent = s.target(p)?;
                let subs: Vec<Clip> = match str_param(p, "text") {
                    Some(t) => parse_outline(t).into_iter().map(Clip::copy).collect(),
                    None => s.clipboard.clone().into_iter().collect(),
                };
                if subs.is_empty() {
                    return Err("nichts zum Einfügen".into());
                }
                let mut last = parent;
                for sub in &subs {
                    last = paste_clip(&mut s.map, parent, sub, None);
                }
                s.map.nodes[parent].folded = false;
                s.sel = last;
                Ok(json!({"inserted": subs.len(), "id": last}))
            }),
            cmd!("edit.duplicate", "Duplizieren", ["Start", "Zwischenablage"], Some("Cmd+D"), "{id|path?}", not_root, |s, p| {
                let id = s.target(p)?;
                let parent = s.map.nodes[id].parent.ok_or("kein Elternpunkt")?;
                let pos = s.map.nodes[parent].children.iter().position(|&c| c == id).map(|i| i + 1);
                let sub = subtree(&s.map, id);
                let nid = graft(&mut s.map, parent, &sub, pos);
                s.map.nodes[nid].side = s.map.nodes[id].side;
                if let Some((x, y)) = s.map.nodes[id].free {
                    s.map.nodes[nid].free = Some((x + 30.0, y + 30.0));
                }
                s.sel = nid;
                Ok(json!({"id": nid}))
            }),
            // ----- Ansicht (ändert die Map: Ein-/Ausklappen wird gespeichert) -----
            cmd!("view.collapseAll", "Alles einklappen", ["Ansicht", "Gliederung"], None, "{}", always, |s, _| {
                let root = s.map.root;
                for id in s.map.preorder() {
                    if id != root && !s.map.nodes[id].children.is_empty() {
                        s.map.nodes[id].folded = true;
                    }
                }
                s.sel = root;
                Ok(json!({}))
            }),
            cmd!("view.expandAll", "Alles ausklappen", ["Ansicht", "Gliederung"], None, "{}", always, |s, _| {
                for n in s.map.nodes.iter_mut() {
                    n.folded = false;
                }
                Ok(json!({}))
            }),
            // ----- Datei -----
            CommandSpec {
                id: "file.new",
                label: "Neu",
                menu: &["Datei"],
                shortcut: Some("Cmd+N"),
                params: "{title?: string, template?: Nummer der Vorlage (0 = leer, siehe Datei › Neu)}",
                enabled: always,
                run: |s, p| {
                    let t = p.get("template").and_then(Json::as_u64).unwrap_or(0) as usize;
                    if t >= crate::templates::TEMPLATES.len() {
                        return Err(format!("Vorlage {t} gibt es nicht (0–{})", crate::templates::TEMPLATES.len() - 1));
                    }
                    let mut map = crate::templates::template(t);
                    if let Some(t) = str_param(p, "title") {
                        map.nodes[map.root].text = t.into();
                    }
                    *s = Session::new(map);
                    Ok(json!({}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.open",
                label: "Öffnen",
                menu: &["Datei"],
                shortcut: Some("Cmd+O"),
                params: "{path: string, password?: string (bei geschützten Dateien)}",
                enabled: always,
                run: |s, p| {
                    let Some(path) = str_param(p, "path") else {
                        s.ui_requests.push(UiRequest::Dialog("open"));
                        return Ok(json!({}));
                    };
                    *s = Session::open_with(path, str_param(p, "password"))?;
                    Ok(json!({"nodes": s.map.count()}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.save",
                label: "Speichern",
                menu: &["Datei"],
                shortcut: Some("Cmd+S"),
                params: "{}",
                enabled: always,
                run: |s, _| {
                    let Some(path) = s.path.clone() else {
                        s.ui_requests.push(UiRequest::Dialog("saveAs"));
                        return Ok(json!({}));
                    };
                    s.save_to(path)?;
                    Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string())}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.saveAs",
                label: "Speichern unter",
                menu: &["Datei"],
                shortcut: Some("Cmd+Shift+S"),
                params: "{path: string}",
                enabled: always,
                run: |s, p| {
                    let Some(path) = str_param(p, "path") else {
                        s.ui_requests.push(UiRequest::Dialog("saveAs"));
                        return Ok(json!({}));
                    };
                    s.save_to(PathBuf::from(path))?;
                    Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string())}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.protect",
                label: "Mit Kennwort schützen",
                menu: &["Datei"],
                shortcut: None,
                params: "{password?: string, remove?: bool} – verschlüsselt die Datei beim nächsten Speichern (Argon2id + XChaCha20-Poly1305); remove: Schutz aufheben; ohne Angaben fragt die Oberfläche",
                enabled: always,
                run: |s, p| {
                    if p.get("remove").and_then(Json::as_bool).unwrap_or(false) {
                        if s.password.take().is_some() {
                            s.dirty = true;
                        }
                        return Ok(json!({"protected": false}));
                    }
                    let Some(pw) = str_param(p, "password") else {
                        s.ui_requests.push(UiRequest::Dialog("password"));
                        return Ok(json!({"protected": s.password.is_some()}));
                    };
                    if pw.is_empty() {
                        return Err("Das Kennwort darf nicht leer sein – zum Aufheben `remove: true`".into());
                    }
                    s.password = Some(pw.to_string());
                    s.dirty = true;
                    Ok(json!({"protected": true}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.export",
                label: "Exportieren",
                menu: &["Datei"],
                shortcut: None,
                params: "{format: md|opml|html|mm|txt|docx|xlsx|pptx|xmind|mmap|json|km|ics|csv|enex|png|jpg|bmp|tiff|webp|gif|svg|pdf|eps|ps, path?: string, pages?: current|all (Standard current; Bilder und SVG bei all: eine Datei je Seite mit -1, -2 … im Namen)} – ohne path kommt der Inhalt zurück (nur Textformate)",
                enabled: always,
                run: |s, p| {
                    let fmt = str_param(p, "format").unwrap_or("md").to_ascii_lowercase();
                    let fmt = if fmt == "jpeg" { "jpg".to_string() } else { fmt };
                    let scope = match str_param(p, "pages") {
                        None => export::Scope::Current,
                        Some(v) => export::Scope::parse(v).ok_or_else(|| format!("unbekannte Seitenauswahl „{v}“ (current, all)"))?,
                    };
                    let path = str_param(p, "path");
                    let parts: Vec<Vec<u8>> = if export::RENDERED.contains(&fmt.as_str()) {
                        let r = renderer().ok_or("Bilder, SVG und PDF zeichnet nur die App bzw. mindfrei-cli")?;
                        r(s, &fmt, scope)?
                    } else if export::DOCUMENTS.contains(&fmt.as_str()) {
                        // PowerPoint zeigt ein Bild der Map, wenn ein Zeichenkern da ist
                        let pngs = if fmt == "pptx" { renderer().and_then(|r| r(s, "png", scope).ok()) } else { None };
                        vec![export::document(&s.map, &fmt, scope, pngs.as_deref())?]
                    } else {
                        return Err(format!("unbekanntes Format „{fmt}“ (md, opml, html, mm, txt, docx, xlsx, pptx, xmind, mmap, json, km, ics, csv, enex, png, jpg, bmp, tiff, webp, gif, svg, pdf, eps, ps)"));
                    };
                    let text = matches!(fmt.as_str(), "md" | "markdown" | "opml" | "mm" | "txt" | "outline" | "html" | "svg" | "json" | "km" | "ics" | "csv" | "enex" | "eps" | "ps");
                    let Some(path) = path else {
                        return match parts.as_slice() {
                            [one] if text => Ok(json!({"content": String::from_utf8_lossy(one)})),
                            _ if text => Ok(json!({"content": parts.iter().map(|b| String::from_utf8_lossy(b).into_owned()).collect::<Vec<_>>()})),
                            _ => Err("`path` fehlt (Binärformat)".into()),
                        };
                    };
                    let total = parts.len();
                    let mut written = Vec::new();
                    for (i, bytes) in parts.iter().enumerate() {
                        let target = export::numbered_path(std::path::Path::new(path), i, total);
                        std::fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))?;
                        written.push(target.display().to_string());
                    }
                    let bytes: usize = parts.iter().map(Vec::len).sum();
                    if total == 1 {
                        Ok(json!({"path": path, "bytes": bytes}))
                    } else {
                        Ok(json!({"paths": written, "bytes": bytes}))
                    }
                },
                undoable: false,
            },
            // ----- Einfügen: freie Themen, Beziehungen, Umrandung, Zusammenfassung -----
            cmd!("node.addFloating", "Freies Thema", ["Einfügen", "Thema"], None, "{text?: string, x?: number, y?: number} – Lage relativ zur Mitte", always, |s, p| {
                let root = s.map.root;
                let n = s.map.nodes[root].children.iter().filter(|&&c| s.map.nodes[c].free.is_some()).count() as f64;
                let x = coord(p, "x", 260.0 + 40.0 * n);
                let y = coord(p, "y", -220.0 - 60.0 * n);
                let id = s.map.add_child(root, str_param(p, "text").unwrap_or(""));
                s.map.nodes[id].free = Some((x, y));
                s.sel = id;
                Ok(json!({"id": id}))
            }),
            cmd!("node.float", "Als freies Thema lösen", [], None, "{id|path|find?, x: number, y: number}", not_root, |s, p| {
                let id = s.target(p)?;
                let root = s.map.root;
                let x = coord(p, "x", 250.0);
                let y = coord(p, "y", -200.0);
                if s.map.nodes[id].parent != Some(root) && !s.map.reparent(id, root) {
                    return Err("nicht möglich".into());
                }
                s.map.nodes[id].free = Some((x, y));
                Ok(json!({}))
            }),
            cmd!("node.move", "Frei verschieben", [], None, "{id|path|find?, dx: number, dy: number, avoid?: bool} – verschiebt den Punkt samt Unterpunkten frei (relativ); avoid: wie beim Ziehen in der App vor anderen Themen, Sprechblasen und Zusammenfassungen anhalten und entlanggleiten (Größen geschätzt); gibt den ausgeführten Versatz zurück", not_root, |s, p| {
                let id = s.target(p)?;
                let mut dx = coord(p, "dx", 0.0);
                let mut dy = coord(p, "dy", 0.0);
                if p.get("avoid").and_then(Json::as_bool) == Some(true) {
                    (dx, dy) = avoid_move(&s.map, id, (dx, dy));
                }
                let n = &mut s.map.nodes[id];
                if let Some((x, y)) = n.free {
                    n.free = Some(((x + dx).clamp(-COORD_MAX, COORD_MAX), (y + dy).clamp(-COORD_MAX, COORD_MAX)));
                } else {
                    let (x, y) = n.offset.unwrap_or((0.0, 0.0));
                    let (nx, ny) = ((x + dx).clamp(-COORD_MAX, COORD_MAX), (y + dy).clamp(-COORD_MAX, COORD_MAX));
                    n.offset = if nx.abs() < 0.5 && ny.abs() < 0.5 { None } else { Some((nx, ny)) };
                }
                Ok(json!({"dx": dx, "dy": dy}))
            }),
            cmd!("node.resetPosition", "Lage zurücksetzen", ["Gestalten", "Anordnung"], None, "{id|path|find?, all?: bool} – hebt freie Verschiebungen auf (Teilbaum oder ganze Map)", always, |s, p| {
                let all = p.get("all").and_then(Json::as_bool).unwrap_or(false);
                let start = if all { s.map.root } else { s.target(p)? };
                let mut stack = vec![start];
                let mut count = 0;
                while let Some(id) = stack.pop() {
                    if s.map.nodes[id].offset.take().is_some() {
                        count += 1;
                    }
                    stack.extend(s.map.nodes[id].children.iter().copied());
                }
                Ok(json!({"reset": count}))
            }),
            cmd!("node.bend", "Ast biegen", [], None, "{id|path|find?, bend: [[x1, y1], [x2, y2]]|null} – Ziehpunkte der Linie zum Elternpunkt relativ zu ihrem Anfang bzw. Ende; null = automatische Führung", not_root, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].bend = bend_param(p, "bend")?;
                Ok(json!({}))
            }),
            cmd!("line.reset", "Linienform zurücksetzen", ["Gestalten", "Anordnung"], None, "{id|path|find?, all?: bool} – hebt von Hand gebogene Äste (Teilbaum oder ganze Map) und Beziehungen auf", always, |s, p| {
                let all = p.get("all").and_then(Json::as_bool).unwrap_or(false);
                let start = if all { s.map.root } else { s.target(p)? };
                let mut stack = vec![start];
                let mut inside = Vec::new();
                let mut count = 0;
                while let Some(id) = stack.pop() {
                    if s.map.nodes[id].bend.take().is_some() {
                        count += 1;
                    }
                    inside.push(id);
                    stack.extend(s.map.nodes[id].children.iter().copied());
                }
                for a in s.map.arrows.iter_mut().filter(|a| all || inside.contains(&a.from) || inside.contains(&a.to)) {
                    if a.bend.take().is_some() {
                        count += 1;
                    }
                }
                Ok(json!({"reset": count}))
            }),
            cmd!("node.attach", "Freies Thema anhängen", [], None, "{id|path|find?}", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].free = None;
                Ok(json!({}))
            }),
            cmd!("arrow.add", "Beziehung", ["Einfügen", "Beziehung"], None, "{from: id|path, to: id|path, label?: string}", always, |s, p| {
                let from = if p.get("from").is_some() { s.node_ref(p.get("from"))? } else { s.sel };
                let to = s.node_ref(p.get("to")).map_err(|e| format!("to: {e}"))?;
                if from == to || !s.map.nodes[from].alive || !s.map.nodes[to].alive {
                    return Err("ungültige Punkte".into());
                }
                s.map.arrows.push(Arrow { from, to, label: str_param(p, "label").unwrap_or("").into(), color: None, bend: None, look: None });
                Ok(json!({"index": s.map.arrows.len() - 1}))
            }),
            cmd!("arrow.set", "Beziehung ändern", [], None, "{index: number, label?: string, color?: \"#rrggbb\"|null, bend?: [[x1, y1], [x2, y2]]|null (Ziehpunkte relativ zur Mitte von Anfangs- und Zielpunkt; null = automatisch), from?: Punkt, to?: Punkt (Linie an einen anderen Punkt hängen)}", always, |s, p| {
                let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                let bend = if p.get("bend").is_some() { Some(bend_param(p, "bend")?) } else { None };
                let from = p.get("from").map(|v| s.node_ref(Some(v))).transpose()?;
                let to = p.get("to").map(|v| s.node_ref(Some(v))).transpose()?;
                if let Some(a) = s.map.arrows.get(i) {
                    let (f, t) = (from.unwrap_or(a.from), to.unwrap_or(a.to));
                    if f == t {
                        return Err("Anfang und Ende einer Beziehung müssen verschiedene Punkte sein".into());
                    }
                }
                let a = s.map.arrows.get_mut(i).ok_or("keine solche Beziehung")?;
                if let Some(b) = bend {
                    a.bend = b;
                }
                if from.is_some_and(|f| f != a.from) || to.is_some_and(|t| t != a.to) {
                    // umgehängt: die alte Biegung passt nicht mehr
                    a.from = from.unwrap_or(a.from);
                    a.to = to.unwrap_or(a.to);
                    if bend.is_none() {
                        a.bend = None;
                    }
                }
                if let Some(l) = str_param(p, "label") {
                    a.label = l.into();
                }
                if p.get("color").is_some() {
                    a.color = color_param(p, "color")?;
                }
                Ok(json!({}))
            }),
            cmd!("arrow.remove", "Beziehung löschen", [], None, "{index: number}", always, |s, p| {
                let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                if i >= s.map.arrows.len() {
                    return Err("keine solche Beziehung".into());
                }
                s.map.arrows.remove(i);
                Ok(json!({}))
            }),
            cmd!("node.boundary", "Umrandung", ["Einfügen", "Umrandung"], None, "{id|path|find?, color?: \"#rrggbb\"|null} – ohne color umschalten", always, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                n.boundary = match p.get("color") {
                    Some(Json::String(_)) => color_param(p, "color")?,
                    Some(Json::Null) => None,
                    _ => if n.boundary.is_some() { None } else { Some("#9ad7d3".into()) },
                };
                Ok(json!({"boundary": n.boundary}))
            }),
            cmd!("node.summary", "Zusammenfassung", ["Einfügen", "Zusammenfassung"], None, "{id|path|find?, text?: string|null} – fasst die Unterpunkte zusammen", always, |s, p| {
                let id = s.target(p)?;
                if s.map.nodes[id].children.is_empty() {
                    return Err("der Punkt hat keine Unterpunkte".into());
                }
                s.map.nodes[id].summary = match p.get("text") {
                    Some(Json::String(t)) if !t.trim().is_empty() => Some(t.clone()),
                    Some(Json::Null) => None,
                    Some(_) => None,
                    None => if s.map.nodes[id].summary.is_some() { None } else { Some("Zusammenfassung".into()) },
                };
                Ok(json!({}))
            }),
            // ----- Bild, Schrift, Kommentare, Callout -----
            cmd!("node.image", "Bild", ["Einfügen", "Bild"], None, "{id|path|find?, file: string|null, embed?: bool (Standard true: Bild in die Datei übernehmen; false: nur Verweis)} – Bilddatei (PNG, JPEG …), data:-Adresse oder clip:Name", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].image = match p.get("file") {
                    Some(Json::String(f)) if !f.is_empty() => {
                        let embed = p.get("embed").and_then(Json::as_bool).unwrap_or(true);
                        if f.starts_with("data:") || f.starts_with("clip:") || f.contains("://") || !embed {
                            if f.starts_with("clip:") && !crate::media::is_clipart(f) {
                                return Err(format!("unbekanntes Clipart „{f}“ (inspect.cliparts)"));
                            }
                            Some(f.clone())
                        } else {
                            Some(embed_image(s, f)?)
                        }
                    }
                    _ => None,
                };
                Ok(json!({}))
            }),
            cmd!("node.clipart", "Clipart", ["Einfügen", "Clipart"], None, "{id|path|find?, name: Name|null} – eingebautes Clipart (inspect.cliparts)", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].image = match str_param(p, "name") {
                    Some(n) => {
                        let key = format!("clip:{}", n.trim().trim_start_matches("clip:"));
                        let key = if crate::media::is_clipart(&key) {
                            key
                        } else {
                            // auch der deutsche Name ist erlaubt
                            crate::media::CLIPARTS.iter().find(|(_, l)| l.eq_ignore_ascii_case(n.trim())).map(|(k, _)| format!("clip:{k}")).ok_or_else(|| format!("unbekanntes Clipart „{n}“"))?
                        };
                        Some(key)
                    }
                    None => None,
                };
                Ok(json!({}))
            }),
            cmd!("file.embedImages", "Bilder einbetten", ["Einfügen", "Bild"], None, "{} – alle verknüpften Bilddateien (aller Seiten) in die Datei übernehmen", always, |s, _| {
                let mut done = 0;
                let mut failed = Vec::new();
                for page in 0..s.map.page_count() {
                    let keys: Vec<(NodeId, String)> = {
                        let m = if page == s.map.page_index { &s.map } else { &s.map.pages[if page < s.map.page_index { page } else { page - 1 }].map };
                        m.nodes.iter().enumerate().filter(|(_, n)| n.alive).filter_map(|(i, n)| n.image.clone().map(|k| (i, k))).filter(|(_, k)| !k.starts_with("data:") && !k.starts_with("clip:") && !k.contains("://")).collect()
                    };
                    for (i, k) in keys {
                        match embed_image(s, &k) {
                            Ok(uri) => {
                                let at = s.map.page_index;
                                let m = if page == at { &mut s.map } else { &mut s.map.pages[if page < at { page } else { page - 1 }].map };
                                m.nodes[i].image = Some(uri);
                                done += 1;
                            }
                            Err(e) => failed.push(e),
                        }
                    }
                }
                Ok(json!({"embedded": done, "failed": failed}))
            }),
            cmd!("node.formula", "Formel", ["Einfügen", "Formel"], None, "{id|path|find?, tex: string|null} – Formel in TeX-Schreibweise, z. B. \\frac{a}{b}, x^2, \\sqrt{2}, \\sum_{i=1}^{n}", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].formula = match str_param(p, "tex") {
                    Some(t) if !t.trim().is_empty() => {
                        crate::formula::parse(t)?;
                        Some(t.trim().to_string())
                    }
                    _ => None,
                };
                Ok(json!({}))
            }),
            cmd!("node.table", "Tabelle", ["Einfügen", "Tabelle"], None, "{id|path|find?, rows?: n, cols?: n (neue leere Tabelle), cells?: [[Text]], csv?: Text (Trennzeichen ; , oder Tab), format?: Gestaltung (table.*: verbundene Zellen, Farben, Breiten), set?: {row, col, text}, addRow?: bool, addCol?: bool, deleteRow?: n, deleteCol?: n, remove?: bool}", always, |s, p| {
                let id = s.target(p)?;
                let mut t = s.map.nodes[id].table.clone();
                if p.get("remove").and_then(Json::as_bool) == Some(true) {
                    s.map.nodes[id].table = None;
                    crate::table::set_fmt(&mut s.map.nodes[id], Default::default());
                    return Ok(json!({}));
                }
                // neue Zellen von Hand: alte Gestaltung nur behalten, wenn sie noch passt
                let mut fmt = crate::table::fmt_of(&s.map.nodes[id]);
                let mut fresh = false;
                if let Some(c) = p.get("cells").and_then(Json::as_array) {
                    if c.is_empty() || c.iter().any(|r| !r.is_array()) || c.iter().all(|r| r.as_array().is_none_or(Vec::is_empty)) {
                        return Err("Keine Tabellendaten".into());
                    }
                    let rows: Vec<Vec<String>> = c.iter().map(|r| r.as_array().map(|r| r.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect()).unwrap_or_default()).collect();
                    t = crate::model::decode_table(&crate::model::encode_table(&rows));
                } else if let Some(csv) = str_param(p, "csv") {
                    let rows = crate::model::parse_table(csv)?;
                    t = crate::model::decode_table(&crate::model::encode_table(&rows));
                    fresh = true;
                } else if let (Some(r), Some(c)) = (p.get("rows").and_then(Json::as_u64), p.get("cols").and_then(Json::as_u64)) {
                    if !(1..=50).contains(&r) || !(1..=20).contains(&c) {
                        return Err("1–50 Zeilen und 1–20 Spalten".into());
                    }
                    t = Some(vec![vec![String::new(); c as usize]; r as usize]);
                    fresh = true;
                }
                if fresh {
                    fmt = Default::default();
                }
                if let Some(f) = str_param(p, "format") {
                    fmt = crate::table::TableFmt::decode(f);
                }
                let cells = t.ok_or("der Punkt hat keine Tabelle (rows/cols, cells oder csv angeben)")?;
                let mut t = crate::table::Table { cells, fmt };
                if p.get("addRow").and_then(Json::as_bool) == Some(true) {
                    t.insert_row(t.rows())?;
                }
                if p.get("addCol").and_then(Json::as_bool) == Some(true) {
                    t.insert_col(t.cols())?;
                }
                if let Some(r) = p.get("deleteRow").and_then(Json::as_u64) {
                    t.delete_row(r as usize)?;
                }
                if let Some(c) = p.get("deleteCol").and_then(Json::as_u64) {
                    t.delete_col(c as usize)?;
                }
                if let Some(set) = p.get("set") {
                    let r = set.get("row").and_then(Json::as_u64).ok_or("set.row fehlt")? as usize;
                    let c = set.get("col").and_then(Json::as_u64).ok_or("set.col fehlt")? as usize;
                    let cell = t.cells.get_mut(r).and_then(|row| row.get_mut(c)).ok_or("Zelle außerhalb der Tabelle")?;
                    *cell = set.get("text").and_then(Json::as_str).unwrap_or("").replace(['\t', '\n', '\r'], " ");
                }
                if t.rows() > 50 || t.cols() > 20 {
                    return Err("höchstens 50 Zeilen und 20 Spalten".into());
                }
                t.store(&mut s.map.nodes[id]);
                Ok(json!({}))
            }),
            // ----- Seiten -----
            cmd!("page.add", "Neue Seite", ["Seite"], None, "{title?: Name, copy?: bool, source?: Index der zu kopierenden Seite (Standard: aktuelle)} – neue Seite hinter der aktuellen, wird gleich gezeigt", always, |s, p| {
                let n = s.map.page_count();
                if n >= 100 {
                    return Err("höchstens 100 Seiten".into());
                }
                let copy = p.get("copy").and_then(Json::as_bool) == Some(true);
                // Wechsel und Kopie gehören in denselben rückgängig machbaren Befehl.
                if copy {
                    if let Some(source) = p.get("source") {
                        let index = source.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("index fehlt")?;
                        s.map.switch_page(index)?;
                    }
                }
                let title = str_param(p, "title").map(str::trim).filter(|t| !t.is_empty()).map(String::from).unwrap_or_else(|| {
                    let titles = s.map.page_titles();
                    let mut i = n + 1;
                    while titles.contains(&format!("Seite {i}")) {
                        i += 1;
                    }
                    format!("Seite {i}")
                });
                let mut m = Map::new(&title);
                m.style = s.map.style.clone();
                if copy {
                    m.root = s.map.root;
                    m.nodes.clone_from(&s.map.nodes);
                    m.arrows.clone_from(&s.map.arrows);
                } else {
                    m.style.layout = LayoutKind::Mindmap;
                }
                let at = s.map.page_index;
                s.map.pages.insert(at, crate::model::Page { title, map: m });
                s.map.switch_page(at + 1)?;
                s.sel = s.map.root;
                Ok(json!({"page": at + 1, "pages": s.map.page_titles()}))
            }),
            // Navigation ändert weder den Dokumentinhalt noch die Wiederholen-Liste.
            cmd!(query "page.switch", "Seite wechseln", ["Seite"], None, "{index?: 0-basiert, title?: Name, delta?: -1|1}", always, |s, p| {
                let titles = s.map.page_titles();
                let j = if let Some(i) = p.get("index").and_then(Json::as_u64) {
                    i as usize
                } else if let Some(t) = str_param(p, "title") {
                    titles.iter().position(|x| x == t).ok_or_else(|| format!("keine Seite „{t}“"))?
                } else if let Some(d) = p.get("delta").and_then(Json::as_i64) {
                    let len = titles.len() as i64;
                    (s.map.page_index + d.rem_euclid(len) as usize) % titles.len()
                } else {
                    return Err("index, title oder delta angeben".into());
                };
                if j != s.map.page_index {
                    s.map.switch_page(j)?;
                    s.sel = s.map.root;
                }
                Ok(json!({"page": j, "title": s.map.title_of_page()}))
            }),
            cmd!("page.rename", "Seite umbenennen", ["Seite"], None, "{title: Name, index?: 0-basiert (Standard: aktuelle)}", always, |s, p| {
                let t = str_param(p, "title").map(str::trim).filter(|t| !t.is_empty()).ok_or("title fehlt")?.to_string();
                let at = s.map.page_index;
                match p.get("index").and_then(Json::as_u64).map(|i| i as usize) {
                    None => s.map.page_title = t,
                    Some(i) if i == at => s.map.page_title = t,
                    Some(i) if i < s.map.page_count() => {
                        let k = if i < at { i } else { i - 1 };
                        s.map.pages[k].title = t;
                    }
                    Some(i) => return Err(format!("Seite {} gibt es nicht", i + 1)),
                }
                Ok(json!({"pages": s.map.page_titles()}))
            }),
            cmd!("page.delete", "Seite löschen", ["Seite"], None, "{index?: 0-basiert (Standard: aktuelle)} – die letzte Seite bleibt", always, |s, p| {
                if s.map.page_count() < 2 {
                    return Err("die einzige Seite kann nicht gelöscht werden".into());
                }
                let at = s.map.page_index;
                let i = p.get("index").and_then(Json::as_u64).map(|i| i as usize).unwrap_or(at);
                if i >= s.map.page_count() {
                    return Err(format!("Seite {} gibt es nicht", i + 1));
                }
                if i == at {
                    // zur Nachbarseite wechseln, dann die alte entfernen
                    let next = if at + 1 < s.map.page_count() { at + 1 } else { at - 1 };
                    s.map.switch_page(next)?;
                    let cur = s.map.page_index;
                    let k = if at < cur { at } else { at - 1 };
                    s.map.pages.remove(k);
                    if at < cur {
                        s.map.page_index -= 1;
                    }
                } else {
                    let k = if i < at { i } else { i - 1 };
                    s.map.pages.remove(k);
                    if i < at {
                        s.map.page_index -= 1;
                    }
                }
                s.sel = s.map.root;
                Ok(json!({"pages": s.map.page_titles()}))
            }),
            cmd!("page.move", "Seite verschieben", ["Seite"], None, "{to: 0-basiert} – aktuelle Seite an eine andere Stelle", always, |s, p| {
                let to = p.get("to").and_then(Json::as_u64).ok_or("to fehlt")? as usize;
                if to >= s.map.page_count() {
                    return Err(format!("Stelle {} gibt es nicht", to + 1));
                }
                s.map.page_index = to;
                Ok(json!({"pages": s.map.page_titles()}))
            }),
            // ----- Brainstorming und Kanban -----
            cmd!("brainstorm.idea", "Idee festhalten", ["Ansicht", "Brainstorming"], None, "{text: string, group?: Name|id (Hauptast; fehlt er, entsteht er; ohne group: Hauptast „Ideen“)}", always, |s, p| {
                let text = str_param(p, "text").map(str::trim).filter(|t| !t.is_empty()).ok_or("text fehlt")?.to_string();
                let group = column_ref(s, p.get("group"), "Ideen")?;
                let id = s.map.add_child(group, &text);
                Ok(json!({"id": id, "group": group, "path": s.path_of(id)}))
            }),
            cmd!("kanban.move", "Karte verschieben", ["Ansicht", "Kanban"], None, "{id|path: Karte, column: Name|id (Hauptast), index?: Platz in der Spalte (0 = oben)}", always, |s, p| {
                let id = s.target(p)?;
                if s.map.depth(id) != 2 {
                    return Err("nur Karten (direkte Unterpunkte der Spalten) lassen sich verschieben".into());
                }
                let index = p.get("index").map(|v| {
                    v.as_u64().and_then(|i| usize::try_from(i).ok()).ok_or("index muss eine nichtnegative ganze Zahl sein")
                }).transpose()?;
                let col = column_ref(s, p.get("column"), "Neu")?;
                if s.map.nodes[id].parent != Some(col) && !s.map.reparent(id, col) {
                    return Err("dorthin kann die Karte nicht".into());
                }
                // Die freie Lage in der Map ist unabhängig von der Reihenfolge auf der Tafel.
                if let Some(i) = index {
                    let kids = &mut s.map.nodes[col].children;
                    kids.retain(|&c| c != id);
                    kids.insert(i.min(kids.len()), id);
                }
                Ok(json!({"path": s.path_of(id)}))
            }),
            cmd!("node.fontStep", "Schrift eine Stufe größer/kleiner", ["Format", "Schrift"], None, "{id|path|find?, delta: 1|-1 (Stufen der Größenliste), points?: bool (um delta Punkt statt Stufen), all?: bool (ganze Map)} – jeder Punkt behält sein Verhältnis zu den anderen", always, |s, p| {
                let delta = p.get("delta").and_then(Json::as_i64).ok_or("`delta` fehlt (1 oder -1)")?;
                let points = p.get("points").and_then(Json::as_bool) == Some(true);
                let ids = if p.get("all").and_then(Json::as_bool) == Some(true) { s.map.preorder() } else { vec![s.target(p)?] };
                let mut changed = 0;
                for id in ids {
                    let base = crate::model::base_font_size(s.map.depth(id));
                    let n = &mut s.map.nodes[id];
                    let cur = base * n.font_scale.unwrap_or(1.0);
                    // um einen Punkt wie Strg+] / Strg+[, sonst zur nächsten Größe der Liste; 6–96 pt
                    let next = if !points {
                        crate::model::font_step(cur, delta)
                    } else {
                        // nie über die Grenzen hinaus und nie in die falsche Richtung
                        let t = cur.round() + delta.clamp(-100, 100) as f32;
                        if delta > 0 { t.min(96.0).max(cur) } else { t.max(6.0).min(cur) }
                    };
                    if (next - cur).abs() > 0.01 {
                        let f = next / base;
                        n.font_scale = ((f - 1.0).abs() > 0.01).then_some(f);
                        changed += 1;
                    }
                }
                Ok(json!({"changed": changed}))
            }),
            cmd!("node.font", "Schrift", ["Format", "Schrift"], None, "{id|path|find?, family?: Schriftname|null (inspect.fonts), size?: 6–96 (Punkte), scale?: 0.4–6 (null = Standard), italic?: bool, bold?: bool, underline?: bool, strike?: bool, align?: left|center|right|null, color?: \"#rrggbb\"|null}", always, |s, p| {
                let id = s.target(p)?;
                let depth = s.map.depth(id);
                let n = &mut s.map.nodes[id];
                if let Some(v) = p.get("size") {
                    let pt = v.as_f64().ok_or("`size` muss eine Zahl sein")? as f32;
                    if !(6.0..=96.0).contains(&pt) {
                        return Err("Schriftgröße von 6 bis 96".into());
                    }
                    let f = pt / crate::model::base_font_size(depth);
                    n.font_scale = ((f - 1.0).abs() > 0.01).then_some(f);
                }
                if let Some(v) = p.get("underline").and_then(Json::as_bool) {
                    n.underline = v;
                }
                if let Some(v) = p.get("strike").and_then(Json::as_bool) {
                    n.strike = v;
                }
                if let Some(v) = p.get("align") {
                    n.align = match v.as_str() {
                        None => None,
                        Some(a @ ("left" | "center" | "right")) => Some(a.to_string()),
                        Some(a) => return Err(format!("unbekannte Ausrichtung „{a}“")),
                    };
                }
                if let Some(v) = p.get("family") {
                    n.font = match v.as_str() {
                        None | Some("") => None,
                        Some(f) => Some(crate::fonts::canonical(f).ok_or_else(|| format!("unbekannte Schrift „{f}“"))?.to_string()),
                    };
                }
                if let Some(v) = p.get("scale") {
                    n.font_scale = v.as_f64().map(|x| (x as f32).clamp(crate::model::FONT_SCALE_MIN, crate::model::FONT_SCALE_MAX)).filter(|x| (x - 1.0).abs() > 0.01);
                }
                if let Some(v) = p.get("italic").and_then(Json::as_bool) {
                    n.italic = v;
                }
                if let Some(v) = p.get("bold").and_then(Json::as_bool) {
                    n.bold = v;
                }
                if p.get("color").is_some() {
                    n.text_color = color_param(p, "color")?;
                }
                Ok(json!({}))
            }),
            cmd!("node.changeCase", "Groß-/Kleinschreibung", ["Start", "Schriftart"], None, "{id|path|find?, mode: sentence|lower|upper|title|toggle} – Satzanfang groß, kleinbuchstaben, GROSSBUCHSTABEN, Ersten Buchstaben groß, gROSS/kLEIN umkehren", always, |s, p| {
                let id = s.target(p)?;
                let mode = p.get("mode").and_then(Json::as_str).ok_or("`mode` fehlt: sentence, lower, upper, title oder toggle")?;
                let t = change_case(&s.map.nodes[id].text, mode).ok_or_else(|| format!("unbekannte Schreibweise „{mode}“"))?;
                s.map.nodes[id].text = t.clone();
                Ok(json!({"text": t}))
            }),
            cmd!("format.clear", "Formatierung löschen", ["Format", "Schrift"], None, "{id|path|find?} – Schrift, Größe, Farbe, Markierung, Hervorhebung und Ausrichtung auf Standard", always, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                n.bold = false;
                n.italic = false;
                n.underline = false;
                n.strike = false;
                n.font = None;
                n.font_scale = None;
                n.text_color = None;
                n.background = None;
                n.align = None;
                Ok(json!({}))
            }),
            cmd!("node.comment", "Kommentar", ["Einfügen", "Kommentar"], None, "{id|path|find?, text: string, author?: string, date?: string}", always, |s, p| {
                let id = s.target(p)?;
                let text = str_param(p, "text").filter(|t| !t.trim().is_empty()).ok_or("`text` fehlt")?;
                let author = str_param(p, "author").unwrap_or("Mindfrei");
                let date = str_param(p, "date").map(String::from).unwrap_or_else(today_string);
                s.map.nodes[id].attributes.push((crate::model::COMMENT.into(), format!("{author} ({date}): {text}")));
                Ok(json!({"comments": s.map.nodes[id].comments().len()}))
            }),
            cmd!("node.commentRemove", "Kommentar löschen", [], None, "{id|path|find?, index: number}", always, |s, p| {
                let id = s.target(p)?;
                let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                let n = &mut s.map.nodes[id];
                let pos: Vec<usize> = n.attributes.iter().enumerate().filter(|(_, (k, _))| k == crate::model::COMMENT).map(|(i, _)| i).collect();
                let at = *pos.get(i).ok_or("kein solcher Kommentar")?;
                n.attributes.remove(at);
                Ok(json!({}))
            }),
            cmd!("node.callout", "Callout", ["Einfügen", "Callout"], None, "{id|path|find?, text?: string|null} – ohne text umschalten", always, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                n.callout = match p.get("text") {
                    Some(Json::String(t)) if !t.trim().is_empty() => Some(t.clone()),
                    Some(_) => None,
                    None => if n.callout.is_some() { None } else { Some("Hinweis".into()) },
                };
                Ok(json!({}))
            }),
            cmd!("format.copyFrom", "Format übertragen", ["Start", "Format"], None, "{id|path|find?: Ziel, from: id, palette?: [\"#rrggbb\"] (automatische Astfarben, Standard: Design der Map), fromAuto?/toAuto?: left|center (Ausrichtung ohne eigene Angabe)} – Schriftart, Größe (in Punkt), Fett, Kursiv, Unterstrichen, Durchgestrichen, Ausrichtung, Text-, Ast- und Markierungsfarbe; Inhalt und Symbole bleiben", always, |s, p| {
                let id = s.target(p)?;
                let from = s.node_ref(p.get("from")).map_err(|e| format!("from: {e}"))?;
                let palette: Vec<String> = match p.get("palette").and_then(Json::as_array) {
                    Some(a) => a.iter().filter_map(|v| v.as_str().and_then(crate::theme::valid_color)).collect(),
                    None => {
                        let all = crate::theme::themes();
                        let name = s.map.style.theme.clone();
                        let t = all.iter().find(|t| name.as_deref() == Some(t.name)).or(all.first());
                        t.map(|t| t.branches.iter().map(|&c| crate::theme::to_hex(c)).collect()).unwrap_or_default()
                    }
                };
                let auto = [str_param(p, "fromAuto"), str_param(p, "toAuto")];
                copy_format(&mut s.map, from, id, &palette, auto);
                Ok(json!({}))
            }),
            cmd!("node.linkTo", "Link zu Punkt", ["Einfügen", "Link"], None, "{id|path|find?: Quelle, target: id|path}", always, |s, p| {
                let id = s.target(p)?;
                let t = s.node_ref(p.get("target")).map_err(|e| format!("target: {e}"))?;
                let uid = s.map.ensure_uid(t);
                s.map.nodes[id].link = Some(format!("#{uid}"));
                Ok(json!({"link": format!("#{uid}")}))
            }),
            // ----- Symbole, Aufgaben, Tags -----
            cmd!("node.icon", "Symbol", ["Einfügen", "Symbol"], None, "{id|path|find?, icon: string} – schaltet um; in Skalen (Priorität, Fortschritt, Pfeile, Ampel, Bewertung …) ersetzt es das bisherige Symbol der Gruppe", always, |s, p| {
                let id = s.target(p)?;
                let icon = str_param(p, "icon").ok_or("`icon` fehlt")?.to_string();
                let n = &mut s.map.nodes[id];
                let group = crate::model::icon_group(&icon);
                if !n.icons.contains(&icon) && group.is_none() {
                    return Err(format!("unbekanntes Symbol „{icon}“ – bekannt: {}", crate::model::icons().collect::<Vec<_>>().join(", ")));
                }
                if n.icons.contains(&icon) {
                    n.icons.retain(|i| i != &icon);
                } else {
                    // Skalen (Priorität, Ampel, Bewertung …): das neue Symbol ersetzt das alte
                    if let Some(g) = group.filter(|g| g.exclusive) {
                        n.icons.retain(|i| !g.icons.iter().any(|(x, _)| x == i));
                    }
                    n.icons.push(icon);
                }
                Ok(json!({"icons": n.icons}))
            }),
            cmd!("node.clearIcons", "Symbole entfernen", [], None, "{id|path|find?}", always, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].icons.clear();
                Ok(json!({}))
            }),
            cmd!("node.task", "Aufgabe", ["Einfügen", "Aufgabe"], None, "{id|path|find?, start?, end?: JJJJ-MM-TT, owner?: string, progress?: 0-100} – leere Werte löschen", always, |s, p| {
                let id = s.target(p)?;
                let n = &mut s.map.nodes[id];
                for (key, attr) in [("start", TASK_START), ("end", TASK_END)] {
                    if let Some(v) = p.get(key) {
                        match v.as_str().map(str::trim).filter(|t| !t.is_empty()) {
                            None => n.set_attr(attr, None),
                            Some(t) => {
                                let d = crate::model::normalize_date(t).ok_or_else(|| format!("`{key}`: kein gültiges Datum „{t}“ (JJJJ-MM-TT oder TT.MM.JJJJ)"))?;
                                n.set_attr(attr, Some(&d));
                            }
                        }
                    }
                }
                if let (Some(a), Some(b)) = (n.attr(TASK_START), n.attr(TASK_END)) {
                    if a > b {
                        return Err("Ende liegt vor dem Start".into());
                    }
                }
                if let Some(v) = p.get("owner") {
                    n.set_attr(TASK_OWNER, v.as_str());
                }
                if let Some(v) = p.get("progress") {
                    let t = match v {
                        Json::Number(x) => Some((x.as_f64().unwrap_or(0.0).round().clamp(0.0, 100.0) as u32).to_string()),
                        Json::String(x) if !x.trim().is_empty() => {
                            let v: f64 = x.trim_end_matches('%').trim().replace(',', ".").parse().map_err(|_| format!("Fortschritt „{x}“ ist keine Zahl"))?;
                            Some((v.round().clamp(0.0, 100.0) as u32).to_string())
                        }
                        _ => None,
                    };
                    n.set_attr(TASK_PROGRESS, t.as_deref());
                }
                Ok(json!({"task": n.attributes}))
            }),
            cmd!("node.tags", "Tags", ["Einfügen", "Tags"], None, "{id|path|find?, tags: string[] | \"a, b\"}", always, |s, p| {
                let id = s.target(p)?;
                let tags = match p.get("tags") {
                    Some(Json::Array(a)) => a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(", "),
                    Some(Json::String(t)) => t.clone(),
                    _ => String::new(),
                };
                s.map.nodes[id].set_attr(TAGS, Some(&tags));
                Ok(json!({"tags": s.map.nodes[id].tags()}))
            }),
            cmd!("node.attribute", "Attribut", [], None, "{id|path|find?, name: string, value?: string}", always, |s, p| {
                let id = s.target(p)?;
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                s.map.nodes[id].set_attr(name, str_param(p, "value"));
                Ok(json!({}))
            }),
            // ----- Gestalten und Ordnen -----
            cmd!("style.set", "Gestaltung", ["Gestalten"], None, "{theme?: Name|null, font?: Schriftname|null, watermark?: Text|null, spacing?: 0.4–3, grid?: bool, background?: \"#rrggbb\"|\"none\"|null, page?: \"A4|…|auto|10|true\", layout?: mindmap|right|left|org|tree|timeline|fishbone, shape?: underline|rounded|rect|capsule|plain, line?: curve|taper|elbow|straight, numbering?: bool, rainbow?: bool, coloredLines?: bool}", always, |s, p| {
                let st = &mut s.map.style;
                if let Some(v) = str_param(p, "layout") {
                    st.layout = LayoutKind::parse(v).ok_or_else(|| format!("unbekanntes Layout „{v}“"))?;
                }
                if let Some(v) = str_param(p, "shape") {
                    st.shape = Shape::parse(v).ok_or_else(|| format!("unbekannte Form „{v}“"))?;
                    // eigene Form bzw. Linie: Farben des Designs bleiben, seine Formen nicht
                    st.design = None;
                }
                if let Some(v) = str_param(p, "line") {
                    st.line = LineStyle::parse(v).ok_or_else(|| format!("unbekannte Linie „{v}“"))?;
                    st.design = None;
                }
                if let Some(v) = p.get("numbering").and_then(Json::as_bool) {
                    st.numbering = v;
                }
                if let Some(v) = p.get("rainbow").and_then(Json::as_bool) {
                    st.rainbow = v;
                }
                if let Some(v) = p.get("coloredLines").and_then(Json::as_bool) {
                    st.colored_lines = v;
                }
                if let Some(v) = p.get("theme") {
                    // anderes Farbthema: Design und Farbschema gelten nicht mehr
                    st.design = None;
                    st.palette = None;
                    st.theme = match v.as_str() {
                        None | Some("") => None,
                        Some(t) => Some(crate::theme::themes().into_iter().find(|x| x.name.eq_ignore_ascii_case(t)).map(|x| x.name.to_string()).ok_or_else(|| format!("unbekanntes Farbthema „{t}“"))?),
                    };
                }
                if let Some(v) = p.get("spacing").and_then(Json::as_f64) {
                    st.spacing = (v as f32).clamp(0.4, 3.0);
                }
                if let Some(v) = p.get("watermark") {
                    st.watermark = v.as_str().map(|t| t.trim().replace([';', '='], " ")).filter(|t| !t.is_empty());
                }
                if let Some(v) = p.get("font") {
                    st.font = match v.as_str() {
                        None | Some("") => None,
                        Some(f) => Some(crate::fonts::canonical(f).ok_or_else(|| format!("unbekannte Schrift „{f}“"))?.to_string()),
                    };
                }
                if let Some(v) = p.get("grid").and_then(Json::as_bool) {
                    st.grid = v;
                }
                if let Some(v) = p.get("background") {
                    st.background = match v.as_str() {
                        Some(c) => Some(crate::theme::valid_color(c).ok_or("Farbe als #rrggbb oder none")?),
                        None => None,
                    };
                }
                if let Some(v) = p.get("page") {
                    st.page = v.as_str().map(String::from);
                }
                Ok(json!({"style": st.encode()}))
            }),
            cmd!("style.paper", "Papierformat", ["Design", "Arbeitsfläche"], None, "{paper?: A4|A3|Letter|…|custom|none (none = unbegrenzt), orientation?: auto|portrait|landscape, width?: mm, height?: mm (bei custom), margin?: mm, fitOne?: bool (auf ein Blatt verkleinern), scale?: Prozent 10–400 (Druckmaßstab, 100 = Originalgröße), header?: [links, Mitte, rechts] mit {titel} {datum} {seite} {seiten} {datei} {maßstab} {format}, titleBlock?: {on?: bool, corner?: br|bl|tr|tl, pages?: all|first|last, fields?: [[Bezeichnung, Inhalt], …] (Inhalt mit Platzhaltern wie bei header; erstes Feld = Titel), reset?: bool (Standardfelder), preset?: standard|compact|technical|project|minimal (Vorlage), set?: {index, label?, value?} (ein Feld ändern), add?: [Bezeichnung, Inhalt] (Feld anhängen, at?: Position), remove?: index, move?: {from, to}}} – Format der Arbeitsfläche, gilt auch für Drucken und PDF", always, |s, p| {
                let mut ps = s.map.style.page.as_deref().map(crate::page::PageSetup::decode).unwrap_or_default();
                if let Some(v) = str_param(p, "paper") {
                    if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("unbegrenzt") {
                        ps.canvas = false;
                    } else if v.eq_ignore_ascii_case("custom") {
                        ps.paper = "custom".into();
                        ps.canvas = true;
                    } else {
                        let paper = crate::page::PAPERS.iter().find(|x| x.id.eq_ignore_ascii_case(v)).ok_or_else(|| format!("unbekanntes Papierformat „{v}“"))?;
                        ps.paper = paper.id.to_string();
                        ps.canvas = true;
                    }
                }
                if let Some(v) = str_param(p, "orientation") {
                    ps.orientation = match v {
                        "auto" => crate::page::Orientation::Auto,
                        "portrait" | "hoch" => crate::page::Orientation::Portrait,
                        "landscape" | "quer" => crate::page::Orientation::Landscape,
                        _ => return Err(format!("unbekannte Ausrichtung „{v}“ (auto, portrait, landscape)")),
                    };
                    ps.canvas = true;
                }
                let num = |k: &str| p.get(k).and_then(Json::as_f64).map(|x| x as f32).filter(|x| x.is_finite());
                if let Some(w) = num("width") {
                    ps.custom.0 = w.clamp(20.0, 5000.0);
                }
                if let Some(h) = num("height") {
                    ps.custom.1 = h.clamp(20.0, 5000.0);
                }
                if let Some(m) = num("margin") {
                    ps.margin_mm = m.clamp(0.0, 40.0);
                }
                if let Some(f) = p.get("fitOne").and_then(Json::as_bool) {
                    ps.fit_one = f;
                }
                if let Some(z) = num("scale") {
                    ps.scale_pct = z.clamp(10.0, 400.0);
                    ps.fit_one = false;
                }
                if let Some(h) = p.get("header").and_then(Json::as_array) {
                    for (i, v) in h.iter().take(3).enumerate() {
                        ps.header[i] = v.as_str().unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect();
                    }
                }
                // Maßstab und Schriftkopf gelten fürs Blatt: dann auch das Blatt zeigen
                if num("scale").is_some() || p.get("fitOne").is_some() || (p.get("header").is_some() && ps.has_header()) {
                    ps.canvas = true;
                }
                if let Some(tb) = p.get("titleBlock") {
                    let t = &mut ps.title_block;
                    let clean = |v: Option<&Json>| v.and_then(Json::as_str).unwrap_or_default().chars().filter(|c| !c.is_control()).take(200).collect::<String>();
                    if let Some(f) = tb.get("fields").and_then(Json::as_array) {
                        t.fields = f.iter().take(crate::page::TITLE_BLOCK_MAX).map(|row| (clean(row.get(0)), clean(row.get(1)))).collect();
                    }
                    if tb.get("reset").and_then(Json::as_bool) == Some(true) {
                        t.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                    }
                    if let Some(id) = tb.get("preset").and_then(Json::as_str) {
                        let pr = crate::page::TbPreset::find(id).ok_or_else(|| format!("unbekannte Vorlage „{id}“ ({})", crate::page::TITLE_BLOCK_PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", ")))?;
                        // schon eingetragene Inhalte gleicher Felder bleiben erhalten
                        let old = std::mem::take(&mut t.fields);
                        t.fields = pr
                            .fields_owned()
                            .into_iter()
                            .map(|(l, v)| match old.iter().find(|(ol, ov)| *ol == l && !ov.is_empty()) {
                                Some((_, ov)) => (l, ov.clone()),
                                None => (l, v),
                            })
                            .collect();
                        t.on = true;
                        ps.canvas = true;
                    }
                    let index = |v: &Json, n: usize| -> std::result::Result<usize, String> {
                        let i = v.as_u64().ok_or("Feldnummer fehlt")? as usize;
                        if i < n {
                            Ok(i)
                        } else {
                            Err(format!("Feld {i} gibt es nicht (0–{})", n.saturating_sub(1)))
                        }
                    };
                    if let Some(set) = tb.get("set") {
                        let i = index(set.get("index").unwrap_or(&Json::Null), t.fields.len())?;
                        if set.get("label").is_some() {
                            t.fields[i].0 = clean(set.get("label"));
                        }
                        if set.get("value").is_some() {
                            t.fields[i].1 = clean(set.get("value"));
                        }
                    }
                    if let Some(i) = tb.get("remove") {
                        let i = index(i, t.fields.len())?;
                        t.fields.remove(i);
                    }
                    if let Some(m) = tb.get("move") {
                        let n = t.fields.len();
                        let from = index(m.get("from").unwrap_or(&Json::Null), n)?;
                        let to = index(m.get("to").unwrap_or(&Json::Null), n)?;
                        let f = t.fields.remove(from);
                        t.fields.insert(to, f);
                    }
                    if let Some(a) = tb.get("add") {
                        if t.fields.len() >= crate::page::TITLE_BLOCK_MAX {
                            return Err(format!("höchstens {} Felder", crate::page::TITLE_BLOCK_MAX));
                        }
                        let (l, v) = if a.is_array() { (clean(a.get(0)), clean(a.get(1))) } else { ("Feld".to_string(), String::new()) };
                        let at = tb.get("at").and_then(Json::as_u64).map_or(t.fields.len(), |i| (i as usize).min(t.fields.len()));
                        t.fields.insert(at, (l, v));
                        t.on = true;
                        ps.canvas = true;
                    }
                    if let Some(on) = tb.get("on").and_then(Json::as_bool) {
                        t.on = on;
                        // ein Schriftkopf braucht ein Blatt
                        ps.canvas |= on;
                        if on && t.fields.is_empty() {
                            t.fields = crate::page::TITLE_BLOCK_DEFAULT.iter().map(|(l, v)| (l.to_string(), v.to_string())).collect();
                        }
                    }
                    if let Some(c) = tb.get("corner").and_then(Json::as_str) {
                        t.corner = crate::page::Corner::parse(c).ok_or_else(|| format!("unbekannte Ecke „{c}“ (br, bl, tr, tl)"))?;
                    }
                    if let Some(c) = tb.get("pages").and_then(Json::as_str) {
                        t.pages = crate::page::TbPages::parse(c).ok_or_else(|| format!("unbekannte Auswahl „{c}“ (all, first, last)"))?;
                    }
                }
                s.map.style.page = Some(ps.encode());
                Ok(json!({"page": ps.encode(), "canvas": ps.canvas, "label": ps.label()}))
            }),
            cmd!("style.design", "Design", ["Design", "Design"], None, "{name: Designname oder Nummer (inspect.designs)} – Designvorlage wie in EdrawMind: Form, Füllung, Rand, Textfarbe und Linie je Ebene samt Farbschema", always, |s, p| {
                let name = str_param(p, "name").ok_or("`name` fehlt")?;
                let d = crate::edraw::design_named(name).ok_or_else(|| format!("unbekanntes Design „{name}“"))?;
                let st = &mut s.map.style;
                st.design = Some(d.id);
                st.palette = None;
                st.theme = Some(d.name.to_string());
                st.shape = d.shape();
                st.line = d.line();
                st.rainbow = d.rainbow;
                st.colored_lines = true;
                st.font = None;
                st.background = None;
                st.hand_drawn = d.hand_drawn();
                st.texture = d.paper.then(|| "paper".to_string());
                Ok(json!({"style": st.encode()}))
            }),
            cmd!("style.palette", "Farben", ["Design", "Design"], None, "{name: Farbschema (Name oder Nummer, inspect.palettes) | null = das des Designs} – nur die Farben wechseln, Formen und Linien bleiben", always, |s, p| {
                let st = &mut s.map.style;
                st.palette = match p.get("name") {
                    None | Some(Json::Null) => None,
                    Some(v) => {
                        let name = v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string());
                        Some(crate::edraw::palette_named(&name).ok_or_else(|| format!("unbekanntes Farbschema „{name}“"))?.id)
                    }
                };
                Ok(json!({"style": st.encode()}))
            }),
            cmd!("node.sortChildren", "Sortieren A–Z", ["Start", "Anordnen"], None, "{id|path|find?}", always, |s, p| {
                let id = s.target(p)?;
                s.map.sort_children(id);
                Ok(json!({}))
            }),
            cmd!("layout.direction", "Äste ausrichten", ["Gestalten", "Anordnung"], None, "{dir: both|right|left|vertical|down|up} – Äste links/rechts bzw. oben/unten ausrichten", always, |s, p| {
                let v = str_param(p, "dir").ok_or("`dir` fehlt")?;
                let dir = Direction::parse(v).ok_or_else(|| format!("unbekannte Ausrichtung „{v}“ (both, right, left, vertical, down, up)"))?;
                s.map.style.layout = s.map.style.layout.with_direction(dir);
                Ok(json!({"layout": s.map.style.layout.id(), "dir": dir.id()}))
            }),
            cmd!("layout.balance", "Ausgleichen", ["Gestalten", "Anordnung"], None, "{} – Hauptäste gleichmäßig links/rechts", always, |s, _| {
                s.map.balance();
                Ok(json!({}))
            }),
            cmd!("view.showLevel", "Ebenen zeigen", ["Ansicht", "Gliederung"], None, "{level: 1..} – tiefere Ebenen einklappen", always, |s, p| {
                let level = p.get("level").and_then(Json::as_u64).unwrap_or(1) as usize;
                for id in s.map.preorder() {
                    let d = s.map.depth(id);
                    if !s.map.nodes[id].children.is_empty() && id != s.map.root {
                        s.map.nodes[id].folded = d >= level;
                    }
                }
                Ok(json!({}))
            }),
            cmd!("edit.replace", "Ersetzen", ["Start", "Suchen"], Some("Cmd+H"), "{find: string, replace: string, all?: bool, matchCase?: bool, notes?: bool}", always, |s, p| {
                let find = str_param(p, "find").filter(|f| !f.is_empty()).ok_or("`find` fehlt")?.to_string();
                let rep = str_param(p, "replace").unwrap_or("").to_string();
                let all = p.get("all").and_then(Json::as_bool).unwrap_or(true);
                let case = p.get("matchCase").and_then(Json::as_bool).unwrap_or(false);
                let notes = p.get("notes").and_then(Json::as_bool).unwrap_or(false);
                let replace_in = |t: &str| replace_counted(t, &find, &rep, all, case);
                let mut count = 0;
                let ids = if all { s.map.preorder() } else { vec![s.sel] };
                for id in ids {
                    if let Some((t, n)) = replace_in(&s.map.nodes[id].text) {
                        s.map.nodes[id].text = t;
                        count += n;
                    }
                    if notes {
                        if let Some((t, n)) = replace_in(&s.map.nodes[id].note) {
                            s.map.nodes[id].note = t;
                            count += n;
                        }
                    }
                }
                if count == 0 {
                    return Err("nichts gefunden".into());
                }
                Ok(json!({"replaced": count}))
            }),
            CommandSpec {
                id: "file.import",
                label: "Importieren",
                menu: &["Datei"],
                shortcut: None,
                params: "{path: string} – .mm, .emmx, .xmind, .mmap, .itmz, .smmx, .mindnode, .mup, .opml, .md, .txt",
                enabled: always,
                run: |s, p| {
                    let path = str_param(p, "path").ok_or("`path` fehlt")?;
                    let map = crate::import::import_file(std::path::Path::new(path))?;
                    let is_mm = path.to_lowercase().ends_with(".mm");
                    *s = Session::new(map);
                    if is_mm {
                        s.path = Some(path.into());
                    }
                    Ok(json!({"nodes": s.map.count()}))
                },
                undoable: false,
            },
            // ----- Abfragen -----
            cmd!(query "inspect.map", "Map lesen", [], None, "{id|path?: Teilbaum}", always, |s, p| {
                let id = if p.get("id").is_some() || p.get("path").is_some() { s.target(p)? } else { s.map.root };
                Ok(s.node_json(id, true))
            }),
            cmd!(query "inspect.node", "Punkt lesen", [], None, "{id|path|find?}", always, |s, p| {
                let id = s.target(p)?;
                Ok(s.node_json(id, false))
            }),
            cmd!(query "inspect.find", "Suchen", ["Start", "Suchen"], Some("Cmd+F"), "{query: string}", always, |s, p| {
                let q = str_param(p, "query").unwrap_or("");
                let hits: Vec<Json> = s.map.find(q).into_iter().map(|i| s.node_json(i, false)).collect();
                Ok(json!({"hits": hits}))
            }),
            cmd!(query "inspect.designs", "Designs", [], None, "{} – alle Designvorlagen", always, |_, _| {
                Ok(json!(crate::theme::designs().iter().map(|d| json!({"name": d.name, "group": d.group, "id": d.edraw, "palette": crate::edraw::design(d.edraw).and_then(|e| crate::edraw::palette(e.palette)).map(|p| p.name), "rainbow": d.rainbow})).collect::<Vec<_>>()))
            }),
            cmd!(query "inspect.palettes", "Farbschemata", [], None, "{} – alle Farbschemata (für style.palette)", always, |_, _| {
                Ok(json!(crate::edraw::palettes().iter().map(|p| json!({"name": p.name, "id": p.id, "colors": p.acc.iter().map(|c| format!("#{c:06x}")).collect::<Vec<_>>()})).collect::<Vec<_>>()))
            }),
            cmd!(query "inspect.cliparts", "Cliparts", [], None, "{} – alle eingebauten Cliparts (für node.clipart)", always, |_, _| {
                Ok(json!(crate::media::CLIPARTS.iter().map(|(k, l)| json!({"name": k, "label": l})).collect::<Vec<_>>()))
            }),
            cmd!(query "inspect.layouts", "Anordnungen", [], None, "{} – alle Anordnungen (für style.set layout)", always, |_, _| {
                Ok(json!(LayoutKind::ALL.iter().map(|k| json!({"id": k.id(), "label": k.label()})).collect::<Vec<_>>()))
            }),
            cmd!(query "inspect.pages", "Seiten", [], None, "{} – alle Seiten der Datei", always, |s, _| {
                Ok(json!({"current": s.map.page_index, "pages": s.map.page_titles()}))
            }),
            cmd!(query "inspect.fonts", "Schriften", [], None, "{} – alle mitgelieferten Schriftarten", always, |_, _| {
                Ok(json!(crate::fonts::FONTS.iter().map(|f| json!({"name": f.0, "group": f.1})).collect::<Vec<_>>()))
            }),
            cmd!(query "inspect.stats", "Informationen", ["Datei"], None, "{}", always, |s, _| {
                let ids = s.map.preorder();
                Ok(json!({
                    "title": s.map.nodes[s.map.root].text,
                    "path": s.path.as_ref().map(|p| p.display().to_string()),
                    "dirty": s.dirty,
                    "nodes": ids.len(),
                    "mainBranches": s.map.nodes[s.map.root].children.len(),
                    "maxDepth": ids.iter().map(|&i| s.map.depth(i)).max().unwrap_or(0),
                    "notes": ids.iter().filter(|&&i| !s.map.nodes[i].note.is_empty()).count(),
                    "links": ids.iter().filter(|&&i| s.map.nodes[i].link.is_some()).count(),
                }))
            }),
            cmd!(query "inspect.commands", "Befehle auflisten", [], None, "{}", always, |s, _| {
                Ok(serde_json::to_value(s.commands()).unwrap_or(Json::Null))
            }),
                ]
        .into_iter()
        .chain(crate::more::specs())
        .chain(crate::look::specs())
        .chain(crate::content::specs())
        .chain(crate::table::specs())
        .chain(crate::slides::specs())
        .chain(crate::spell::specs())
        .chain(crate::imaging::specs())
        .collect()
    })
}

/// Ersetzt `find` durch `rep` – ohne Groß-/Kleinschreibung über eine Zeichen-Zuordnung,
/// damit Zeichen, die sich beim Kleinschreiben in der Länge ändern (İ, ẞ, K), nichts zerschneiden.
/// Groß-/Kleinschreibung wie in Textverarbeitungen: Satzanfang groß, klein, GROSS, Wortanfänge groß, umkehren.
pub fn change_case(t: &str, mode: &str) -> Option<String> {
    Some(match mode {
        "lower" => t.to_lowercase(),
        "upper" => t.to_uppercase(),
        "toggle" => t.chars().flat_map(|c| if c.is_lowercase() { c.to_uppercase().collect::<Vec<_>>() } else { c.to_lowercase().collect() }).collect(),
        "title" | "sentence" => {
            let mut out = String::with_capacity(t.len());
            let mut start = true;
            for c in t.chars() {
                if start && c.is_alphabetic() {
                    out.extend(c.to_uppercase());
                    start = false;
                } else {
                    if c.is_alphabetic() {
                        out.extend(c.to_lowercase());
                    } else {
                        out.push(c);
                    }
                    if mode == "title" && c.is_whitespace() || matches!(c, '.' | '!' | '?' | '\n') {
                        start = true;
                    }
                }
            }
            out
        }
        _ => return None,
    })
}

pub fn replace_text(t: &str, find: &str, rep: &str, all: bool, case: bool) -> Option<String> {
    replace_counted(t, find, rep, all, case).map(|(text, _)| text)
}

fn replace_counted(t: &str, find: &str, rep: &str, all: bool, case: bool) -> Option<(String, usize)> {
    if find.is_empty() {
        return None;
    }
    if case {
        let n = t.matches(find).take(if all { usize::MAX } else { 1 }).count();
        return (n != 0).then(|| (t.replacen(find, rep, n), n));
    }
    let fl: String = find.chars().flat_map(char::to_lowercase).collect();
    let mut low = String::new();
    let mut back: Vec<usize> = Vec::new();
    for (i, c) in t.char_indices() {
        for lc in c.to_lowercase() {
            for _ in 0..lc.len_utf8() {
                back.push(i);
            }
            low.push(lc);
        }
    }
    let mut out = String::new();
    let mut pos = 0usize; // Byte im Original
    let mut search = 0usize; // Byte in `low`
    let mut count = 0;
    while let Some(rel) = low[search..].find(&fl) {
        let j = search + rel;
        let start = back[j];
        let last = back[j + fl.len() - 1];
        let end = last + t[last..].chars().next().map_or(0, char::len_utf8);
        if start < pos {
            search = j + fl.len();
            continue;
        }
        out.push_str(&t[pos..start]);
        out.push_str(rep);
        pos = end;
        count += 1;
        search = j + fl.len();
        while search < low.len() && !low.is_char_boundary(search) {
            search += 1;
        }
        if !all {
            break;
        }
    }
    if count == 0 {
        return None;
    }
    out.push_str(&t[pos..]);
    Some((out, count))
}

/// Heutiges Datum als TT.MM.JJJJ.
pub fn today_string() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
        let z = days + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        format!("{d:02}.{m:02}.{y}")
    }
    #[cfg(target_arch = "wasm32")]
    {
        String::new()
    }
}

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    command_specs().iter().find(|c| c.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_case_modes() {
        assert_eq!(change_case("hallo WELT. noch was", "sentence").as_deref(), Some("Hallo welt. Noch was"));
        assert_eq!(change_case("hallo welt", "title").as_deref(), Some("Hallo Welt"));
        assert_eq!(change_case("Straße", "upper").as_deref(), Some("STRASSE"));
        assert_eq!(change_case("AbC", "toggle").as_deref(), Some("aBc"));
        assert_eq!(change_case("ÄÖÜ", "lower").as_deref(), Some("äöü"));
        assert!(change_case("x", "quer").is_none());
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "neues thema"})).unwrap();
        let id = s.sel;
        s.execute("node.changeCase", json!({"id": id, "mode": "upper"})).unwrap();
        assert_eq!(s.map.nodes[id].text, "NEUES THEMA");
        assert!(s.execute("node.changeCase", json!({"id": id, "mode": "quer"})).is_err());
    }

    #[test]
    fn commands_build_and_undo() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addSibling", json!({"text": "B"})).unwrap();
        s.execute("node.addChild", json!({"text": "B1"})).unwrap();
        assert_eq!(s.map.count(), 4);
        assert_eq!(s.map.nodes[s.resolve_path("1/0").unwrap()].text, "B1");
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.map.count(), 3);
        s.execute("edit.redo", json!({})).unwrap();
        assert_eq!(s.map.count(), 4);
        assert!(s.execute("node.delete", json!({"path": ""})).is_err());
        assert_eq!(s.map.count(), 4, "fehlgeschlagener Befehl ändert nichts");
    }

    #[test]
    fn format_painter_copies_the_look() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"text": "A1"})).unwrap();
        let a = s.resolve_path("0").unwrap();
        let a1 = s.resolve_path("0/0").unwrap();
        s.sel = s.map.root;
        s.execute("node.addChild", json!({"text": "B"})).unwrap();
        s.execute("node.addChild", json!({"text": "B1"})).unwrap();
        let b = s.resolve_path("1").unwrap();
        let b1 = s.resolve_path("1/0").unwrap();
        s.execute("format.branchColor", json!({"id": a, "color": "#c00000"})).unwrap();
        s.execute("node.font", json!({"id": a, "family": "Lato", "size": 20, "underline": true, "strike": true, "align": "right", "color": "#112233"})).unwrap();
        s.execute("format.marker", json!({"id": a, "color": "#ffee00"})).unwrap();
        let icon = crate::model::icons().next().unwrap_or_default().to_string();
        s.execute("node.icon", json!({"id": b1, "icon": icon})).unwrap();
        s.execute("node.icon", json!({"id": a, "icon": crate::model::icons().nth(5).unwrap_or_default()})).unwrap();
        let icons_before = s.map.nodes[b1].icons.clone();
        assert!(!icons_before.is_empty());
        // Hauptast (16 pt) auf Unterpunkt (14 pt): Größe in Punkt, alles Weitere gleich
        s.execute("format.copyFrom", json!({"id": b1, "from": a})).unwrap();
        let (src, n) = (&s.map.nodes[a], &s.map.nodes[b1]);
        assert_eq!(n.font.as_deref(), Some("Lato"));
        let pt = |d: usize, sc: Option<f32>| crate::model::base_font_size(d) * sc.unwrap_or(1.0);
        assert!((pt(2, n.font_scale) - pt(1, src.font_scale)).abs() < 0.01, "gleiche Größe in Punkt");
        assert!(n.underline && n.strike);
        assert_eq!(n.align.as_deref(), Some("right"));
        assert_eq!(n.text_color.as_deref(), Some("#112233"));
        assert_eq!(n.background.as_deref(), Some("#ffee00"));
        assert_eq!(n.color.as_deref(), Some("#c00000"), "Astfarbe wie an der Quelle sichtbar");
        assert_eq!(n.icons, icons_before, "Symbole sind Inhalt und bleiben");
        // Unterpunkt ohne eigene Farbe zeigt die Farbe seines Hauptasts – die kommt mit
        s.execute("format.copyFrom", json!({"id": b, "from": a1})).unwrap();
        assert_eq!(s.map.nodes[b].color.as_deref(), Some("#c00000"));
        assert!((pt(1, s.map.nodes[b].font_scale) - 14.0).abs() < 0.01, "14 pt wie die Quelle");
        s.execute("format.copyFrom", json!({"id": b, "from": a1})).unwrap();
        s.execute("format.copyFrom", json!({"id": b1, "from": a1})).unwrap();
        assert_eq!(s.map.nodes[b1].font_scale, None, "gleiche Ebene, Standardgröße bleibt Standard");
        // innerhalb desselben Asts keine überflüssige eigene Farbe
        s.execute("format.copyFrom", json!({"id": a1, "from": b1})).unwrap();
        assert_eq!(s.map.nodes[a1].color, None);
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.map.nodes[a1].font, None);
        // automatische Farbe (Farbreihe des Designs) kommt so mit, wie sie zu sehen ist
        s.sel = s.map.root;
        s.execute("node.addChild", json!({"text": "C"})).unwrap();
        let c = s.resolve_path("2").unwrap();
        let pal = json!(["#000001", "#000002", "#000003"]);
        s.execute("format.copyFrom", json!({"id": b1, "from": c, "palette": pal, "fromAuto": "center", "toAuto": "left"})).unwrap();
        assert_eq!(s.map.nodes[b1].color.as_deref(), Some("#000003"));
        assert_eq!(s.map.nodes[b1].align.as_deref(), Some("center"), "Hauptthema ist von sich aus mittig");
        s.execute("format.copyFrom", json!({"id": b1, "from": c, "palette": pal, "fromAuto": "center", "toAuto": "center"})).unwrap();
        assert_eq!(s.map.nodes[b1].align, None, "Ziel wäre ohnehin mittig");
        // ohne Angabe der automatischen Ausrichtung bleibt eine feste Angabe fest
        s.execute("node.font", json!({"id": c, "align": "left"})).unwrap();
        s.execute("format.copyFrom", json!({"id": b1, "from": c})).unwrap();
        assert_eq!(s.map.nodes[b1].align.as_deref(), Some("left"));
        // sehr kleine Schrift auf das zentrale Thema: bleibt 6 pt, auch nach dem Speichern
        s.execute("node.font", json!({"id": b1, "size": 6})).unwrap();
        s.execute("format.copyFrom", json!({"id": s.map.root, "from": b1})).unwrap();
        let sc = s.map.nodes[s.map.root].font_scale.unwrap_or(1.0);
        assert!((crate::model::FONT_SCALE_MIN..=crate::model::FONT_SCALE_MAX).contains(&sc) && (sc * 22.0 - 6.0).abs() < 0.01, "6 pt wie die Quelle");
        // Hauptast zurück auf seine eigene automatische Farbe: keine feste Farbe nötig
        s.execute("format.branchColor", json!({"id": b, "color": null})).unwrap();
        s.execute("node.addChild", json!({"id": b, "text": "B2"})).unwrap();
        let b2 = s.resolve_path("1/1").unwrap();
        s.execute("format.copyFrom", json!({"id": b1, "from": b2, "palette": pal})).unwrap();
        assert_eq!(s.map.nodes[b1].color, None);
    }

    #[test]
    fn bends_reset_when_the_line_changes_place() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"text": "A1"})).unwrap();
        s.execute("node.addSibling", json!({"text": "A2"})).unwrap();
        let a = s.resolve_path("0").unwrap();
        let a1 = s.resolve_path("0/0").unwrap();
        let a2 = s.resolve_path("0/1").unwrap();
        let bend = json!([[40, -30], [-20, 10]]);
        for id in [a, a1, a2] {
            s.execute("node.bend", json!({"id": id, "bend": bend})).unwrap();
        }
        // Farbe ändern: Biegung bleibt
        s.execute("node.set", json!({"id": a1, "color": "#ff0000"})).unwrap();
        assert!(s.map.nodes[a1].bend.is_some());
        // eine Ebene tiefer: nur die Linie des umgehängten Punkts wird wieder automatisch
        s.execute("node.indent", json!({"id": a2})).unwrap();
        assert!(s.map.nodes[a2].bend.is_none() && s.map.nodes[a1].bend.is_some() && s.map.nodes[a].bend.is_some());
        // Hauptast wechselt die Seite: alle Linien seines Asts
        let other = if s.map.nodes[a].side == Side::Left { "right" } else { "left" };
        s.execute("node.set", json!({"id": a, "side": other})).unwrap();
        assert!(s.map.nodes[a].bend.is_none() && s.map.nodes[a1].bend.is_none());
        // Rückgängig bringt die Biegungen zurück
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.map.nodes[a1].bend.is_some());
        // andere Anordnung: alle Äste wieder automatisch
        s.execute("layout.direction", json!({"dir": "down"})).unwrap();
        assert!(s.map.nodes.iter().all(|n| n.bend.is_none()));
    }

    #[test]
    fn indent_and_outdent() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"text": "A1"})).unwrap();
        s.execute("node.addSibling", json!({"text": "A2"})).unwrap();
        s.execute("node.addSibling", json!({"text": "A3"})).unwrap();
        let a2 = s.resolve_path("0/1").unwrap();
        // eine Ebene tiefer: wird letzter Unterpunkt von A1
        s.execute("node.indent", json!({"id": a2})).unwrap();
        assert_eq!(s.path_of(a2), "0/0/0");
        assert!(s.execute("node.indent", json!({"path": "0/0"})).is_err(), "erster Punkt hat keinen Nachbarn davor");
        // eine Ebene höher: direkt hinter den bisherigen Elternpunkt
        s.execute("node.outdent", json!({"id": a2})).unwrap();
        assert_eq!(s.path_of(a2), "0/1");
        assert_eq!(s.map.nodes[s.resolve_path("0/2").unwrap()].text, "A3");
        assert!(s.execute("node.outdent", json!({"path": "0"})).is_err(), "Hauptast bleibt am zentralen Thema");
        s.execute("node.outdent", json!({"id": a2})).unwrap();
        assert_eq!(s.path_of(a2), "1", "wird Hauptast direkt hinter A");
        assert_eq!(s.map.nodes[a2].side, s.map.nodes[s.resolve_path("0").unwrap()].side);
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.path_of(a2), "0/1");
    }

    #[test]
    fn no_color_option() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"text": "A1"})).unwrap();
        // Füllung „Keine Farbe“ geht auf jeder Ebene, auch am zentralen Thema
        for path in ["", "0", "0/0"] {
            s.execute("format.marker", json!({"path": path, "color": "none"})).unwrap();
            assert_eq!(s.map.nodes[s.resolve_path(path).unwrap()].background.as_deref(), Some("none"));
        }
        s.execute("format.branchColor", json!({"path": "0/0", "color": "NONE"})).unwrap();
        let a = s.resolve_path("0").unwrap();
        assert_eq!(s.map.nodes[a].color.as_deref(), Some("none"));
        s.execute("style.set", json!({"background": "none"})).unwrap();
        assert_eq!(s.map.style.background.as_deref(), Some("none"));
        assert!(s.execute("format.marker", json!({"path": "0", "color": "blau"})).is_err());
        assert!(s.execute("style.set", json!({"background": "blau"})).is_err());
        // Speichern und wieder öffnen; Freeplane-Farben bleiben gültig
        let text = mm::write(&s.map);
        assert!(!text.contains("BACKGROUND_COLOR=\"none\"") && !text.contains("COLOR=\"none\""));
        let back = mm::parse(&text).unwrap();
        assert_eq!(back.style.background.as_deref(), Some("none"));
        assert_eq!(back.nodes[back.root].background.as_deref(), Some("none"));
        let ba = back.nodes[back.root].children[0];
        assert_eq!(back.nodes[ba].color.as_deref(), Some("none"));
        assert_eq!(back.nodes[back.nodes[ba].children[0]].background.as_deref(), Some("none"));
        // zurück auf automatisch
        s.execute("format.marker", json!({"path": "0", "color": null})).unwrap();
        assert!(s.map.nodes[a].background.is_none());
    }

    #[test]
    fn copy_paste_and_duplicate() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"text": "A1"})).unwrap();
        s.execute("edit.copy", json!({"path": "0"})).unwrap();
        s.execute("edit.paste", json!({"path": ""})).unwrap();
        assert_eq!(s.map.count(), 5);
        s.execute("edit.duplicate", json!({"path": "0"})).unwrap();
        assert_eq!(s.map.count(), 7);
        assert_eq!(s.map.nodes[s.resolve_path("1").unwrap()].text, "A");
    }

    /// Map: Mitte → A (A1, A2), B. Beziehungen A1→A2 (innen), A1→B und B→A (nach draußen),
    /// Link von B auf A1, Link von A2 auf A1.
    fn linked_session() -> (Session, [NodeId; 4]) {
        let mut s = Session::default();
        let a = s.map.add_child(s.map.root, "A");
        let a1 = s.map.add_child(a, "A1");
        let a2 = s.map.add_child(a, "A2");
        let b = s.map.add_child(s.map.root, "B");
        let arrow = |from, to, label: &str| Arrow { from, to, label: label.into(), color: Some("#ff0000".into()), bend: Some([(1.0, 2.0), (3.0, 4.0)]), look: None };
        s.map.arrows = vec![arrow(a1, a2, "innen"), arrow(a1, b, "raus"), arrow(b, a, "rein")];
        s.execute("node.linkTo", json!({"id": b, "target": a1})).unwrap();
        s.execute("node.linkTo", json!({"id": a2, "target": a1})).unwrap();
        (s, [a, a1, a2, b])
    }

    fn find(s: &Session, text: &str) -> Vec<NodeId> {
        s.map.preorder().into_iter().filter(|&i| s.map.nodes[i].text == text).collect()
    }

    fn arrows_by_text(s: &Session) -> Vec<(String, String, String)> {
        let mut v: Vec<_> = s.map.arrows.iter().map(|a| (s.map.nodes[a.from].text.clone(), s.map.nodes[a.to].text.clone(), a.label.clone())).collect();
        v.sort();
        v
    }

    fn link_target(s: &Session, id: NodeId) -> Option<NodeId> {
        let l = s.map.nodes[id].link.clone()?;
        s.map.nodes.iter().position(|n| n.alive && Some(n.uid.as_str()) == l.strip_prefix('#'))
    }

    #[test]
    fn cut_paste_keeps_relations_and_links() {
        let (mut s, [a, _, _, b]) = linked_session();
        let before = arrows_by_text(&s);
        s.execute("edit.cut", json!({"id": a})).unwrap();
        // Ausgeschnitten: alle drei Beziehungen hängen am Teilbaum und sind weg
        assert!(s.map.arrows.is_empty());
        assert!(link_target(&s, b).is_none());
        s.execute("edit.paste", json!({"id": b})).unwrap();
        assert_eq!(arrows_by_text(&s), before);
        // Biegung, Farbe und Beschriftung bleiben
        assert!(s.map.arrows.iter().all(|x| x.color.as_deref() == Some("#ff0000") && x.bend == Some([(1.0, 2.0), (3.0, 4.0)])));
        let a1 = find(&s, "A1");
        assert_eq!(a1.len(), 1);
        // Link von draußen (B) und von drinnen (A2) zeigen auf das verschobene A1
        assert_eq!(link_target(&s, b), Some(a1[0]));
        assert_eq!(link_target(&s, find(&s, "A2")[0]), Some(a1[0]));
        // neues A hängt unter B
        assert_eq!(s.map.nodes[find(&s, "A")[0]].parent, Some(b));
        // Rückgängig und wieder einfügen: noch einmal ein Verschieben
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.map.arrows.is_empty());
        s.execute("edit.paste", json!({"path": ""})).unwrap();
        assert_eq!(arrows_by_text(&s), before);
        assert_eq!(link_target(&s, b), Some(find(&s, "A1")[0]));
    }

    #[test]
    fn second_paste_after_cut_is_a_copy() {
        let (mut s, [a, _, _, b]) = linked_session();
        s.execute("edit.cut", json!({"id": a})).unwrap();
        s.execute("edit.paste", json!({"path": ""})).unwrap();
        s.execute("edit.paste", json!({"path": ""})).unwrap();
        let a1 = find(&s, "A1");
        let a2 = find(&s, "A2");
        assert_eq!((a1.len(), a2.len()), (2, 2));
        // die Kopie hat eigene Kennungen
        assert_ne!(s.map.nodes[a1[0]].uid, s.map.nodes[a1[1]].uid);
        // B zeigt weiter auf das verschobene Original
        assert_eq!(link_target(&s, b), Some(a1[0]));
        // die Kopie nimmt nur die innere Beziehung mit; ihr Link zeigt auf die eigene Kopie
        let inner = s.map.arrows.iter().filter(|x| x.label == "innen").count();
        assert_eq!((inner, s.map.arrows.len()), (2, 4));
        assert_eq!(link_target(&s, a2[1]), Some(a1[1]));
        assert_eq!(link_target(&s, a2[0]), Some(a1[0]));
    }

    #[test]
    fn copy_and_duplicate_keep_inner_relations() {
        let (mut s, [a, a1, a2, b]) = linked_session();
        s.execute("edit.copy", json!({"id": a})).unwrap();
        s.execute("edit.paste", json!({"id": b})).unwrap();
        let copies = find(&s, "A1");
        assert_eq!(copies.len(), 2);
        let (c1, c2) = (copies[1], find(&s, "A2")[1]);
        assert!(s.map.arrows.iter().any(|x| x.from == c1 && x.to == c2 && x.label == "innen"));
        // Original bleibt unverändert verlinkt, die Kopie zeigt auf sich selbst
        assert_eq!(link_target(&s, b), Some(a1));
        assert_eq!(link_target(&s, a2), Some(a1));
        assert_eq!(link_target(&s, c2), Some(c1));
        // Beziehungen nach draußen werden beim Kopieren nicht verdoppelt
        assert_eq!(s.map.arrows.len(), 4);
        s.execute("edit.duplicate", json!({"id": a})).unwrap();
        assert_eq!(s.map.arrows.iter().filter(|x| x.label == "innen").count(), 3);
        assert_eq!(s.map.arrows.len(), 5);
    }

    #[test]
    fn cut_paste_drops_relation_to_deleted_partner() {
        // Partner außerhalb wurde in der Zwischenzeit gelöscht: Beziehung entfällt, kein Fehler
        let (mut s, [a, _, _, b]) = linked_session();
        s.execute("edit.cut", json!({"id": a})).unwrap();
        s.execute("node.delete", json!({"id": b})).unwrap();
        s.execute("edit.paste", json!({"path": ""})).unwrap();
        assert_eq!(arrows_by_text(&s), vec![("A1".into(), "A2".into(), "innen".into())]);
    }

    #[test]
    fn outline_roundtrip() {
        let subs = parse_outline("Ziele\n  Umsatz\n  Kunden\n    neu\nRisiken\n");
        assert_eq!(subs.len(), 2);
        assert_eq!(subs[0].count(), 4);
        let md = parse_outline("# Titel\n## A\n- a1\n## B\n");
        assert_eq!(md.len(), 1);
        assert_eq!(md[0].count(), 4);
    }

    #[test]
    fn headless_needs_paths() {
        let mut s = Session::default();
        assert!(s.execute_headless("file.save", json!({})).is_err());
    }
}

#[cfg(test)]
mod replace_tests {
    use super::*;

    #[test]
    fn replace_counts_occurrences_including_notes() {
        let mut s = Session::new(Map::new("İ A a A"));
        let id = s.map.root;
        s.map.nodes[id].note = "a a".into();
        let v = s.execute("edit.replace", json!({"find":"a", "replace":"aa", "notes":true})).unwrap();
        assert_eq!(v["replaced"], 5);
        assert_eq!(s.map.nodes[id].text, "İ aa aa aa");
        assert_eq!(s.map.nodes[id].note, "aa aa");
        assert_eq!(s.undo.len(), 1);
        assert_eq!(replace_counted("AAa", "A", "A", true, true).unwrap().1, 2);
    }

    #[test]
    fn table_paste_preserves_quotes_and_rolls_back_invalid_input() {
        let mut s = Session::new(Map::new("T"));
        s.execute("node.table", json!({"csv":"A,B\r\n\"x;y,z\",\"a\"\"b\"\r\n"})).unwrap();
        let saved = s.map.clone();
        let table = saved.nodes[saved.root].table.as_ref().unwrap();
        assert_eq!(table[1], ["x;y,z", "a\"b"]);
        for csv in ["\"offen".to_string(), "a;".repeat(20), "a\n".repeat(51)] {
            assert!(s.execute("node.table", json!({"csv":csv})).is_err());
            assert_eq!(s.map, saved);
            assert_eq!(s.undo.len(), 1);
        }
        let rows = crate::model::parse_table("A\tB\r\n\"a\nb\"\tc\r\n").unwrap();
        assert_eq!(rows[1], ["a b", "c"]);
        s.execute("node.table", json!({"cells":[["A"],[""]]})).unwrap();
        assert_eq!(s.map.nodes[s.map.root].table.as_ref().unwrap().len(), 2);
        let saved = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert_eq!(saved.nodes[saved.root].table, s.map.nodes[s.map.root].table);
    }

    #[test]
    fn unicode_replace() {
        assert_eq!(replace_text("İstanbul x", "x", "y", true, false).as_deref(), Some("İstanbul y"));
        assert_eq!(replace_text("ẞtraße groß", "groß", "klein", true, false).as_deref(), Some("ẞtraße klein"));
        assert_eq!(replace_text("Kelvin K k", "k", "_", true, false).as_deref(), Some("_elvin _ _"));
        assert_eq!(replace_text("aXbXc", "x", "-", false, false).as_deref(), Some("a-bXc"));
    }

    #[test]
    fn bad_ids_are_errors() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        assert!(s.execute("node.reparent", json!({"path": "0", "parent": 999})).is_err());
        assert!(s.execute("arrow.add", json!({"from": 1, "to": 999})).is_err());
        assert!(s.execute("node.linkTo", json!({"path": "0", "target": 999})).is_err());
        // Vorbedingung prüft das Ziel, nicht die Auswahl
        s.execute("node.addChild", json!({"path": "0", "text": "B"})).unwrap();
        s.sel = s.map.root;
        assert!(s.execute("format.bold", json!({"path": "0/0"})).is_ok());
        // Befehl ohne Wirkung: kein Verlaufsschritt
        let n = s.undo.len();
        s.execute("node.moveUp", json!({"path": "0/0"})).unwrap();
        assert_eq!(s.undo.len(), n);
    }
}

#[cfg(test)]
mod path_param_tests {
    use super::*;

    #[test]
    fn save_preserves_siblings_and_session_on_failure() {
        let dir = std::env::temp_dir().join(format!("mindfrei-save-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let other = dir.join("plan.mm.speichern");
        std::fs::write(&other, "bestehende Datei").unwrap();
        let mut s = Session::new(Map::new("Plan"));
        s.save_to(dir.join("plan")).unwrap();
        let target = dir.join("plan.mm");
        assert_eq!(s.path.as_ref(), Some(&target));
        assert_eq!(std::fs::read_to_string(other).unwrap(), "bestehende Datei");
        s.execute("node.addChild", json!({"text":"Neu"})).unwrap();
        let blocked = dir.join("Ordner.mm");
        std::fs::create_dir(&blocked).unwrap();
        assert!(s.save_to(blocked).is_err());
        assert!(s.save_to(dir.join("fremd.md")).is_err());
        assert_eq!(s.path.as_ref(), Some(&target));
        assert!(s.dirty);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 3);
        assert_eq!(Session::open(&target).unwrap().map.count(), 1);
        s.save_to(target.clone()).unwrap();
        assert_eq!(Session::open(&target).unwrap().map.count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn file_and_find_params_are_not_node_paths() {
        let dir = std::env::temp_dir().join(format!("mindfrei-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "Alpha"})).unwrap();
        let out = dir.join("plan.mm");
        s.execute("file.saveAs", json!({"path": out.to_string_lossy()})).unwrap();
        assert!(out.exists());
        let md = dir.join("plan.md");
        s.execute("file.export", json!({"format": "md", "path": md.to_string_lossy()})).unwrap();
        assert!(md.exists());
        s.execute("edit.replace", json!({"find": "Alpha", "replace": "Beta", "all": true})).unwrap();
        assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "Beta"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod depth_tests {
    use super::*;

    fn chain(n: usize) -> Map {
        let mut m = Map::new("Wurzel");
        let mut cur = m.root;
        for i in 0..n {
            cur = m.add_child(cur, &format!("Ebene {i}"));
        }
        m
    }

    #[test]
    fn deep_maps_are_safe_on_a_small_stack() {
        // 3000 Ebenen auf 1 MB Stapel (Hauptthread unter Windows); Debug-Build verbraucht am meisten
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(|| {
                let m = chain(3000);
                let meas = |_: NodeId, _: usize| (80.0, 20.0);
                for k in [crate::model::LayoutKind::Mindmap, crate::model::LayoutKind::OrgChart, crate::model::LayoutKind::Tree, crate::model::LayoutKind::Fishbone, crate::model::LayoutKind::Timeline] {
                    let l = crate::layout::compute(&m, k, &meas);
                    assert_eq!(l.placed.len(), m.count());
                }
                let xml = crate::mm::write(&m);
                crate::mm::parse(&xml).unwrap();
                let _ = crate::export::markdown(&m);
                let _ = crate::export::html(&m);
                let _ = crate::export::opml(&m);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    crate::office::docx(&m).unwrap();
                    crate::office::xmind(&m).unwrap();
                    crate::office::mmap(&m).unwrap();
                    crate::office::pptx(&m, None).unwrap();
                    crate::office::xlsx(&m).unwrap();
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn too_deep_is_refused() {
        std::thread::Builder::new().stack_size(8 << 20).spawn(too_deep_inner).unwrap().join().unwrap();
    }

    fn too_deep_inner() {
        let m = chain(crate::model::MAX_DEPTH + 5);
        assert!(crate::mm::parse(&crate::mm::write(&m)).is_err());
        let mut s = Session { map: chain(crate::model::MAX_DEPTH), ..Default::default() };
        let leaf = s.map.nodes.len() - 1;
        s.sel = leaf;
        assert!(s.execute("node.addChild", json!({"text": "zu tief"})).is_err());
        assert_eq!(s.map.max_depth(), crate::model::MAX_DEPTH);
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;

    #[test]
    fn rejects_bad_input() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        assert!(s.execute("layout.direction", json!({"dir": "seitwärts"})).is_err());
        s.execute("style.set", json!({"layout": "tree"})).unwrap();
        s.execute("layout.direction", json!({"dir": "up"})).unwrap();
        assert_eq!(s.map.style.layout, LayoutKind::TreeUp);
        s.execute("layout.direction", json!({"dir": "left"})).unwrap();
        assert_eq!(s.map.style.layout, LayoutKind::Left);
        assert!(s.execute("style.set", json!({"theme": "gibtsnicht"})).is_err());
        assert!(s.execute("style.set", json!({"theme": "nacht"})).is_ok());
        assert!(s.execute("node.task", json!({"path": "0", "start": "2026-13-45"})).is_err());
        assert!(s.execute("node.task", json!({"path": "0", "start": "gestern"})).is_err());
        s.execute("node.task", json!({"path": "0", "start": "1.3.2026", "end": "2026-03-05"})).unwrap();
        assert_eq!(s.map.nodes[s.resolve_path("0").unwrap()].attr(TASK_START), Some("2026-03-01"));
        assert!(s.execute("node.task", json!({"path": "0", "end": "2026-02-01"})).is_err());
        assert!(s.execute("node.icon", json!({"path": "0", "icon": "quatsch"})).is_err());
        assert!(s.execute("node.icon", json!({"path": "0", "icon": "idea"})).is_ok());
        // Skalen schließen sich aus, freie Gruppen nicht
        for i in ["light-red", "light-green", "star-half", "flag", "flag-blue"] {
            s.execute("node.icon", json!({"path": "0", "icon": i})).unwrap();
        }
        let n = s.resolve_path("0").unwrap();
        assert_eq!(s.map.nodes[n].icons, vec!["idea", "light-green", "star-half", "flag", "flag-blue"]);
        assert!(s.execute("file.new", json!({"template": crate::templates::TEMPLATES.len()})).is_err());
    }
}

#[cfg(test)]
mod insert_tests {
    use super::*;

    #[test]
    fn before_and_parent() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.addChild", json!({"path": "0", "text": "A1"})).unwrap();
        s.execute("node.addBefore", json!({"path": "0/0", "text": "A0"})).unwrap();
        let a = s.resolve_path("0").unwrap();
        let names: Vec<_> = s.map.nodes[a].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect();
        assert_eq!(names, vec!["A0", "A1"]);
        s.execute("node.addParent", json!({"path": "0/1", "text": "Gruppe"})).unwrap();
        let g = s.resolve_path("0/1").unwrap();
        assert_eq!(s.map.nodes[g].text, "Gruppe");
        assert_eq!(s.map.nodes[s.map.nodes[g].children[0]].text, "A1");
        assert!(s.execute("node.addParent", json!({"path": ""})).is_err());
        assert_eq!(s.map.count(), 5);
    }
}

#[cfg(test)]
mod object_tests {
    use super::*;

    fn roundtrip(m: &Map) -> Map {
        crate::mm::parse(&crate::mm::write(m)).expect("mm lesbar")
    }

    #[test]
    fn formula_table_clipart_roundtrip() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        s.execute("node.formula", json!({"path": "0", "tex": "\\frac{a}{b} + x^2"})).unwrap();
        assert!(s.execute("node.formula", json!({"path": "0", "tex": "\\frac{a"})).is_err());
        s.execute("node.table", json!({"path": "0", "csv": "Name;Wert\nx;1\ny;2"})).unwrap();
        s.execute("node.table", json!({"path": "0", "set": {"row": 1, "col": 1, "text": "eins"}, "addCol": true})).unwrap();
        assert!(s.execute("node.table", json!({"path": "0", "set": {"row": 9, "col": 0, "text": "x"}})).is_err());
        s.execute("node.clipart", json!({"path": "0", "name": "rocket"})).unwrap();
        assert!(s.execute("node.clipart", json!({"path": "0", "name": "gibtsnicht"})).is_err());
        let m = roundtrip(&s.map);
        let a = m.nodes[m.root].children[0];
        assert_eq!(m.nodes[a].formula.as_deref(), Some("\\frac{a}{b} + x^2"));
        let t = m.nodes[a].table.clone().unwrap();
        assert_eq!(t.len(), 3);
        assert_eq!(t[0], vec!["Name", "Wert", ""]);
        assert_eq!(t[1][1], "eins");
        assert_eq!(m.nodes[a].image.as_deref(), Some("clip:rocket"));
    }

    #[test]
    fn embedded_image_roundtrip() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "Bild"})).unwrap();
        // 1×1-PNG
        let png = crate::media::base64_decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==").unwrap();
        let dir = std::env::temp_dir().join(format!("mindfrei-embed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("x.png");
        std::fs::write(&f, &png).unwrap();
        s.execute("node.image", json!({"path": "0", "file": f.to_string_lossy()})).unwrap();
        let m = roundtrip(&s.map);
        let a = m.nodes[m.root].children[0];
        assert!(m.nodes[a].image.as_deref().unwrap().starts_with("data:image/png;base64,"));
        // ohne Einbetten: Verweis, danach file.embedImages
        s.execute("node.image", json!({"path": "0", "file": f.to_string_lossy(), "embed": false})).unwrap();
        let v = s.execute("file.embedImages", json!({})).unwrap();
        assert_eq!(v["embedded"], 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn font_step_keeps_proportions() {
        let mut s = Session::new(Map::new("Mitte"));
        let a = s.execute("node.addChild", json!({"text": "A"})).unwrap()["id"].as_u64().unwrap() as usize;
        s.execute("node.addChild", json!({"id": a, "text": "a1"})).unwrap();
        let size = |s: &Session, id: usize| crate::model::base_font_size(s.map.depth(id)) * s.map.nodes[id].font_scale.unwrap_or(1.0);
        let before: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
        s.execute("node.fontStep", json!({"all": true, "delta": 1})).unwrap();
        let after: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
        assert_eq!(after, vec![24.0, 18.0, 16.0]);
        assert!(after.iter().zip(&before).all(|(a, b)| a > b));
        s.execute("edit.undo", json!({})).unwrap();
        let undone: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
        assert_eq!(undone, before);
        s.execute("node.fontStep", json!({"id": a, "delta": -1})).unwrap();
        assert_eq!(size(&s, a), 14.0);
        // am Ende der Liste bleibt es stehen
        for _ in 0..30 {
            s.execute("node.fontStep", json!({"id": a, "delta": -1})).unwrap();
        }
        assert_eq!(size(&s, a), 6.0);
        // um einen Punkt (Strg+] / Strg+[)
        s.execute("node.fontStep", json!({"id": a, "delta": 1, "points": true})).unwrap();
        assert_eq!(size(&s, a), 7.0);
        s.execute("node.font", json!({"id": a, "size": 96})).unwrap();
        s.execute("node.fontStep", json!({"id": a, "delta": 1, "points": true})).unwrap();
        assert_eq!(size(&s, a), 96.0);
        s.execute("node.fontStep", json!({"id": a, "delta": -1, "points": true})).unwrap();
        assert_eq!(size(&s, a), 95.0);
    }

    #[test]
    fn title_block_presets_and_fields() {
        let mut s = Session::new(Map::new("Mitte"));
        let tb = |s: &Session| crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).title_block;
        s.execute("style.paper", json!({"titleBlock": {"preset": "compact"}})).unwrap();
        assert!(tb(&s).on);
        assert!(crate::page::TbPreset::find("compact").unwrap().matches(&tb(&s).fields));
        s.execute("style.paper", json!({"titleBlock": {"set": {"index": 1, "value": "pj"}}})).unwrap();
        assert_eq!(tb(&s).fields[1], ("Erstellt von".into(), "pj".into()));
        // Vorlage wechseln behält eingetragene Inhalte gleicher Felder
        s.execute("style.paper", json!({"titleBlock": {"preset": "standard"}})).unwrap();
        assert!(tb(&s).fields.contains(&("Erstellt von".into(), "pj".into())));
        s.execute("style.paper", json!({"titleBlock": {"preset": "compact"}})).unwrap();
        s.execute("style.paper", json!({"titleBlock": {"add": ["Kunde", "ACME"], "at": 1}})).unwrap();
        assert_eq!(tb(&s).fields[1].0, "Kunde");
        s.execute("style.paper", json!({"titleBlock": {"move": {"from": 1, "to": 4}}})).unwrap();
        assert_eq!(tb(&s).fields[4].0, "Kunde");
        s.execute("style.paper", json!({"titleBlock": {"remove": 4}})).unwrap();
        assert_eq!(tb(&s).fields.len(), 4);
        assert!(s.execute("style.paper", json!({"titleBlock": {"remove": 9}})).is_err());
        assert!(s.execute("style.paper", json!({"titleBlock": {"preset": "xyz"}})).is_err());
    }

    #[test]
    fn paper_format_command() {
        let mut s = Session::new(Map::new("Mitte"));
        let r = s.execute("style.paper", json!({"paper": "a3", "orientation": "landscape"})).unwrap();
        assert_eq!(r["canvas"], true);
        let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
        assert_eq!(ps.paper, "A3");
        assert_eq!(ps.orientation, crate::page::Orientation::Landscape);
        // bleibt beim Speichern erhalten
        let st = crate::model::MapStyle::decode(&s.map.style.encode());
        assert_eq!(st.page, s.map.style.page);
        s.execute("edit.undo", json!({})).unwrap();
        assert!(s.map.style.page.is_none());
        s.execute("style.paper", json!({"paper": "none"})).unwrap();
        assert!(!crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).canvas);
        // Schriftkopf ohne Blatt schaltet das Blatt ein
        s.execute("style.paper", json!({"header": ["{titel}", "", ""]})).unwrap();
        assert!(crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).canvas);
        s.execute("style.paper", json!({"paper": "none"})).unwrap();
        assert!(s.execute("style.paper", json!({"paper": "A9"})).is_err());
        s.execute("style.paper", json!({"scale": 50, "header": ["{titel}", "", "Seite {seite}"]})).unwrap();
        let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
        assert_eq!((ps.scale_pct, ps.header[2].as_str()), (50.0, "Seite {seite}"));
        s.execute("style.paper", json!({"titleBlock": {"on": true, "corner": "bl", "pages": "first"}})).unwrap();
        let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
        assert!(ps.title_block.on && ps.title_block.corner == crate::page::Corner::BottomLeft && ps.title_block.fields.len() == crate::page::TITLE_BLOCK_DEFAULT.len());
        s.execute("style.paper", json!({"titleBlock": {"fields": [["Kunde", "ACME"], ["Nr.", "7"]]}})).unwrap();
        let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
        assert_eq!(ps.title_block.fields, vec![("Kunde".to_string(), "ACME".to_string()), ("Nr.".to_string(), "7".to_string())]);
        assert!(s.execute("style.paper", json!({"titleBlock": {"corner": "mitte"}})).is_err());
        s.execute("style.paper", json!({"paper": "custom", "width": 600, "height": 200})).unwrap();
        assert_eq!(crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).custom, (600.0, 200.0));
    }

    #[test]
    fn password_protects_file_and_backup_bytes() {
        let dir = std::env::temp_dir().join(format!("mindfrei-pw-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("geheim.mm");
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "Vertraulich"})).unwrap();
        assert!(s.execute("file.protect", json!({"password": ""})).is_err());
        s.execute("file.protect", json!({"password": "sesam"})).unwrap();
        s.execute("file.saveAs", json!({"path": f.to_string_lossy()})).unwrap();
        let raw = std::fs::read(&f).unwrap();
        assert!(crate::crypt::is_encrypted(&raw));
        assert!(!raw.windows(11).any(|w| w == b"Vertraulich"));
        assert_eq!(Session::open(&f).err().as_deref(), Some(crate::crypt::NEEDS_PASSWORD));
        assert_eq!(Session::open_with(&f, Some("falsch")).err().as_deref(), Some(crate::crypt::WRONG_PASSWORD));
        // über den Befehl öffnen; das Kennwort bleibt für das nächste Speichern
        let mut t = Session::default();
        t.execute("file.open", json!({"path": f.to_string_lossy(), "password": "sesam"})).unwrap();
        assert_eq!(t.password.as_deref(), Some("sesam"));
        assert_eq!(t.map.nodes[t.map.nodes[t.map.root].children[0]].text, "Vertraulich");
        assert!(crate::crypt::is_encrypted(&t.file_bytes().unwrap()));
        // Schutz aufheben: wieder lesbares XML
        t.execute("file.protect", json!({"remove": true})).unwrap();
        assert!(t.dirty);
        t.execute("file.save", json!({})).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().contains("Vertraulich"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_current_or_all_pages() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "Eins"})).unwrap();
        s.execute("page.add", json!({"title": "Zweite"})).unwrap();
        s.execute("node.addChild", json!({"text": "Zwei"})).unwrap();
        let content = |s: &mut Session, p: Json| s.execute("file.export", p).unwrap()["content"].as_str().unwrap().to_string();
        let cur = content(&mut s, json!({"format": "md"}));
        assert!(cur.contains("Zwei") && !cur.contains("Eins"));
        let all = content(&mut s, json!({"format": "md", "pages": "all"}));
        assert!(all.find("Eins").unwrap() < all.find("Zwei").unwrap(), "Seiten in Dateireihenfolge");
        for f in ["txt", "html", "opml"] {
            let t = content(&mut s, json!({"format": f, "pages": "all"}));
            assert!(t.contains("Eins") && t.contains("Zwei"), "{f}");
        }
        assert!(s.execute("file.export", json!({"format": "md", "pages": "beide"})).is_err());
        // aktuelle Seite bleibt die aktuelle
        assert_eq!(s.map.page_index, 1);
        let dir = std::env::temp_dir().join(format!("mindfrei-pages-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for f in ["docx", "xlsx", "xmind", "pptx"] {
            let path = dir.join(format!("x.{f}"));
            s.execute("file.export", json!({"format": f, "pages": "all", "path": path.to_string_lossy()})).unwrap();
            assert!(std::fs::metadata(&path).unwrap().len() > 100, "{f}");
        }
        assert!(s.execute("file.export", json!({"format": "mmap", "pages": "all", "path": dir.join("x.mmap").to_string_lossy()})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(crate::export::numbered_path(std::path::Path::new("/a/b.png"), 1, 3), std::path::PathBuf::from("/a/b-2.png"));
        assert_eq!(crate::export::numbered_path(std::path::Path::new("/a/b.png"), 0, 1), std::path::PathBuf::from("/a/b.png"));
    }

    #[test]
    fn move_with_avoid_stops_before_other_topics() {
        let mut s = Session::new(Map::new("Mitte"));
        let a = s.map.add_child(s.map.root, "Ast");
        s.map.nodes[a].free = Some((-400.0, 0.0));
        let r = s.execute("node.move", json!({"id": a, "dx": 800.0, "dy": 0.0, "avoid": true})).unwrap();
        let dx = r["dx"].as_f64().unwrap();
        assert!(dx > 0.0 && dx < 800.0, "{dx}");
        assert_eq!(s.map.nodes[a].free, Some((-400.0 + dx as f32, 0.0)));
        // ohne avoid unverändert frei
        let r = s.execute("node.move", json!({"id": a, "dx": 10.0, "dy": 5.0})).unwrap();
        assert_eq!((r["dx"].as_f64(), r["dy"].as_f64()), (Some(10.0), Some(5.0)));
    }

    #[test]
    fn page_navigation_keeps_history_and_copy_is_atomic() {
        let mut s = Session::new(Map::new("Original"));
        s.execute("page.add", json!({"title":"Zweite"})).unwrap();
        s.execute("page.rename", json!({"title":"Umbenannt"})).unwrap();
        s.execute("edit.undo", json!({})).unwrap();
        s.dirty = false;
        s.execute("page.switch", json!({"index":0})).unwrap();
        assert!(!s.dirty);
        assert_eq!((s.undo.len(), s.redo.len()), (1, 1));
        s.execute("edit.redo", json!({})).unwrap();
        assert_eq!(s.map.title_of_page(), "Umbenannt");
        let before = s.map.clone();
        assert!(s.execute("page.add", json!({"copy":true,"source":42})).is_err());
        assert_eq!(s.map, before);
        s.execute("page.add", json!({"copy":true,"source":0,"title":"Kopie"})).unwrap();
        assert_eq!(s.map.page_titles(), ["Seite 1", "Kopie", "Umbenannt"]);
        assert_eq!(s.map.nodes[s.map.root].text, "Original");
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.map, before);
    }

    #[test]
    fn pages_add_switch_rename_delete_roundtrip() {
        let mut s = Session::default();
        s.execute("node.addChild", json!({"text": "auf Seite 1"})).unwrap();
        s.execute("page.add", json!({"title": "Zweite"})).unwrap();
        assert_eq!(s.map.page_index, 1);
        assert_eq!(s.map.nodes[s.map.root].children.len(), 0);
        s.execute("node.addChild", json!({"text": "auf Seite 2"})).unwrap();
        s.execute("page.add", json!({"title": "Dritte", "copy": true})).unwrap();
        assert_eq!(s.map.page_titles(), vec!["Seite 1", "Zweite", "Dritte"]);
        s.execute("page.rename", json!({"index": 0, "title": "Erste"})).unwrap();
        s.execute("page.switch", json!({"index": 0})).unwrap();
        assert_eq!(s.map.nodes[s.map.nodes[s.map.root].children[0]].text, "auf Seite 1");
        let m = roundtrip(&s.map);
        assert_eq!(m.page_titles(), vec!["Erste", "Zweite", "Dritte"]);
        assert_eq!(m.page_index, 0);
        let mut s2 = Session::new(m);
        s2.execute("page.switch", json!({"title": "Dritte"})).unwrap();
        assert_eq!(s2.map.nodes[s2.map.nodes[s2.map.root].children[0]].text, "auf Seite 2");
        s2.execute("page.move", json!({"to": 0})).unwrap();
        assert_eq!(s2.map.page_titles(), vec!["Dritte", "Erste", "Zweite"]);
        s2.execute("page.delete", json!({})).unwrap();
        assert_eq!(s2.map.page_titles(), vec!["Erste", "Zweite"]);
        s2.execute("page.delete", json!({"index": 1})).unwrap();
        assert!(s2.execute("page.delete", json!({})).is_err());
        assert_eq!(s2.map.page_count(), 1);
        // Rückgängig stellt die Seite wieder her
        s2.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s2.map.page_count(), 2);
    }

    #[test]
    fn kanban_preserves_layout_and_subtree() {
        let mut s = Session::default();
        let col = s.map.add_child(s.map.root, "Plan");
        let card = s.map.add_child(col, "Karte");
        let other = s.map.add_child(col, "Zweite");
        let child = s.map.add_child(card, "Detail");
        s.map.nodes[card].offset = Some((30.0, -20.0));
        assert!(s.execute("kanban.move", json!({"id": child, "column": "Neu"})).is_err());
        assert!(s.execute("kanban.move", json!({"id": card, "column": "Neu", "index": -1})).is_err());
        assert_eq!(s.map.nodes[s.map.root].children, [col]);
        s.execute("kanban.move", json!({"id": card, "column": col, "index": 1})).unwrap();
        assert_eq!(s.map.nodes[col].children, [other, card]);
        s.execute("kanban.move", json!({"id": card, "column": "Fertig"})).unwrap();
        assert_eq!(s.map.nodes[card].offset, Some((30.0, -20.0)));
        assert_eq!(s.map.nodes[card].children, [child]);
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.map.nodes[col].children, [other, card]);
    }

    #[test]
    fn brainstorm_and_kanban() {
        let mut s = Session::default();
        let v = s.execute("brainstorm.idea", json!({"text": "Idee 1"})).unwrap();
        let a = v["id"].as_u64().unwrap() as usize;
        s.execute("brainstorm.idea", json!({"text": "Idee 2", "group": "Später"})).unwrap();
        let root = s.map.root;
        let cols: Vec<String> = s.map.nodes[root].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect();
        assert_eq!(cols, vec!["Ideen", "Später"]);
        s.execute("kanban.move", json!({"id": a, "column": "Später", "index": 0})).unwrap();
        let spaeter = s.map.nodes[root].children[1];
        assert_eq!(s.map.nodes[spaeter].children[0], a);
        assert_eq!(s.map.nodes[spaeter].children.len(), 2);
        // Spalten selbst sind keine Karten
        assert!(s.execute("kanban.move", json!({"id": spaeter, "column": "Ideen"})).is_err());
        assert!(s.execute("brainstorm.idea", json!({"text": "  "})).is_err());
    }
}

#[cfg(test)]
mod audit_tests {
    use super::*;

    #[test]
    fn bad_numeric_id_is_an_error_not_the_selection() {
        let mut s = Session::default();
        let a = s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap();
        let a = a["id"].as_u64().unwrap() as usize;
        s.sel = a;
        assert!(s.execute("node.delete", json!({"id": -1})).is_err());
        assert!(s.execute("node.delete", json!({"id": 2.5})).is_err());
        assert!(s.map.nodes[a].alive);
    }

    #[test]
    fn page_index_from_file_is_clamped() {
        let m = mm::parse(r#"<map><node TEXT="A" MINDFREI_PAGE_INDEX="3"><node TEXT="b"/></node></map>"#).unwrap();
        assert_eq!(m.page_index, 0);
        let mut s = Session::new(m);
        s.execute("page.add", json!({})).unwrap();
        let _ = s.execute("file.embedImages", json!({}));
    }

    #[test]
    fn save_as_refuses_foreign_extension_and_coords_stay_finite() {
        let mut s = Session::default();
        assert!(s.execute("file.saveAs", json!({"path": "/tmp/mindfrei-audit-plan.md"})).is_err());
        let a = s.execute("node.addChild", json!({"path": "", "text": "A"})).unwrap()["id"].as_u64().unwrap();
        s.execute("node.move", json!({"id": a, "dx": 1e39, "dy": 0})).unwrap();
        s.execute("node.move", json!({"id": a, "dx": -1e39, "dy": 0})).unwrap();
        let off = s.map.nodes[a as usize].offset.unwrap_or((0.0, 0.0));
        assert!(off.0.is_finite() && off.1.is_finite());
        assert!(s.execute("node.set", json!({"id": a, "background": "blau"})).is_err());
    }

    #[test]
    fn paste_at_root_balances_sides() {
        let mut s = Session::default();
        for t in ["R1", "L1", "R2"] {
            s.execute("node.addChild", json!({"path": "", "text": t})).unwrap();
        }
        let kids = s.map.nodes[s.map.root].children.clone();
        s.map.nodes[kids[0]].side = Side::Right;
        s.map.nodes[kids[1]].side = Side::Left;
        s.map.nodes[kids[2]].side = Side::Right;
        s.sel = kids[1];
        s.execute("edit.copy", json!({})).unwrap();
        s.sel = s.map.root;
        s.execute("edit.paste", json!({})).unwrap();
        let new = *s.map.nodes[s.map.root].children.last().unwrap();
        assert_eq!(s.map.nodes[new].side, Side::Left);
    }
}
