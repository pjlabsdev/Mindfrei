//! Formatvorlagen für Punkte wie in Word: Eine Vorlage setzt Schrift, Größe, Farben und Rahmen auf
//! einmal. Schriftart, Ausrichtung, Form und Inhalt bleiben, wie sie sind.

use crate::engine::{always, cmd, CommandSpec};
use crate::model::{Node, P_BORDER};
use serde_json::{json, Value as Json};

/// Eine Formatvorlage. `None` bei Größe und Farben heißt: wie das Design der Map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TopicStyle {
    pub id: &'static str,
    /// deutscher Name, Schlüssel für die Übersetzung
    pub name: &'static str,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub scale: Option<f32>,
    pub text: Option<&'static str>,
    pub fill: Option<&'static str>,
    pub border: Option<&'static str>,
}

const PLAIN: TopicStyle = TopicStyle { id: "standard", name: "Standard", bold: false, italic: false, strike: false, scale: None, text: None, fill: None, border: None };

/// Die Vorlagen in der Reihenfolge des Katalogs. Schriftfarben ohne Füllung sind auf heller und auf
/// dunkler Arbeitsfläche lesbar; auf einer Füllung wählt die Map die Schriftfarbe selbst.
pub const STYLES: [TopicStyle; 10] = [
    PLAIN,
    TopicStyle { id: "title", name: "Titel", bold: true, scale: Some(1.8), ..PLAIN },
    TopicStyle { id: "heading", name: "Überschrift", bold: true, scale: Some(1.3), text: Some("#3b82c4"), ..PLAIN },
    TopicStyle { id: "highlight", name: "Markiert", bold: true, fill: Some("#ffe699"), ..PLAIN },
    TopicStyle { id: "important", name: "Wichtig", bold: true, fill: Some("#c43e3e"), ..PLAIN },
    TopicStyle { id: "idea", name: "Idee", fill: Some("#cfe8c6"), ..PLAIN },
    TopicStyle { id: "question", name: "Frage", italic: true, fill: Some("#cfe2f7"), ..PLAIN },
    TopicStyle { id: "quote", name: "Zitat", italic: true, text: Some("#808080"), ..PLAIN },
    TopicStyle { id: "framed", name: "Eingerahmt", border: Some("color=#3b82c4;width=2"), ..PLAIN },
    TopicStyle { id: "done", name: "Erledigt", strike: true, text: Some("#808080"), ..PLAIN },
];

/// Welche Vorlage der Punkt gerade zeigt; `None`, wenn er von Hand anders formatiert ist.
pub fn current(n: &Node) -> Option<&'static TopicStyle> {
    if n.underline || n.not_bold || crate::look::caps(n).is_some() || n.prop(crate::model::P_STRIKE).is_some() || crate::look::letter_spacing(n) != 0.0 {
        return None;
    }
    let same = |a: Option<&str>, b: Option<&str>| a.map(str::to_lowercase).as_deref() == b;
    STYLES.iter().find(|s| {
        (s.bold, s.italic, s.strike) == (n.bold, n.italic, n.strike)
            && (s.scale.unwrap_or(1.0) - n.font_scale.unwrap_or(1.0)).abs() < 0.005
            && same(n.text_color.as_deref(), s.text)
            && same(n.background.as_deref(), s.fill)
            && same(n.prop(P_BORDER), s.border)
    })
}

/// Setzt die Vorlage; alles, was sie nicht nennt, geht auf das Design der Map zurück.
fn apply(n: &mut Node, s: &TopicStyle) {
    (n.bold, n.not_bold, n.italic) = (s.bold, false, s.italic);
    crate::look::set_strike(n, s.strike.then_some(crate::look::Strike::Single));
    crate::look::set_caps(n, None);
    crate::look::set_underline(n, None);
    crate::look::set_letter_spacing(n, 0.0);
    n.font_scale = s.scale;
    n.text_color = s.text.map(String::from);
    n.background = s.fill.map(String::from);
    n.set_prop(P_BORDER, s.border);
}

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "format.style",
        "Formatvorlage",
        ["Start", "Formatvorlagen"],
        None,
        "{id|path|find?, style: standard|title|heading|highlight|important|idea|question|quote|framed|done} – setzt Fett, Kursiv, Durchgestrichen, Größe, Textfarbe, Füllung und Rahmen; Schriftart, Ausrichtung und Form bleiben",
        always,
        |s, p| {
            let id = s.target(p)?;
            let name = p.get("style").and_then(Json::as_str).ok_or("`style` fehlt")?;
            let style = STYLES.iter().find(|x| x.id == name).ok_or_else(|| {
                let known: Vec<_> = STYLES.iter().map(|x| x.id).collect();
                format!("unbekannte Formatvorlage „{name}“ – bekannt: {}", known.join(", "))
            })?;
            apply(&mut s.map.nodes[id], style);
            Ok(json!({"style": style.id}))
        }
    )]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Session;
    use crate::model::Map;

    #[test]
    fn every_style_is_recognised_saved_and_replaced() {
        let mut m = Map::new("Mitte");
        let a = m.add_child(m.root, "A");
        let mut s = Session::new(m);
        assert_eq!(current(&s.map.nodes[a]).map(|x| x.id), Some("standard"));
        // von Hand gesetzt, damit jede Vorlage auch aufräumt
        s.execute("node.font", json!({"id": a, "family": "Lato", "align": "right", "underline": true})).unwrap();
        assert_eq!(current(&s.map.nodes[a]), None);
        for st in &STYLES {
            s.execute("node.font", json!({"id": a, "spacing": 2, "caps": "small"})).unwrap();
            s.execute("format.style", json!({"id": a, "style": st.id})).unwrap();
            assert_eq!(current(&s.map.nodes[a]), Some(st));
            let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
            assert_eq!(current(&back.nodes[back.nodes[back.root].children[0]]), Some(st), "gespeichert: {}", st.id);
        }
        let n = &s.map.nodes[a];
        assert_eq!((n.font.as_deref(), n.align.as_deref()), (Some("Lato"), Some("right")));
        s.execute("format.style", json!({"id": a, "style": "standard"})).unwrap();
        assert!(s.map.nodes[a].background.is_none() && s.map.nodes[a].prop(P_BORDER).is_none());
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(current(&s.map.nodes[a]).map(|x| x.id), Some("done"), "ein Schritt je Vorlage");
        assert!(s.execute("format.style", json!({"id": a, "style": "gibtsnicht"})).is_err());
    }
}
