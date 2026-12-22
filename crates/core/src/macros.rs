//! Makros: Befehle aufzeichnen, unter einem Namen speichern und auf andere Themen anwenden.
//!
//! Aufgezeichnet werden die Befehle der Engine, nicht Mausklicks. Jeder Schritt merkt sich sein
//! Thema als Weg vom vorigen Schritt aus ([`Way`]: „der nächste Nachbar“, „das erste Unterthema“),
//! damit ein Makro auch an einer anderen Stelle der Map funktioniert.
//!
//! Die Makros liegen als `Makros.json` im Datenordner; App, Kommandozeile und MCP-Server sehen
//! dieselben (Befehle `macro.*`).

use crate::engine::{always, find_command, str_param, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};
use std::path::{Path, PathBuf};

mod play;
mod record;
mod store;
mod way;
pub use record::Recorder;
pub use store::{delete, file, load, rename, save, set_file};
pub use way::Way;

/// Höchstzahl gespeicherter Makros
pub const MAX_MACROS: usize = 200;
/// Höchstzahl der Schritte eines Makros
pub const MAX_STEPS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub cmd: String,
    /// Weg vom Thema des vorigen Schritts zu dem dieses Schritts
    #[serde(default, skip_serializing_if = "Way::is_here")]
    pub at: Way,
    #[serde(default, skip_serializing_if = "empty")]
    pub params: Json,
}

fn empty(v: &Json) -> bool {
    v.is_null() || v.as_object().is_some_and(|o| o.is_empty())
}

/// Darf ein Befehl in einem Makro stehen? Nur, was die Map ändert (dazu Kopieren); nichts, was
/// Dateien öffnet oder speichert, und kein weiteres Makro.
pub fn allowed(cmd: &str) -> bool {
    if cmd.starts_with("file.") || cmd.starts_with("macro.") {
        return false;
    }
    cmd == "edit.copy" || find_command(cmd).is_some_and(|c| c.undoable)
}

/// Befehle für die ganze Map oder mit eigenem Ziel: Sie hängen an keinem Thema.
fn for_map(cmd: &str) -> bool {
    const PREFIXES: [&str; 7] = ["style.", "page.", "map.", "view.", "tags.", "layout.", "sheet."];
    const IDS: [&str; 20] = [
        "arrow.add", "arrow.set", "arrow.remove", "arrow.style", "task.keepPlan", "task.dropPlan", "node.addFloating", "node.addMain", "node.sticky", "grid.set", "edit.replace",
        "brainstorm.idea", "kanban.sort", "comment.clear", "spell.ignore", "slide.auto", "slide.set", "slide.move", "slide.remove", "slide.clear",
    ];
    IDS.contains(&cmd) || PREFIXES.iter().any(|p| cmd.starts_with(p))
}

/// Befehle, deren `id` kein Thema nennt, sondern eine Vorlage.
fn own_id(cmd: &str) -> bool {
    cmd.starts_with("sheet.")
}

/// Parameter, die andere Themen nennen (außer `id` und `ids`).
fn topic_params(cmd: &str) -> &'static [&'static str] {
    match cmd {
        "arrow.add" | "arrow.set" | "task.link" | "task.unlink" => &["from", "to"],
        "format.copyFrom" => &["from"],
        "node.reparent" => &["parent"],
        "node.linkTo" | "node.linkBoth" => &["target"],
        "node.copyInto" => &["to"],
        "slide.set" => &["node"],
        _ => &[],
    }
}

/// Parameter, der eine Spalte nennt: Ihr Name gilt in jeder Map, ihre Stelle nicht.
fn column_param(cmd: &str) -> Option<&'static str> {
    match cmd {
        "kanban.move" | "kanban.sort" => Some("column"),
        "brainstorm.idea" => Some("group"),
        _ => None,
    }
}

/// Thema, bei dem der nächste Schritt weitermacht: das vom Befehl gemeldete (neu angelegte), sonst
/// das bearbeitete, sonst (nach dem Löschen) sein früheres Elternthema.
fn next_focus(map: &Map, cmd: &str, out: &Json, focus: NodeId, target: NodeId, parent: Option<NodeId>) -> NodeId {
    let alive = |n: NodeId| n < map.nodes.len() && map.nodes[n].alive;
    let told = out.get("id").and_then(Json::as_u64).map(|n| n as usize);
    let own = if for_map(cmd) { focus } else { target };
    [told, Some(own), parent].into_iter().flatten().find(|&n| alive(n)).unwrap_or(map.root)
}

fn path() -> Result<PathBuf> {
    file().ok_or_else(|| "kein Ordner für Makros (MINDFREI_MAKROS setzen)".to_string())
}

fn need<'a>(p: &'a Json, key: &str) -> Result<&'a str> {
    str_param(p, key).ok_or_else(|| format!("`{key}` fehlt"))
}

fn replace(p: &Json) -> bool {
    p.get("replace").and_then(Json::as_bool).unwrap_or(false)
}

/// Bezeichnung eines Befehls, wie sie im Menüband steht.
fn label(cmd: &str) -> &str {
    find_command(cmd).map_or(cmd, |c| c.label)
}

fn spec(id: &'static str, label: &'static str, params: &'static str, run: fn(&mut Session, &Json) -> Result<Json>) -> CommandSpec {
    CommandSpec { id, label, menu: &["Ansicht", "Makros"], shortcut: None, params, enabled: always, undoable: false, run }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        spec("macro.list", "Makros auflisten", "{} – {macros: [{name, steps: [{cmd, at?, params}]}], recording: null|{steps, skipped}}", |s, _| {
            let rec = s.recorder.as_ref().map(|r| json!({"steps": r.len(), "skipped": r.skipped()}));
            Ok(json!({"macros": load(&path()?)?, "recording": rec}))
        }),
        spec("macro.record", "Makro aufzeichnen", "{} – ab jetzt jede Änderung aufzeichnen, bis macro.stop oder macro.discard", |s, _| {
            if s.recorder.is_some() {
                return Err("Es wird schon ein Makro aufgezeichnet".into());
            }
            s.recorder = Some(Recorder::new(s.sel));
            Ok(json!({"recording": true}))
        }),
        spec("macro.stop", "Aufnahme beenden", "{name: string, replace?: bool (vorhandenes mit diesem Namen ersetzen)} – Aufnahme beenden und speichern", |s, p| {
            let rec = s.recorder.as_ref().ok_or("Es wird gerade kein Makro aufgezeichnet")?;
            let m = save(&path()?, need(p, "name")?, rec.steps(), replace(p))?;
            let skipped = rec.skipped();
            s.recorder = None;
            Ok(json!({"name": m.name, "steps": m.steps.len(), "skipped": skipped}))
        }),
        spec("macro.discard", "Aufnahme verwerfen", "{} – Aufnahme beenden, ohne zu speichern; die Map bleibt, wie sie ist", |s, _| {
            s.recorder.take().ok_or("Es wird gerade kein Makro aufgezeichnet")?;
            Ok(json!({"recording": false}))
        }),
        spec(
            "macro.save",
            "Makro speichern",
            "{name: string, steps: [{cmd: Befehl, at?: {up?: Ebenen hinauf, shift?: Nachbarn weiter (negativ: zurück), down?: [0-basierte Unterpunkte]}, params?: {…}}], replace?: bool} – `at` führt vom Thema des vorigen Schritts (nach dem Anlegen: vom neuen) zu dem dieses Schritts; auch Themen in `params` als {\"at\": {…}}",
            |_, p| {
                let steps: Vec<Step> = serde_json::from_value(p.get("steps").cloned().ok_or("`steps` fehlt")?).map_err(|e| format!("steps: {e}"))?;
                let m = save(&path()?, need(p, "name")?, steps, replace(p))?;
                Ok(json!({"name": m.name, "steps": m.steps.len()}))
            },
        ),
        spec("macro.rename", "Makro umbenennen", "{name: string, to: neuer Name}", |_, p| {
            let m = rename(&path()?, need(p, "name")?, need(p, "to")?)?;
            Ok(json!({"name": m.name}))
        }),
        spec("macro.delete", "Makro löschen", "{name: string}", |_, p| {
            let name = need(p, "name")?;
            delete(&path()?, name)?;
            Ok(json!({"deleted": name}))
        }),
        CommandSpec {
            id: "macro.run",
            label: "Makro ausführen",
            menu: &["Ansicht", "Makros"],
            shortcut: None,
            params: "{name: string, id|path|find?: Thema, ids?: [id|path] (nacheinander auf jedes)} – ein Rückgängig-Schritt; geht ein Schritt nicht, bleibt die Map unverändert",
            enabled: always,
            undoable: true,
            run: play::command,
        },
    ]
}

#[cfg(test)]
mod tests;
