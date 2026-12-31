//! Werte nachverfolgter Angaben zum Lesen: gespeichert sind Kennungen, Schlüssel und kodierte
//! Dateien, die Karte im Überarbeitungsbereich nennt Themen, Titel und Namen.

use super::*;
use crate::i18n::{date, tr};
use mindfrei_core::model::{P_AFTER, P_ATTACH, P_MILESTONE};
use mindfrei_core::sources::{Cite, Library, P_CITE};

/// Länger ist kein Wert zum Lesen mehr (eingebettete Bilder).
const LONG: usize = 400;

impl Mindfrei {
    /// Wert des Felds `field`, wie ihn die Oberfläche sonst zeigt; `None`, wenn er dafür nicht taugt
    /// (Bilder, Tabellen).
    pub(super) fn readable(&self, field: &str, v: &serde_json::Value) -> Option<String> {
        let s = match v {
            serde_json::Value::Null if field.ends_with(P_MILESTONE) => "",
            serde_json::Value::Null => return Some(String::new()),
            serde_json::Value::String(s) => s.as_str(),
            serde_json::Value::Bool(_) | serde_json::Value::Number(_) => return Some(v.to_string()),
            _ => return None,
        };
        let map = &self.s.map;
        // was es nicht mehr gibt, hat auch keinen Namen mehr
        let topic = |uid: &str| map.topic_by_uid(uid).and_then(|(page, id)| Some(pane::first_line(&map.page(page)?.nodes[id].text))).unwrap_or_else(|| tr("(fehlt)").to_string());
        let list = |names: Vec<String>| Some(names.join(", "));
        match field.strip_prefix("prop:") {
            Some(P_ATTACH) => list(s.split('|').filter_map(|e| e.split_once(':')).map(|e| e.0.to_string()).collect()),
            Some(P_AFTER) => list(s.split_whitespace().map(|e| topic(e.split('@').next().unwrap_or(e))).collect()),
            Some(P_MILESTONE) => Some(tr(if s == "true" { "Ja" } else { "Nein" }).into()),
            Some(P_CITE) => {
                let lib = Library::of(map);
                let cites: Vec<Cite> = serde_json::from_str(s).ok()?;
                list(cites.iter().map(|c| lib.get(&c.key).map_or(&c.key, |s| &s.title).clone()).collect())
            }
            _ if s.starts_with("data:") || s.len() >= LONG => None,
            _ if field == "link" && s.starts_with('#') => Some(topic(&s[1..])),
            _ => Some(date(s)),
        }
    }
}
