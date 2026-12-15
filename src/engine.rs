//! Engine: Sitzung, Befehls-Registry, Verlauf und Zwischenablage.
//!
//! Aufbau nach GridCraft (`crates/engine`, MIT/Apache-2.0): Jede Aktion ist ein benannter Befehl
//! (`node.addChild`, `format.bold`, `file.save` …) mit JSON-Parametern. Oberfläche,
//! Kommandozeile und MCP-Server rufen dieselben Befehle über [`Session::execute`] auf, sodass
//! alles, was ein Knopf im Menüband kann, auch per Skript oder KI-Agent geht.

use crate::model::{Map, NodeId, Side};
use crate::{export, mm};
use serde::Serialize;
use serde_json::{json, Value as Json};
use std::path::PathBuf;

pub const MAX_UNDO: usize = 200;

pub type Result<T> = std::result::Result<T, String>;
pub type Run = fn(&mut Session, &Json) -> Result<Json>;
pub type Enabled = fn(&Session) -> Result<()>;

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
    pub clipboard: Option<Map>,
    pub ui_requests: Vec<UiRequest>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new(Map::new("Zentrales Thema"))
    }
}

impl Session {
    pub fn new(map: Map) -> Self {
        let sel = map.root;
        Session { map, path: None, dirty: false, sel, undo: Vec::new(), redo: Vec::new(), clipboard: None, ui_requests: Vec::new() }
    }

    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let map = mm::parse(&text).map_err(|e| e.0)?;
        let mut s = Session::new(map);
        s.path = Some(path);
        Ok(s)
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
        (spec.enabled)(self).map_err(|e| format!("{id}: {e}"))?;
        let before = spec.undoable.then(|| (self.map.clone(), self.sel, self.dirty));
        match (spec.run)(self, &params) {
            Ok(v) => {
                if let Some((map, _, _)) = before {
                    self.undo.push((spec.label.to_string(), map));
                    if self.undo.len() > MAX_UNDO {
                        self.undo.remove(0);
                    }
                    self.redo.clear();
                    self.dirty = true;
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
                let e = (c.enabled)(self);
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
        find_command(id).is_some_and(|c| (c.enabled)(self).is_ok())
    }

    /// Der Punkt, den `params` meint: `id` (Zahl), `path` („2/1“ = 3. Hauptast, dessen 2. Unterpunkt)
    /// oder `find` (erster Punkt mit genau diesem Text); sonst die Auswahl.
    pub fn target(&self, p: &Json) -> Result<NodeId> {
        if let Some(id) = p.get("id").and_then(Json::as_u64) {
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
        if self.map.depth(id) == 1 {
            o.insert("side".into(), json!(if n.side == Side::Left { "left" } else { "right" }));
        }
        if deep {
            o.insert("children".into(), Json::Array(n.children.iter().map(|&c| self.node_json(c, true)).collect()));
        } else {
            o.insert("children".into(), json!(n.children.len()));
        }
        v
    }

    pub fn save_to(&mut self, path: PathBuf) -> Result<()> {
        self.map.compact();
        self.sel = self.sel.min(self.map.nodes.len() - 1);
        self.fix_selection();
        std::fs::write(&path, mm::write(&self.map)).map_err(|e| format!("{}: {e}", path.display()))?;
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }
}

// ---------- Teilbäume ----------

/// Kopiert den Teilbaum ab `id` in eine eigene Map.
pub fn subtree(map: &Map, id: NodeId) -> Map {
    let mut out = Map::new("");
    out.nodes[0] = map.nodes[id].clone();
    out.nodes[0].parent = None;
    out.nodes[0].children.clear();
    fn copy(map: &Map, from: NodeId, out: &mut Map, to: NodeId) {
        for &c in &map.nodes[from].children {
            let mut n = map.nodes[c].clone();
            n.parent = Some(to);
            n.children.clear();
            out.nodes.push(n);
            let nid = out.nodes.len() - 1;
            out.nodes[to].children.push(nid);
            copy(map, c, out, nid);
        }
    }
    copy(map, id, &mut out, 0);
    out
}

/// Hängt `sub` als letztes Kind unter `parent` ein und gibt die neue Wurzel zurück.
pub fn graft(map: &mut Map, parent: NodeId, sub: &Map, index: Option<usize>) -> NodeId {
    fn put(map: &mut Map, parent: NodeId, sub: &Map, sid: NodeId, index: Option<usize>) -> NodeId {
        let mut n = sub.nodes[sid].clone();
        n.parent = Some(parent);
        n.children.clear();
        n.alive = true;
        map.nodes.push(n);
        let id = map.nodes.len() - 1;
        let ch = &mut map.nodes[parent].children;
        match index {
            Some(i) if i <= ch.len() => ch.insert(i, id),
            _ => ch.push(id),
        }
        for &c in &sub.nodes[sid].children {
            put(map, id, sub, c, None);
        }
        id
    }
    let id = put(map, parent, sub, sub.root, index);
    if parent == map.root {
        let left = map.nodes[map.root].children.iter().filter(|&&c| map.nodes[c].side == Side::Left).count();
        let right = map.nodes[map.root].children.len() - 1 - left;
        map.nodes[id].side = if left < right { Side::Left } else { Side::Right };
    }
    id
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
            walk(map, c, d + 1, out);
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

pub fn always(_: &Session) -> Result<()> {
    Ok(())
}
fn not_root(s: &Session) -> Result<()> {
    if s.sel == s.map.root { Err("das zentrale Thema ist ausgewählt".into()) } else { Ok(()) }
}
fn deep(s: &Session) -> Result<()> {
    if s.map.depth(s.sel) >= 2 { Ok(()) } else { Err("nur für Unterpunkte ab Ebene 2".into()) }
}
fn has_branch(s: &Session) -> Result<()> {
    if s.map.depth(s.sel) >= 1 { Ok(()) } else { Err("kein Ast ausgewählt".into()) }
}
fn foldable(s: &Session) -> Result<()> {
    not_root(s)?;
    if s.map.nodes[s.sel].children.is_empty() { Err("keine Unterpunkte".into()) } else { Ok(()) }
}
pub fn can_undo(s: &Session) -> Result<()> {
    if s.undo.is_empty() { Err("nichts rückgängig zu machen".into()) } else { Ok(()) }
}
pub fn can_redo(s: &Session) -> Result<()> {
    if s.redo.is_empty() { Err("nichts zu wiederholen".into()) } else { Ok(()) }
}

fn str_param<'a>(p: &'a Json, k: &str) -> Option<&'a str> {
    p.get(k).and_then(Json::as_str)
}

fn set_text(s: &mut Session, id: NodeId, p: &Json) {
    if let Some(t) = str_param(p, "text") {
        s.map.nodes[id].text = t.to_string();
    }
}

pub fn command_specs() -> &'static [CommandSpec] {
    static SPECS: std::sync::OnceLock<Vec<CommandSpec>> = std::sync::OnceLock::new();
    SPECS.get_or_init(|| {
        vec![
            // ----- Punkte -----
            cmd!("node.addChild", "Unterpunkt anlegen", ["Start", "Punkte"], Some("Tab"), "{id|path|find?: Elternpunkt, text?: string}", always, |s, p| {
                let parent = s.target(p)?;
                let id = s.map.add_child(parent, str_param(p, "text").unwrap_or(""));
                s.map.nodes[parent].folded = false;
                s.sel = id;
                Ok(json!({"id": id, "path": s.path_of(id)}))
            }),
            cmd!("node.addSibling", "Nachbarpunkt anlegen", ["Start", "Punkte"], Some("Enter"), "{id|path|find?: Bezugspunkt, text?: string}", always, |s, p| {
                let at = s.target(p)?;
                let id = if at == s.map.root { s.map.add_child(at, "") } else { s.map.add_sibling(at, "").ok_or("kein Elternpunkt")? };
                set_text(s, id, p);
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
                if let Some(v) = p.get("background") {
                    n.background = v.as_str().map(String::from);
                }
                if let Some(v) = p.get("color") {
                    n.color = v.as_str().map(String::from);
                }
                if let Some(b) = p.get("folded").and_then(Json::as_bool) {
                    n.folded = b;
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
            cmd!("node.reparent", "Umhängen", [], None, "{id|path: Punkt, parent: id|path}", always, |s, p| {
                let id = s.target(p)?;
                let parent = match p.get("parent") {
                    Some(Json::Number(n)) => n.as_u64().map(|v| v as usize).ok_or("ungültiger parent")?,
                    Some(Json::String(path)) => s.resolve_path(path)?,
                    _ => return Err("`parent` fehlt".into()),
                };
                if !s.map.reparent(id, parent) {
                    return Err("dorthin kann der Punkt nicht".into());
                }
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
            cmd!("format.marker", "Markierung", ["Start", "Format"], None, "{color: \"#rrggbb\"|null}", deep, |s, p| {
                let id = s.target(p)?;
                s.map.nodes[id].background = str_param(p, "color").map(String::from);
                Ok(json!({}))
            }),
            cmd!("format.branchColor", "Astfarbe", ["Gestalten", "Astfarbe"], None, "{color: \"#rrggbb\"|null}", has_branch, |s, p| {
                let id = s.target(p)?;
                let b = s.map.branch_of(id).ok_or("kein Ast")?;
                s.map.nodes[b].color = str_param(p, "color").map(String::from);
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
                s.clipboard = Some(subtree(&s.map, id));
                Ok(json!({"text": outline_text(&s.map, id)}))
            }),
            cmd!("edit.cut", "Ausschneiden", ["Start", "Zwischenablage"], Some("Cmd+X"), "{id|path?}", not_root, |s, p| {
                let id = s.target(p)?;
                if id == s.map.root {
                    return Err("das zentrale Thema kann nicht ausgeschnitten werden".into());
                }
                s.clipboard = Some(subtree(&s.map, id));
                let text = outline_text(&s.map, id);
                s.sel = s.map.remove(id).unwrap_or(s.map.root);
                Ok(json!({"text": text}))
            }),
            cmd!("edit.paste", "Einfügen", ["Start", "Zwischenablage"], Some("Cmd+V"), "{id|path?: Ziel, text?: Gliederung}", always, |s, p| {
                let parent = s.target(p)?;
                let subs: Vec<Map> = match str_param(p, "text") {
                    Some(t) => parse_outline(t),
                    None => s.clipboard.clone().into_iter().collect(),
                };
                if subs.is_empty() {
                    return Err("nichts zum Einfügen".into());
                }
                let mut last = parent;
                for sub in &subs {
                    last = graft(&mut s.map, parent, sub, None);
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
                params: "{title?: string, template?: 0..4}",
                enabled: always,
                run: |s, p| {
                    let mut map = crate::templates::template(p.get("template").and_then(Json::as_u64).unwrap_or(0) as usize);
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
                params: "{path: string}",
                enabled: always,
                run: |s, p| {
                    let Some(path) = str_param(p, "path") else {
                        s.ui_requests.push(UiRequest::Dialog("open"));
                        return Ok(json!({}));
                    };
                    *s = Session::open(path)?;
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
                    let mut path = PathBuf::from(path);
                    if path.extension().is_none() {
                        path.set_extension("mm");
                    }
                    s.save_to(path)?;
                    Ok(json!({"path": s.path.as_ref().map(|p| p.display().to_string())}))
                },
                undoable: false,
            },
            CommandSpec {
                id: "file.export",
                label: "Exportieren",
                menu: &["Datei"],
                shortcut: None,
                params: "{format: \"md\"|\"opml\"|\"mm\", path?: string} – ohne path kommt der Inhalt zurück",
                enabled: always,
                run: |s, p| {
                    let fmt = str_param(p, "format").unwrap_or("md");
                    let content = match fmt {
                        "md" | "markdown" => export::markdown(&s.map),
                        "opml" => export::opml(&s.map),
                        "mm" => mm::write(&s.map),
                        "txt" | "outline" => outline_text(&s.map, s.map.root),
                        other => return Err(format!("unbekanntes Format „{other}“ (md, opml, mm, txt; SVG nur in der Oberfläche)")),
                    };
                    match str_param(p, "path") {
                        Some(path) => {
                            std::fs::write(path, &content).map_err(|e| format!("{path}: {e}"))?;
                            Ok(json!({"path": path, "bytes": content.len()}))
                        }
                        None => Ok(json!({"content": content})),
                    }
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
    })
}

pub fn find_command(id: &str) -> Option<&'static CommandSpec> {
    command_specs().iter().find(|c| c.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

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
