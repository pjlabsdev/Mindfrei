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
    let requests = s.ui_requests.len();
    // gilt bis zum Ende dieses Befehls, danach stellt `execute` den alten Zustand her
    (s.quiet, s.bundled) = (true, true);
    let ran = run(s, &m.steps, &starts);
    // „Text bearbeiten“ und Dateifenster gehören nicht zu einem Makro
    s.ui_requests.truncate(requests);
    let (focus, topics) = ran?;
    s.sel = focus;
    Ok(json!({"id": focus, "name": m.name, "steps": m.steps.len(), "topics": topics}))
}

fn run(s: &mut Session, steps: &[Step], starts: &[NodeId]) -> Result<(NodeId, usize)> {
    let (mut focus, mut topics) = (s.sel, 0);
    let page = (s.map.page_index, s.map.page_count());
    for &start in starts {
        // die Nummern der Themen gelten nur auf ihrer Seite
        if (s.map.page_index, s.map.page_count()) != page {
            return Err("Das Makro wechselt die Seite und geht deshalb nur für ein Thema auf einmal".into());
        }
        // ein früherer Durchgang kann das Thema gelöscht haben
        if !s.map.nodes.get(start).is_some_and(|n| n.alive) {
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
pub(super) fn one(s: &mut Session, step: &Step, focus: NodeId) -> Result<NodeId> {
    if !allowed(&step.cmd) {
        return Err("in einem Makro nicht erlaubt".into());
    }
    let target = step.at.follow(&s.map, focus).ok_or("das Thema dafür fehlt")?;
    let mut p = if step.params.is_null() { json!({}) } else { step.params.clone() };
    let o = p.as_object_mut().ok_or("ungültige Parameter")?;
    refs::to_numbers(&s.map, &step.cmd, focus, o)?;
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
