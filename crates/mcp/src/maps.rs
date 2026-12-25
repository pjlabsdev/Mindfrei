//! Mehrere Mindmaps zugleich: Eine ist gewählt, ihr gelten alle Werkzeuge, die übrigen warten.

use super::{json, n, tool, Server, Session, Value};

pub(super) const KEEP: &str = "true: die bisherige Mindmap bleibt daneben offen (siehe list_maps, switch_map)";

/// Nummern der offenen Mindmaps. Sie bleiben gleich, solange eine Mindmap offen ist.
pub(super) struct Maps {
    current: u64,
    next: u64,
    /// offen, aber nicht gewählt, in der Reihenfolge ihrer Nummern
    waiting: Vec<(u64, Session)>,
}

impl Default for Maps {
    fn default() -> Self {
        Maps { current: 1, next: 2, waiting: Vec::new() }
    }
}

impl Maps {
    fn put(&mut self, id: u64, s: Session) {
        let at = self.waiting.partition_point(|w| w.0 < id);
        self.waiting.insert(at, (id, s));
    }

    fn take(&mut self, id: u64) -> Option<Session> {
        let at = self.waiting.iter().position(|w| w.0 == id)?;
        Some(self.waiting.remove(at).1)
    }
}

/// Diese Werkzeuge führen keinen Befehl aus; der Grund des vorigen gehört nicht in ihre Antwort.
pub(super) fn is_tool(name: &str) -> bool {
    matches!(name, "list_maps" | "switch_map" | "close_map")
}

pub(super) fn tools() -> Vec<Value> {
    let map = |desc: &str| {
        let mut p = serde_json::Map::new();
        p.insert("map".into(), n(desc));
        p
    };
    let mut close = map("Nummer aus list_maps; ohne Angabe die gewählte");
    close.insert("discard".into(), json!({"type": "boolean", "description": "Auch schließen, wenn Änderungen nicht gespeichert sind – sie gehen verloren"}));
    vec![
        tool("list_maps", "Offene Mindmaps", "Alle offenen Mindmaps mit Nummer, Titel, Datei, ungespeicherten Änderungen und welche gewählt ist.", serde_json::Map::new(), &[], true),
        tool("switch_map", "Mindmap wechseln", "Wählt eine offene Mindmap; danach gelten ihr alle Werkzeuge.", map("Nummer aus list_maps"), &["map"], false),
        tool("close_map", "Mindmap schließen", "Schließt eine offene Mindmap. Mit ungespeicherten Änderungen kommt ein Fehler, außer mit `discard`. War sie gewählt, ist es danach die mit der nächstkleineren Nummer.", close, &[], false),
    ]
}

fn wanted(a: &Value) -> Result<Option<u64>, String> {
    match a.get("map") {
        None => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or_else(|| "`map` ist keine Nummer aus list_maps".into()),
    }
}

impl Server {
    /// Mindmap öffnen oder neu beginnen; mit `keep` neben der bisherigen.
    pub(super) fn begin(&mut self, cmd: &str, p: Value, a: &Value) -> Result<Value, String> {
        if a.get("keep").and_then(Value::as_bool) != Some(true) {
            return self.exec(cmd, p);
        }
        // erst öffnen: Scheitert es, bleibt alles, wie es ist
        let mut new = Session::default();
        let mut r = new.execute_headless(cmd, p)?;
        let id = self.maps.next;
        self.maps.next += 1;
        self.choose(id, new);
        if let Some(o) = r.as_object_mut() {
            o.insert("map".into(), json!(id));
        }
        Ok(r)
    }

    fn choose(&mut self, id: u64, s: Session) {
        let before = std::mem::replace(&mut self.session, s);
        self.maps.put(self.maps.current, before);
        self.maps.current = id;
    }

    fn unknown(&self, id: u64) -> String {
        let mut open: Vec<u64> = self.maps.waiting.iter().map(|w| w.0).chain([self.maps.current]).collect();
        open.sort_unstable();
        format!("Mindmap {id} ist nicht offen. Offen: {}", open.iter().map(u64::to_string).collect::<Vec<_>>().join(", "))
    }

    fn about(&self, id: u64, s: &Session) -> Value {
        json!({
            "map": id,
            "title": s.map.nodes[s.map.root].text,
            "path": s.path.as_ref().map(|p| p.to_string_lossy()),
            "unsaved": s.dirty,
            "current": id == self.maps.current,
        })
    }

    pub(super) fn list_maps(&self) -> Value {
        let mut all: Vec<(u64, &Session)> = self.maps.waiting.iter().map(|w| (w.0, &w.1)).chain([(self.maps.current, &self.session)]).collect();
        all.sort_unstable_by_key(|m| m.0);
        all.iter().map(|(id, s)| self.about(*id, s)).collect()
    }

    pub(super) fn switch_map(&mut self, a: &Value) -> Result<Value, String> {
        let id = wanted(a)?.ok_or("`map` fehlt")?;
        if id != self.maps.current {
            let s = self.maps.take(id).ok_or_else(|| self.unknown(id))?;
            self.choose(id, s);
        }
        Ok(self.about(id, &self.session))
    }

    pub(super) fn close_map(&mut self, a: &Value) -> Result<Value, String> {
        let id = wanted(a)?.unwrap_or(self.maps.current);
        let s = if id == self.maps.current { &self.session } else { self.maps.waiting.iter().find(|w| w.0 == id).map(|w| &w.1).ok_or_else(|| self.unknown(id))? };
        if self.maps.waiting.is_empty() {
            return Err("Das ist die einzige offene Mindmap. open_map oder new_map ersetzt sie.".into());
        }
        if s.dirty && a.get("discard").and_then(Value::as_bool) != Some(true) {
            return Err("Die Mindmap hat ungespeicherte Änderungen: zuerst save_map, oder mit `discard: true` verwerfen".into());
        }
        if id == self.maps.current {
            let at = self.maps.waiting.partition_point(|w| w.0 < id).saturating_sub(1);
            let (next, s) = self.maps.waiting.remove(at);
            self.session = s;
            self.maps.current = next;
        } else {
            self.maps.take(id);
        }
        Ok(json!({"closed": id, "current": self.maps.current}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_maps_stay_open() {
        let mut srv = Server::new(Session::default());
        srv.call_tool("new_map", &json!({"title": "Eins"})).unwrap();
        assert_eq!(srv.list_maps().as_array().unwrap().len(), 1, "ohne `keep` ersetzt sie die bisherige");
        srv.call_tool("add_node", &json!({"text": "in Eins"})).unwrap();
        let r = srv.call_tool("new_map", &json!({"title": "Zwei", "keep": true})).unwrap();
        assert_eq!(r["map"], 2);
        srv.call_tool("add_node", &json!({"text": "in Zwei"})).unwrap();
        let l = srv.call_tool("list_maps", &json!({})).unwrap();
        assert_eq!((&l[0]["title"], &l[0]["current"], &l[1]["title"], &l[1]["current"]), (&json!("Eins"), &json!(false), &json!("Zwei"), &json!(true)));

        // jede behält Inhalt und Verlauf
        srv.call_tool("switch_map", &json!({"map": 1})).unwrap();
        assert_eq!(srv.call_tool("read_map", &json!({})).unwrap()["children"][0]["text"], "in Eins");
        srv.call_tool("undo", &json!({})).unwrap();
        srv.call_tool("switch_map", &json!({"map": 2})).unwrap();
        assert_eq!(srv.call_tool("read_map", &json!({})).unwrap()["children"][0]["text"], "in Zwei");
    }

    #[test]
    fn closing_never_loses_changes_silently() {
        let mut srv = Server::new(Session::default());
        assert!(srv.call_tool("close_map", &json!({})).unwrap_err().contains("einzige"));
        srv.call_tool("new_map", &json!({"title": "Zwei", "keep": true})).unwrap();
        srv.call_tool("add_node", &json!({"text": "A"})).unwrap();
        assert!(srv.call_tool("close_map", &json!({})).unwrap_err().contains("ungespeicherte"));
        assert_eq!(srv.call_tool("close_map", &json!({"discard": true})).unwrap(), json!({"closed": 2, "current": 1}));
        assert!(srv.call_tool("switch_map", &json!({"map": 2})).unwrap_err().contains("Offen: 1"));
        // eine Datei, die es nicht gibt, lässt alles, wie es ist; Nummern kommen nicht wieder
        assert!(srv.call_tool("open_map", &json!({"path": "/gibt/es/nicht.mm", "keep": true})).is_err());
        assert_eq!(srv.list_maps().as_array().unwrap().len(), 1);
        assert_eq!(srv.call_tool("new_map", &json!({"keep": true})).unwrap()["map"], 3);
    }
}
