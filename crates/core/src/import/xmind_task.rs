//! Aufgaben aus XMind-Dateien.

use crate::model::{Node, TASK_END, TASK_OWNER, TASK_PROGRESS, TASK_START};

/// Nur der Tag zählt, die Uhrzeit dahinter nicht.
fn day(v: &str) -> &str {
    v.trim().split(['T', ' ']).next().unwrap_or_default()
}

/// Trägt eine Angabe ein; ihr Name hängt von der Version von XMind ab.
pub(super) fn set(n: &mut Node, name: &str, v: &str) {
    if v.trim().is_empty() {
        return;
    }
    match name {
        "start" | "start-date" => n.set_attr(TASK_START, Some(day(v))),
        "due" | "end-date" => n.set_attr(TASK_END, Some(day(v))),
        "assignee" | "assigned-to" => n.set_attr(TASK_OWNER, Some(v.trim())),
        "progress" => {
            if let Ok(p) = v.trim().parse::<f64>() {
                n.set_attr(TASK_PROGRESS, Some(&((p * 100.0).round().clamp(0.0, 100.0) as i64).to_string()));
            }
        }
        "status" if v == "done" && n.attr(TASK_PROGRESS).is_none() => n.set_attr(TASK_PROGRESS, Some("100")),
        _ => {}
    }
}

/// Aufgabe aus der Erweiterung eines Themas: seit 2023 ein Objekt, davor eine Liste aus Name und Inhalt.
pub(super) fn read(n: &mut Node, extension: &serde_json::Value) {
    if !matches!(extension["provider"].as_str(), Some("org.xmind.ui.task" | "org.xmind.ui.taskInfo")) {
        return;
    }
    let text = |v: &serde_json::Value| v.as_str().map(String::from).or_else(|| v.as_f64().map(|f| f.to_string()));
    let c = &extension["content"];
    let object = c.as_object().into_iter().flatten().map(|(k, v)| (k.as_str(), v));
    let list = c.as_array().into_iter().flatten().filter_map(|e| Some((e["name"].as_str()?, &e["content"])));
    for (name, v) in object.chain(list) {
        if let Some(v) = text(v) {
            set(n, name, &v);
        }
    }
}
