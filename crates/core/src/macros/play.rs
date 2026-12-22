//! Abspielen: das ganze Makro einmal je Thema, alles oder nichts.

use super::*;

/// So viele Schritte führt ein Aufruf höchstens aus (Schritte mal Themen).
const MAX_RUN: usize = 20_000;

pub(super) fn command(s: &mut Session, p: &Json) -> Result<Json> {
    if s.recorder.is_some() {
        return Err("Während der Aufnahme lässt sich kein Makro abspielen".into());
    }
    let name = need(p, "name")?;
    let m = store::find(&load(&path()?)?, name)?;
    let starts = match p.get("ids").and_then(Json::as_array) {
        Some(list) => list.iter().map(|v| s.node_ref(Some(v))).collect::<Result<Vec<_>>>()?,
        None => vec![s.target(p)?],
    };
    if starts.is_empty() {
        return Err("Kein Thema ausgewählt".into());
    }
    if m.steps.len().saturating_mul(starts.len()) > MAX_RUN {
        return Err(format!("Das Makro ist zu lang für so viele Themen (höchstens {MAX_RUN} Schritte)"));
    }
    let (requests, quiet) = (s.ui_requests.len(), std::mem::replace(&mut s.quiet, true));
    let ran = run(s, &m.steps, &starts);
    s.quiet = quiet;
    // „Text bearbeiten“ und Dateifenster gehören nicht zu einem Makro
    s.ui_requests.truncate(requests);
    let (focus, topics) = ran?;
    s.sel = focus;
    Ok(json!({"id": focus, "name": m.name, "steps": m.steps.len(), "topics": topics}))
}

fn run(s: &mut Session, steps: &[Step], starts: &[NodeId]) -> Result<(NodeId, usize)> {
    let (mut focus, mut topics) = (s.sel, 0);
    for &start in starts {
        // ein früherer Durchgang kann das Thema gelöscht haben
        if !s.map.nodes[start].alive {
            continue;
        }
        focus = start;
        topics += 1;
        for (i, step) in steps.iter().enumerate() {
            let fail = |e: String| format!("Schritt {} ({}) geht hier nicht: {e}", i + 1, label(&step.cmd));
            focus = one(s, step, focus).map_err(fail)?;
        }
    }
    Ok((focus, topics))
}

/// Ein Schritt; Ergebnis: Thema für den nächsten.
fn one(s: &mut Session, step: &Step, focus: NodeId) -> Result<NodeId> {
    if !allowed(&step.cmd) {
        return Err("in einem Makro nicht erlaubt".into());
    }
    let target = step.at.follow(&s.map, focus).ok_or("das Thema dafür fehlt")?;
    let mut p = if step.params.is_null() { json!({}) } else { step.params.clone() };
    let o = p.as_object_mut().ok_or("ungültige Parameter")?;
    for key in topic_params(&step.cmd).iter().chain(&["id"]) {
        if let Some(v) = o.get_mut(*key) {
            *v = resolve(&s.map, focus, v)?;
        }
    }
    if let Some(list) = o.get_mut("ids").and_then(Json::as_array_mut) {
        for v in list {
            *v = resolve(&s.map, focus, v)?;
        }
    }
    let named = ["path", "find"].iter().any(|k| o.contains_key(*k));
    if !for_map(&step.cmd) && !named {
        o.insert("id".into(), json!(target));
    }
    s.sel = target;
    let target = s.target(&p).unwrap_or(target);
    let parent = s.map.nodes[target].parent;
    // die Meldung beginnt mit der id des Befehls, die sagt hier niemandem etwas
    let out = s.execute(&step.cmd, p).map_err(|e| e.strip_prefix(&format!("{}: ", step.cmd)).map(str::to_string).unwrap_or(e))?;
    Ok(next_focus(&s.map, &step.cmd, &out, focus, target, parent))
}

/// `{"at": Weg}` → id; alles andere bleibt, wie es ist.
fn resolve(map: &Map, focus: NodeId, v: &Json) -> Result<Json> {
    match v.get("at") {
        Some(way) => {
            let way: Way = serde_json::from_value(way.clone()).map_err(|e| e.to_string())?;
            Ok(json!(way.follow(map, focus).ok_or("ein anderes Thema dafür fehlt")?))
        }
        None => Ok(v.clone()),
    }
}
