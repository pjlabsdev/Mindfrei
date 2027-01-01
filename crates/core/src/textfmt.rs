//! Größe, fett, kursiv und unterstrichen für Texte neben den Punkten: Zusammenfassung, Callout und
//! Beschriftung einer Beziehung.

use crate::engine::*;
use crate::model::{Arrow, Node, FONT_PT_MAX, FONT_PT_MIN};
use serde_json::{json, Value as Json};

pub const P_SUMMARY_FMT: &str = "MINDFREI_SUMMARY_FMT";
pub const P_CALLOUT_FMT: &str = "MINDFREI_CALLOUT_FMT";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TextFmt {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    /// eigene Schriftgröße in Zehntelpunkt; None = Standard der Beschriftung
    pub size: Option<u16>,
}

/// Schriftgröße in Punkt ohne eigene Angabe
pub const SUMMARY_PT: f32 = 13.0;
pub const CALLOUT_PT: f32 = 12.5;
pub const ARROW_PT: f32 = 12.0;

/// Standardgröße für den Namen aus `text.format` (summary, callout, arrow).
pub fn default_pt(part: &str) -> f32 {
    match part {
        "summary" => SUMMARY_PT,
        "callout" => CALLOUT_PT,
        _ => ARROW_PT,
    }
}

fn tenths(pt: f32) -> Option<u16> {
    (FONT_PT_MIN..=FONT_PT_MAX).contains(&pt).then(|| (pt * 10.0).round() as u16)
}

impl TextFmt {
    /// Buchstaben b, i und u, „-“ = nichts davon; dahinter die eigene Größe („b18.5“).
    pub fn decode(s: &str) -> TextFmt {
        let size: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.').collect();
        TextFmt { bold: s.contains('b'), italic: s.contains('i'), underline: s.contains('u'), size: size.parse().ok().and_then(tenths) }
    }
    pub fn encode(self) -> String {
        let s: String = [(self.bold, 'b'), (self.italic, 'i'), (self.underline, 'u')].into_iter().filter(|x| x.0).map(|x| x.1).collect();
        let s = if s.is_empty() { "-".into() } else { s };
        self.size.map_or(s.clone(), |t| format!("{s}{}", f32::from(t) / 10.0))
    }
    /// Schriftgröße in Punkt; `default` = Größe ohne eigene Angabe.
    pub fn pt(self, default: f32) -> f32 {
        self.size.map_or(default, |t| f32::from(t) / 10.0)
    }
    /// Text für die Datei; None, wenn es der Standard ist.
    fn stored(self, default: TextFmt) -> Option<String> {
        (self != default).then(|| self.encode())
    }
    /// Format für Befehle und MCP; `default` wie bei [`TextFmt::pt`].
    pub fn json(self, default: f32) -> Json {
        json!({"bold": self.bold, "italic": self.italic, "underline": self.underline, "size": (f64::from(self.pt(default)) * 10.0).round() / 10.0})
    }
    fn apply(&mut self, p: &Json, default: f32) -> Result<()> {
        for (key, v) in [("bold", &mut self.bold), ("italic", &mut self.italic), ("underline", &mut self.underline)] {
            if let Some(b) = p.get(key).and_then(Json::as_bool) {
                *v = b;
            }
        }
        match p.get("size") {
            None => {}
            Some(Json::Null) => self.size = None,
            Some(v) => {
                let t = v.as_f64().and_then(|v| tenths(v as f32)).ok_or("size: Zahl von 1 bis 400 oder null")?;
                self.size = Some(t).filter(|t| Some(*t) != tenths(default));
            }
        }
        Ok(())
    }
}

const BOLD: TextFmt = TextFmt { bold: true, italic: false, underline: false, size: None };
const PLAIN: TextFmt = TextFmt { bold: false, italic: false, underline: false, size: None };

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
        params: "{part: summary|callout|arrow, id|path|find? (Punkt der Zusammenfassung bzw. des Callouts), index?: number (Beziehung), bold?: bool, italic?: bool, underline?: bool, size?: 1–400 (Schriftgröße in Punkt) | null (Standard)}",
        enabled: always,
        undoable: true,
        run: |s, p| {
            let part = p.get("part").and_then(Json::as_str).unwrap_or_default();
            let fmt = match part {
                "arrow" => {
                    let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
                    let a = s.map.arrows.get_mut(i).ok_or("keine solche Beziehung")?;
                    let mut l = crate::look::ArrowLook::of(a);
                    l.text.apply(p, default_pt(part))?;
                    a.look = (l != crate::look::ArrowLook::default()).then(|| l.encode());
                    l.text
                }
                "summary" | "callout" => {
                    let id = s.target(p)?;
                    let n = &mut s.map.nodes[id];
                    if n.locked() {
                        return Err(crate::engine::LOCKED.into());
                    }
                    let (key, default, mut f) = if part == "summary" { (P_SUMMARY_FMT, BOLD, summary(n)) } else { (P_CALLOUT_FMT, PLAIN, callout(n)) };
                    f.apply(p, default_pt(part))?;
                    n.set_prop(key, f.stored(default).as_deref());
                    f
                }
                _ => return Err("part: summary, callout oder arrow".into()),
            };
            Ok(fmt.json(default_pt(part)))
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

    #[test]
    fn size_is_saved_and_makes_room() {
        let mut s = Session::new(crate::model::Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("node.addChild", json!({"text": "B"})).unwrap();
        let b = s.sel;
        s.execute("node.summary", json!({"id": a, "text": "Fazit"})).unwrap();
        s.execute("node.callout", json!({"id": b, "text": "Hinweis"})).unwrap();
        s.execute("arrow.add", json!({"from": a, "to": b, "label": "x"})).unwrap();
        for p in [json!({"part": "summary", "id": a, "size": 26}), json!({"part": "callout", "id": b, "size": 18.5}), json!({"part": "arrow", "index": 0, "size": 9})] {
            s.execute("text.format", p).unwrap();
        }
        for bad in [json!(0), json!(401), json!("groß")] {
            assert!(s.execute("text.format", json!({"part": "callout", "id": b, "size": bad})).is_err());
        }
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        let na = &m.nodes[m.nodes[m.root].children[0]];
        assert_eq!((summary(na).encode().as_str(), summary(na).pt(SUMMARY_PT)), ("b26", 26.0));
        assert_eq!(callout(&m.nodes[na.children[0]]).encode(), "-18.5");
        assert_eq!(arrow(&m.arrows[0]).pt(ARROW_PT), 9.0);
        // fett ändern behält die Größe; Standardgröße und null speichern nichts
        s.execute("text.format", json!({"part": "summary", "id": a, "bold": false})).unwrap();
        assert_eq!(summary(&s.map.nodes[a]).pt(SUMMARY_PT), 26.0);
        s.execute("text.format", json!({"part": "summary", "id": a, "bold": true, "size": 13})).unwrap();
        s.execute("text.format", json!({"part": "callout", "id": b, "size": null})).unwrap();
        assert_eq!((s.map.nodes[a].prop(P_SUMMARY_FMT), s.map.nodes[b].prop(P_CALLOUT_FMT)), (None, None));
    }
}

/// So viele Zeichen stehen höchstens in einer Zeile einer Beschriftung; breite (Chinesisch, Japanisch) zählen doppelt.
const LINE_CHARS: usize = 40;

/// Zeilen einer Beschriftung (Sprechblase, Zusammenfassung, Beziehung): eigene Umbrüche bleiben, lange
/// Zeilen brechen an Wörtern um. Nach Zeichen gezählt, damit Anordnung und Zeichnung dieselben Zeilen haben.
pub fn label_lines(text: &str) -> Vec<String> {
    let size = |c: char| if c >= '\u{1100}' { 2 } else { 1 };
    let mut out = Vec::new();
    for line in text.lines() {
        if line.chars().map(size).sum::<usize>() <= LINE_CHARS {
            out.push(line.to_string());
            continue;
        }
        // `cut`: wo das letzte Wort dieser Zeile endet, `next`: wo das nächste beginnt
        let (mut start, mut used, mut cut) = (0, 0, None::<(usize, usize)>);
        for (i, c) in line.char_indices() {
            if c == ' ' && i > start {
                cut = Some((i, i + 1));
            } else if used + size(c) > LINE_CHARS && i > start && !sticks(c) {
                let (end, next) = cut.take().unwrap_or((i, i));
                out.push(line[start..end].trim_end().to_string());
                start = next;
                used = line[start..i].chars().map(size).sum();
            }
            used += size(c);
        }
        out.push(line[start..].trim_end().to_string());
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Gehört zum Zeichen davor und kommt nie an den Anfang einer Zeile.
fn sticks(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36F}' | '\u{200D}' | '\u{FE0E}' | '\u{FE0F}' | '\u{20E3}' | '\u{1F3FB}'..='\u{1F3FF}')
}

#[cfg(test)]
mod line_tests {
    use super::label_lines;

    #[test]
    fn long_labels_break_at_words() {
        assert_eq!(label_lines("kurz"), ["kurz"]);
        assert_eq!(label_lines(""), [""]);
        assert_eq!(label_lines("eins\n\nzwei"), ["eins", "", "zwei"]);
        let text = "Dreidimensionale Werkstattzeichnung mit ausführlicher Beschreibung und allen Angaben";
        let lines = label_lines(text);
        assert!(lines.len() == 3 && lines.iter().all(|l| l.chars().count() <= 40), "{lines:?}");
        assert_eq!(lines.join(" "), text);
        // ohne Leerzeichen: nichts geht verloren
        let word = "Donaudampfschifffahrt".repeat(5);
        assert_eq!(label_lines(&word).concat(), word);
        let wide = "日本語".repeat(20);
        let lines = label_lines(&wide);
        assert!(lines.iter().all(|l| l.chars().count() <= 20) && lines.concat() == wide, "{lines:?}");
    }
}
