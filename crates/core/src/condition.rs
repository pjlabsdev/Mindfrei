//! Bedingungen für Punkte: Filter und Regeln fürs Aussehen fragen damit nach Tag, Symbol,
//! Verantwortlichen, Stand der Aufgabe, Text und Zahlen.

use crate::model::{date_day, Node, COMMENT, TAGS, TASK_END, TASK_KEYS, TASK_OWNER, TASK_PROGRESS, TASK_START};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

/// Stand einer Aufgabe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// noch nicht begonnen
    Open,
    /// zwischen 1 und 99 %
    Started,
    Done,
    /// Ende vorbei und nicht erledigt
    Overdue,
    /// Ende heute oder in den nächsten [`DUE_DAYS`] Tagen und nicht erledigt
    Due,
}

/// So viele Tage im Voraus gilt eine Aufgabe als bald fällig.
pub const DUE_DAYS: i64 = 7;

/// Stände mit ihrer Kennung und ihrem deutschen Namen.
pub const STATES: [(State, &str, &str); 5] = [
    (State::Open, "open", "Nicht begonnen"),
    (State::Started, "started", "In Arbeit"),
    (State::Done, "done", "Erledigt"),
    (State::Overdue, "overdue", "Überfällig"),
    (State::Due, "due", "In den nächsten 7 Tagen fällig"),
];

impl State {
    pub fn name(self) -> &'static str {
        STATES.iter().find(|s| s.0 == self).map_or("", |s| s.2)
    }
}

/// Vergleich einer Zahl in einem Attribut, etwa „Kosten“ über 1000.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NumberTest {
    pub name: String,
    /// `>`, `>=`, `<`, `<=`, `=` oder `!=`
    pub op: String,
    pub value: f64,
}

/// Die Vergleiche mit ihrem deutschen Namen.
pub const OPS: [(&str, &str); 6] = [(">", "größer als"), (">=", "mindestens"), ("<", "kleiner als"), ("<=", "höchstens"), ("=", "gleich"), ("!=", "ungleich")];

/// Was ein Punkt erfüllen muss. Mehrere Angaben derselben Art: eine davon reicht; verschiedene
/// Arten müssen alle zutreffen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<State>,
    /// Text oder Notiz enthält dies, auch eine Zelle, der Callout oder die Zusammenfassung
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<NumberTest>,
}

/// Die Namen hinter einem Eintrag „Verantwortlich“: mehrere stehen durch Komma oder Strichpunkt getrennt.
pub fn people(owner: &str) -> impl Iterator<Item = &str> {
    owner.split([',', ';']).map(str::trim).filter(|p| !p.is_empty())
}

/// Gleiche Namen, auch in anderer Groß- und Kleinschreibung: „Überfällig“ und „überfällig“.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

/// Fortschritt in Prozent, aus der Aufgabe oder einem Symbol.
pub fn progress(n: &Node) -> Option<f64> {
    let read = |t: &str| t.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>().ok().filter(|p| p.is_finite());
    let icon = || {
        n.icons.iter().find_map(|i| match i.as_str() {
            "todo-done" | "button_ok" | "mark-check" => Some(100.0),
            "todo-open" => Some(0.0),
            i => i.strip_suffix('%').and_then(read),
        })
    };
    n.attr(TASK_PROGRESS).and_then(read).or_else(icon)
}

/// Trifft der Stand am Tag `today` auf den Punkt zu?
fn in_state(n: &Node, s: State, today: i64) -> bool {
    let p = progress(n);
    let done = p.is_some_and(|p| p >= 100.0);
    let end = || n.attr(TASK_END).or_else(|| n.attr(TASK_START)).and_then(date_day);
    match s {
        State::Done => done,
        State::Started => p.is_some_and(|p| p > 0.0 && p < 100.0),
        State::Open => !p.is_some_and(|p| p > 0.0) && (p.is_some() || n.has_task()),
        State::Overdue => !done && end().is_some_and(|d| d < today),
        State::Due => !done && end().is_some_and(|d| (today..=today + DUE_DAYS).contains(&d)),
    }
}

/// Zahl eines Attributs.
pub fn number(n: &Node, name: &str) -> Option<f64> {
    let own = n.attributes.iter().find(|(k, _)| k == name).or_else(|| n.attributes.iter().find(|(k, _)| same(k, name)))?;
    crate::table::parse_number(&own.1).map(|v| v.0)
}

/// Namen eigener Attribute, also alles außer Tags, Kommentaren und Angaben zur Aufgabe.
pub fn own_attributes(n: &Node) -> impl Iterator<Item = &(String, String)> {
    n.attributes.iter().filter(|(k, _)| k != TAGS && k != COMMENT && !TASK_KEYS.contains(&k.as_str()))
}

impl Condition {
    /// Ohne jede Angabe träfe sie auf alles zu.
    pub fn is_empty(&self) -> bool {
        *self == Condition::default()
    }

    pub fn holds(&self, n: &Node, today: i64) -> bool {
        let tags = || self.tags.is_empty() || n.tags().iter().any(|t| self.tags.iter().any(|w| same(t, w)));
        let icons = || self.icons.is_empty() || n.icons.iter().any(|i| self.icons.contains(i));
        let owners = || self.owners.is_empty() || n.attr(TASK_OWNER).is_some_and(|o| people(o).any(|p| self.owners.iter().any(|w| same(p, w))));
        let states = || self.states.is_empty() || self.states.iter().any(|&s| in_state(n, s, today));
        let text = || self.text.trim().is_empty() || n.texts().any(|t| crate::matching::contains(t, self.text.trim()));
        let numbers = || {
            self.number.as_ref().is_none_or(|t| {
                number(n, &t.name).is_some_and(|v| match t.op.as_str() {
                    ">" => v > t.value,
                    ">=" => v >= t.value,
                    "<" => v < t.value,
                    "<=" => v <= t.value,
                    "!=" => v != t.value,
                    _ => v == t.value,
                })
            })
        };
        !self.is_empty() && icons() && states() && owners() && tags() && numbers() && text()
    }

    /// Bedingung aus einem Befehl; unbekannte Angaben sind ein Fehler statt still zu fehlen.
    pub fn from_params(v: &Json) -> Result<Condition, String> {
        let c: Condition = serde_json::from_value(v.clone()).map_err(|e| format!("Bedingung: {e}"))?;
        if let Some(t) = &c.number {
            if !OPS.iter().any(|o| o.0 == t.op) || !t.value.is_finite() || t.name.trim().is_empty() {
                return Err("`number` braucht name, op (>, >=, <, <=, =, !=) und value".into());
            }
        }
        if let Some(i) = c.icons.iter().find(|i| !crate::model::icons().any(|x| x == **i)) {
            return Err(format!("unbekanntes Symbol „{i}“ (siehe inspect.icons)"));
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Map;

    fn day(s: &str) -> i64 {
        date_day(s).unwrap()
    }

    #[test]
    fn kinds_combine_and_values_within_a_kind_are_alternatives() {
        let mut m = Map::new("M");
        let n = &mut m.nodes[0];
        n.set_attr(TAGS, Some("Wichtig, Kunde"));
        n.set_attr(TASK_OWNER, Some("Kim Berger; Alex"));
        n.set_attr("Kosten", Some("1.250 €"));
        n.icons.push("flag".into());
        let c = |j: serde_json::Value| Condition::from_params(&j).unwrap().holds(&m.nodes[0], 0);
        use serde_json::json;
        assert!(c(json!({"tags": ["wichtig", "x"]})) && !c(json!({"tags": ["x"]})));
        assert!(c(json!({"owners": ["alex"], "icons": ["flag"]})) && !c(json!({"owners": ["alex"], "icons": ["help"]})));
        assert!(c(json!({"number": {"name": "kosten", "op": ">", "value": 1000}})) && !c(json!({"number": {"name": "Kosten", "op": "<=", "value": 1000}})));
        m.nodes[0].table = Some(vec![vec!["Rohr".into(), "5".into()]]);
        (m.nodes[0].callout, m.nodes[0].summary) = (Some("Achtung".into()), Some("Fazit".into()));
        let c = |j: serde_json::Value| Condition::from_params(&j).unwrap().holds(&m.nodes[0], 0);
        assert!(["rohr", "achtung", "fazit"].iter().all(|t| c(json!({"text": t}))) && !c(json!({"text": "Ventil"})));
        assert!(!c(json!({})), "ohne Angabe trifft nichts zu");
        assert!(Condition::from_params(&json!({"tag": "x"})).is_err() && Condition::from_params(&json!({"icons": ["gibtsnicht"]})).is_err());
    }

    #[test]
    fn states_of_a_task() {
        let mut m = Map::new("M");
        let today = day("2026-12-26");
        let is = |m: &Map, s| in_state(&m.nodes[0], s, today);
        assert!(!is(&m, State::Open), "ohne Aufgabe kein Stand");
        m.nodes[0].set_attr(TASK_END, Some("2026-12-20"));
        assert!(is(&m, State::Overdue) && is(&m, State::Open) && !is(&m, State::Due));
        m.nodes[0].set_attr(TASK_PROGRESS, Some("40 %"));
        assert!(is(&m, State::Overdue) && is(&m, State::Started) && !is(&m, State::Open));
        m.nodes[0].set_attr(TASK_PROGRESS, Some("100"));
        assert!(is(&m, State::Done) && !is(&m, State::Overdue));
        m.nodes[0].set_attr(TASK_PROGRESS, None);
        m.nodes[0].set_attr(TASK_END, Some("2026-12-26"));
        assert!(is(&m, State::Due) && !is(&m, State::Overdue));
        m.nodes[0].icons.push("todo-done".into());
        assert!(is(&m, State::Done) && !is(&m, State::Due));
    }
}
