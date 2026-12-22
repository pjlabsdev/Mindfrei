//! Fett, kursiv und unterstrichen für Texte neben den Punkten: Zusammenfassung, Callout und
//! Beschriftung einer Beziehung.

use crate::engine::*;
use crate::model::{Arrow, Node};
use serde_json::{json, Value as Json};

pub const P_SUMMARY_FMT: &str = "MINDFREI_SUMMARY_FMT";
pub const P_CALLOUT_FMT: &str = "MINDFREI_CALLOUT_FMT";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextFmt {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl TextFmt {
    /// Buchstaben b, i und u; „-“ = nichts davon.
    pub fn decode(s: &str) -> TextFmt {
        TextFmt { bold: s.contains('b'), italic: s.contains('i'), underline: s.contains('u') }
    }
    pub fn encode(self) -> String {
        let s: String = [(self.bold, 'b'), (self.italic, 'i'), (self.underline, 'u')].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        if s.is_empty() { "-".into() } else { s }
    }
    /// Text für die Datei; None, wenn es der Standard ist.
    fn stored(self, default: TextFmt) -> Option<String> {
        (self != default).then(|| self.encode())
    }
    fn apply(&mut self, p: &Json) {
        for (key, v) in [("bold", &mut self.bold), ("italic", &mut self.italic), ("underline", &mut self.underline)] {
            if let Some(b) = p.get(key).and_then(Json::as_bool) {
                *v = b;
            }
        }
    }
}

const BOLD: TextFmt = TextFmt { bold: true, italic: false, underline: false };
const PLAIN: TextFmt = TextFmt { bold: false, italic: false, underline: false };

pub fn summary(n: &Node) -> TextFmt {
    n.prop(P_SUMMARY_FMT).map_or(BOLD, TextFmt::decode)
}

pub fn callout(n: &Node) -> TextFmt {
    n.prop(P_CALLOUT_FMT).map_or(PLAIN, TextFmt::decode)
}

pub fn arrow(a: &Arrow) -> TextFmt {
    crate::look::ArrowLook::of(a).text
}

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec {
        id: "text.format",
        label: "Beschriftung formatieren",
        menu: &["Format", "Schrift"],
        shortcut: None,
        params: "{part: summary|callout|arrow, id|path|find? (Punkt der Zusammenfassung bzw. des Callouts), index?: number (Beziehung), bold?: bool, italic?: bool, underline?: bool}",
        enabled: always,
        undoable: true,
        run: |s, p| {
            let part = p.get("part").and_then(Json::as_str).unwrap_or_default();
            let fmt = match part {
                "arrow" => {
                    let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                    let a = s.map.arrows.get_mut(i).ok_or("keine solche Beziehung")?;
                    let mut l = crate::look::ArrowLook::of(a);
                    l.text.apply(p);
                    a.look = (l != crate::look::ArrowLook::default()).then(|| l.encode());
                    l.text
                }
                "summary" | "callout" => {
                    let id = s.target(p)?;
                    let n = &mut s.map.nodes[id];
                    if n.locked() {
                        return Err("text.format: der Punkt ist gesperrt".into());
                    }
                    let (key, default, mut f) = if part == "summary" { (P_SUMMARY_FMT, BOLD, summary(n)) } else { (P_CALLOUT_FMT, PLAIN, callout(n)) };
                    f.apply(p);
                    n.set_prop(key, f.stored(default).as_deref());
                    f
                }
                _ => return Err("part: summary, callout oder arrow".into()),
            };
            Ok(json!({"bold": fmt.bold, "italic": fmt.italic, "underline": fmt.underline}))
        },
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_survive_saving() {
        let mut s = Session::new(crate::model::Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("node.addChild", json!({"text": "B"})).unwrap();
        let b = s.sel;
        s.execute("node.summary", json!({"id": a, "text": "Fazit"})).unwrap();
        s.execute("node.callout", json!({"id": b, "text": "Hinweis"})).unwrap();
        s.execute("arrow.add", json!({"from": a, "to": b, "label": "x"})).unwrap();
        assert!(summary(&s.map.nodes[a]).bold, "Zusammenfassung ist von sich aus fett");
        s.execute("text.format", json!({"part": "summary", "id": a, "bold": false})).unwrap();
        s.execute("text.format", json!({"part": "callout", "id": b, "bold": true, "underline": true})).unwrap();
        s.execute("text.format", json!({"part": "arrow", "index": 0, "italic": true})).unwrap();
        assert!(s.execute("text.format", json!({"part": "arrow", "index": 7})).is_err());
        assert!(s.execute("text.format", json!({"part": "titel"})).is_err());
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let na = &m.nodes[m.nodes[m.root].children[0]];
        assert_eq!(summary(na), PLAIN);
        assert_eq!(callout(&m.nodes[na.children[0]]).encode(), "bu");
        assert_eq!(arrow(&m.arrows[0]).encode(), "i");
        s.execute("text.format", json!({"part": "summary", "id": a, "bold": true})).unwrap();
        assert_eq!(s.map.nodes[a].prop(P_SUMMARY_FMT), None, "Standard wird nicht gespeichert");
    }
}
