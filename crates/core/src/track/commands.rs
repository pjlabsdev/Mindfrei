//! Befehle: Aufzeichnung schalten, Änderungen auflisten, annehmen und ablehnen.

use super::*;
use crate::engine::{always, cmd, str_param, CommandSpec, Result, Session};
use serde_json::json;

const NONE_HERE: &str = "an diesem Punkt gibt es keine offenen Änderungen";
const NONE_OPEN: &str = "es gibt keine offenen Änderungen";

fn has_any(s: &Session, _: NodeId) -> Result<()> {
    (s.map.has_changes() || s.map.changes_elsewhere() > 0).then_some(()).ok_or_else(|| NONE_OPEN.into())
}

impl Map {
    /// Der Punkt, an dem das hier Sichtbare zu entscheiden ist: er selbst oder, wenn er in einem
    /// gelöschten Ast liegt, dessen oberster Punkt.
    pub fn decided_at(&self, id: NodeId) -> Option<NodeId> {
        if !self.nodes[id].changes.is_empty() {
            return Some(id);
        }
        std::iter::successors(self.nodes[id].parent, |&p| self.nodes[p].parent).find(|&p| self.nodes[p].has_change(Kind::Delete))
    }

    /// Warum sich an diesem Punkt nichts annehmen oder ablehnen lässt.
    pub(crate) fn undecidable(&self, id: NodeId) -> Option<&'static str> {
        if self.nodes[id].locked() {
            return Some(crate::engine::LOCKED);
        }
        self.decided_at(id).is_none().then_some(NONE_HERE)
    }
}

/// Eine Änderung zum Lesen. Der alte Inhalt eingebetteter Bilder wäre zu lang.
fn entry_json(s: &Session, e: &Entry) -> Json {
    let c = &e.change;
    let mut v = json!({"id": e.id, "path": s.path_of(e.id), "index": e.index, "kind": c.kind, "author": c.author, "date": c.date, "text": s.map.nodes[e.id].text});
    if e.below > 0 {
        v["below"] = json!(e.below);
    }
    if !c.field.is_empty() {
        v["field"] = json!(field_label(&c.field));
    }
    let short = |x: &Json| match x.as_str() {
        Some(t) if t.starts_with("data:") => json!("eingebettet"),
        _ => x.clone(),
    };
    match c.kind {
        Kind::Move => v["from"] = json!(c.old.get("from")),
        Kind::Text => v["old"] = json!(c.old_text()),
        Kind::Content | Kind::Format => {
            let pairs = |new: bool| -> Json { c.old.iter().map(|(k, old)| (k.clone(), short(&if new { fields::get(&s.map.nodes[e.id], k) } else { old.clone() }))).collect::<serde_json::Map<_, _>>().into() };
            v["old"] = pairs(false);
            v["new"] = pairs(true);
        }
        Kind::Insert | Kind::Delete => {}
    }
    v
}

/// Entscheidet die genannte Änderung oder ohne `index` alle am Punkt.
fn at_topic(s: &mut Session, p: &Json, v: Verdict) -> Result<Json> {
    let id = s.target(p)?;
    if s.map.nodes[id].locked() {
        return Err(crate::engine::LOCKED.into());
    }
    if let Some(i) = p.get("index").filter(|v| !v.is_null()) {
        let i = i.as_u64().ok_or("`index`: ganze Zahl ab 0")? as usize;
        s.map.decide(id, i, v)?;
        return Ok(json!({"decided": 1}));
    }
    let at = s.map.decided_at(id).ok_or(NONE_HERE)?;
    if at != id {
        let i = s.map.nodes[at].changes.iter().position(|c| c.kind == Kind::Delete).ok_or(NONE_HERE)?;
        s.map.decide(at, i, v)?;
        return Ok(json!({"decided": 1}));
    }
    let mut n = 0;
    // von hinten: So bleiben die Nummern davor gültig
    while let Some(i) = s.map.nodes.get(id).filter(|x| x.alive).and_then(|x| x.changes.len().checked_sub(1)) {
        s.map.decide(id, i, v)?;
        n += 1;
    }
    Ok(json!({"decided": n}))
}

/// Entscheidet alle Änderungen der Datei oder nur die einer Seite bzw. Person.
fn everywhere(s: &mut Session, p: &Json, v: Verdict) -> Result<Json> {
    let here = match str_param(p, "pages") {
        None | Some("all") => false,
        Some("current") => true,
        Some(x) => return Err(format!("unbekannte Seitenauswahl „{x}“ (current, all)")),
    };
    let author = str_param(p, "author");
    let mut locked = 0;
    let mut one = |m: &mut Map| {
        if !m.has_changes() {
            return 0;
        }
        let open = |m: &Map, e: &Entry| author.is_none_or(|a| a == e.change.author) && !m.nodes[e.id].locked();
        let n = m.decide_all(v, &open);
        locked += m.changes().iter().filter(|e| m.nodes[e.id].locked()).count();
        n
    };
    let mut n = one(&mut s.map);
    if !here {
        for page in &mut s.map.pages {
            if page.map.has_changes() {
                n += one(&mut page.map);
            }
        }
    }
    s.fix_selection();
    Ok(json!({"decided": n, "locked": locked}))
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(query "track.set", "Änderungen nachverfolgen", ["Überprüfen", "Nachverfolgung"], Some("Cmd+Shift+E"), "{on?: bool (ohne Angabe umschalten), author?: string (Name an den Änderungen)} – zeichnet ab jetzt jede Änderung an Themen mit Name und Datum auf; Gelöschtes bleibt markiert stehen, bis es angenommen wird. Gilt für alle Seiten und steht in der Datei. Liefert {on}", always, |s, p| {
            let on = p.get("on").and_then(Json::as_bool).unwrap_or(!s.map.tracking());
            if let Some(a) = str_param(p, "author") {
                s.author = a.trim().into();
            }
            if on != s.map.tracking() {
                s.switch_tracking(on);
            }
            Ok(json!({"on": on}))
        }),
        cmd!(query "inspect.changes", "Änderungen auflisten", ["Überprüfen", "Änderungen"], None, "{} – {on: wird aufgezeichnet?, elsewhere: Änderungen auf anderen Seiten, changes: [{id, path, index (für track.accept und track.reject), kind: insert|delete|move|text|content|format, field?, author, date, text, old?, new?, from? (Thema, unter dem der Punkt vorher stand), below? (so viele Unterpunkte gehören dazu)}]}", always, |s, _| {
            let list: Vec<Json> = s.map.changes().iter().map(|e| entry_json(s, e)).collect();
            Ok(json!({"on": s.map.tracking(), "elsewhere": s.map.changes_elsewhere(), "changes": list}))
        }),
        cmd!("track.accept", "Annehmen", ["Überprüfen", "Änderungen"], None, "{id|path|find?, index?: number (aus inspect.changes; ohne: alle Änderungen am Punkt)} – die Änderung bleibt, die Markierung verschwindet; Gelöschtes wird endgültig entfernt", always, |s, p| at_topic(s, p, Verdict::Accept)),
        cmd!("track.reject", "Ablehnen", ["Überprüfen", "Änderungen"], None, "{id|path|find?, index?: number (aus inspect.changes; ohne: alle Änderungen am Punkt)} – stellt den Stand vor der Änderung wieder her", always, |s, p| at_topic(s, p, Verdict::Reject)),
        cmd!("track.acceptAll", "Alle Änderungen annehmen", ["Überprüfen", "Änderungen"], None, "{pages?: \"all\"|\"current\" (Standard all), author?: string (nur von dieser Person)} – liefert {decided, locked: übersprungen, weil das Thema gesperrt ist}", has_any, |s, p| everywhere(s, p, Verdict::Accept)),
        cmd!("track.rejectAll", "Alle Änderungen ablehnen", ["Überprüfen", "Änderungen"], None, "{pages?: \"all\"|\"current\" (Standard all), author?: string (nur von dieser Person)} – wie track.acceptAll, stellt aber überall den alten Stand wieder her", has_any, |s, p| everywhere(s, p, Verdict::Reject)),
    ]
}
