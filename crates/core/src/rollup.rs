//! Zahlen hochrechnen: Kosten, Stunden und andere Zahlen der Unterpunkte stehen als Summe am Ast.

use crate::condition::number;
use crate::engine::{always, cmd, CommandSpec, Result, Session};
use crate::model::{Map, NodeId};
use crate::table::{format_as, parse_number};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Was hochgerechnet wird, als JSON (am zentralen Thema)
pub const P_SUMS: &str = "MINDFREI_SUMS";
/// Fertige Beschriftung in der abgeleiteten Map; steht nie in einer Datei
pub const P_LABEL: &str = "MINDFREI_SUM_LABEL";
const MAX_SUMS: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    #[default]
    Sum,
    Avg,
    Min,
    Max,
    Count,
}

/// Rechenarten mit Kennung, deutschem Namen und Zeichen vor dem Wert.
pub const HOWS: [(How, &str, &str, &str); 5] =
    [(How::Sum, "sum", "Summe", "Σ"), (How::Avg, "avg", "Mittelwert", "Ø"), (How::Min, "min", "Kleinster Wert", "Min"), (How::Max, "max", "Größter Wert", "Max"), (How::Count, "count", "Anzahl", "#")];

/// Eine Zahl, die am Ast steht.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Sum {
    /// Attribut mit der Zahl; leer = die Zahl am Ende des Texts, etwa „Miete 800 €“
    pub name: String,
    pub how: How,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// nur am Ast, nicht an den Punkten mit eigener Zahl
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only_branches: bool,
}

pub fn of(m: &Map) -> Vec<Sum> {
    m.nodes.get(m.root).and_then(|n| n.prop(P_SUMS)).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

pub fn set(m: &mut Map, sums: &[Sum]) {
    let t = (!sums.is_empty()).then(|| serde_json::to_string(sums).ok()).flatten();
    let root = m.root;
    m.nodes[root].set_prop(P_SUMS, t.as_deref());
}

/// Zahl am Ende eines Texts, mit oder ohne Einheit dahinter: „Miete 800 €“, „Aufbau: 3,5 h“, „120“.
pub fn number_in(text: &str) -> Option<f64> {
    let words: Vec<&str> = text.split_whitespace().map(|w| w.trim_start_matches('(')).collect();
    let digit = |w: &str| w.chars().any(|c| c.is_ascii_digit());
    let (&last, before) = words.split_last()?;
    if digit(last) {
        // „30€“ und „3h“ ohne Leerzeichen; „A4“ oder „Woche2“ sind keine Zahlen, „12.05.“ ist ein Tag
        let core = last.trim_end_matches(|c: char| c.is_alphabetic() || matches!(c, '.' | ';' | ')' | '!'));
        let day = last.ends_with('.') && core.split_once('.').is_some_and(|(d, m)| [d, m].iter().all(|x| (1..=2).contains(&x.len()) && x.chars().all(|c| c.is_ascii_digit())));
        return if day { None } else { grouped(before, core) };
    }
    let (&w, before) = before.split_last()?;
    let unit = last.chars().count() <= 4;
    (unit && digit(w)).then(|| grouped(before, w)).flatten()
}

/// Zahl in `last`, samt den Tausendern davor: „1 000 000“ besteht aus drei Wörtern.
fn grouped(before: &[&str], last: &str) -> Option<f64> {
    let three = |w: &str| w.len() == 3 && w.chars().all(|c| c.is_ascii_digit());
    let mut all = last.to_string();
    let mut group = last.split([',', '.']).next().is_some_and(three);
    for w in before.iter().rev() {
        let digits = w.trim_start_matches(['-', '−', '+', '€', '$', '£']);
        if !group || digits.is_empty() || digits.len() > 3 || digits.starts_with('0') && digits.len() < 3 || !digits.chars().all(|c| c.is_ascii_digit()) {
            break;
        }
        group = three(w);
        all.insert_str(0, w);
    }
    parse_number(&all).map(|v| v.0)
}

impl Sum {
    fn own(&self, m: &Map, id: NodeId) -> Option<f64> {
        if self.name.is_empty() { number_in(&m.nodes[id].text) } else { number(&m.nodes[id], &self.name) }
    }

    /// Name für Listen und Beschriftung.
    pub fn title(&self) -> &str {
        if self.name.is_empty() { "Zahl im Text" } else { &self.name }
    }

    pub fn show(&self, v: f64) -> String {
        let t = if self.how == How::Count { format!("{v:.0}") } else { shown(v) };
        if self.unit.is_empty() || self.how == How::Count { t } else { format!("{t} {}", self.unit) }
    }
}

/// Zahl in deutscher Schreibweise, höchstens zwei Nachkommastellen.
pub fn shown(v: f64) -> String {
    format_as(v, "", true)
}

/// Ergebnis aus allen Zahlen eines Asts.
#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    sum: f64,
    n: usize,
    min: f64,
    max: f64,
}

impl Tally {
    fn one(v: f64) -> Self {
        Tally { sum: v, n: 1, min: v, max: v }
    }
    fn add(&mut self, o: Tally) {
        if o.n > 0 {
            *self = if self.n == 0 { o } else { Tally { sum: self.sum + o.sum, n: self.n + o.n, min: self.min.min(o.min), max: self.max.max(o.max) } };
        }
    }
    fn value(&self, how: How) -> f64 {
        match how {
            How::Sum => self.sum,
            How::Avg => self.sum / self.n.max(1) as f64,
            How::Min => self.min,
            How::Max => self.max,
            How::Count => self.n as f64,
        }
    }
}

/// Wert jedes Punkts, der selbst oder darunter Zahlen hat; der zweite Teil sagt, ob Unterpunkte beitragen.
pub fn values(m: &Map, s: &Sum) -> Vec<(NodeId, f64, bool)> {
    let order = m.preorder();
    let mut all: Vec<(Tally, bool)> = vec![(Tally::default(), false); m.nodes.len()];
    // von unten nach oben: Unterpunkte stehen in der Reihenfolge immer nach ihrem Oberpunkt
    for &id in order.iter().rev() {
        if let Some(v) = s.own(m, id) {
            all[id].0.add(Tally::one(v));
        }
        let t = all[id].0;
        if let Some(p) = m.nodes[id].parent.filter(|_| t.n > 0 && id != m.root) {
            all[p].0.add(t);
            all[p].1 = true;
        }
    }
    order.into_iter().filter(|&id| all[id].0.n > 0).map(|id| (id, all[id].0.value(s.how), all[id].1)).collect()
}

/// Fertige Beschriftung je Punkt.
pub fn labels(m: &Map) -> Vec<(NodeId, String)> {
    let mut out: std::collections::BTreeMap<NodeId, Vec<String>> = Default::default();
    for s in of(m) {
        let sign = HOWS.iter().find(|h| h.0 == s.how).map_or("Σ", |h| h.3);
        for (id, v, below) in values(m, &s) {
            let t = match (below, s.name.is_empty()) {
                (true, true) => format!("{sign} {}", s.show(v)),
                (true, false) => format!("{sign} {} {}", s.name, s.show(v)),
                // im Text steht sie schon
                (false, true) => continue,
                (false, false) if s.only_branches || s.how == How::Count => continue,
                (false, false) => format!("{} {}", s.name, s.show(v)),
            };
            out.entry(id).or_default().push(t);
        }
    }
    out.into_iter().map(|(id, t)| (id, t.join("  ·  "))).collect()
}

/// Zahlen der ausgewählten Punkte: aus den hochgerechneten Attributen, sonst aus ihrem Text.
/// Ergebnis: Name, Summe, wie viele Punkte eine Zahl haben und die Einheit.
pub fn of_selection(m: &Map, ids: &[NodeId]) -> Vec<(String, f64, usize, String)> {
    let mut sums = of(m);
    if sums.is_empty() {
        sums.push(Sum::default());
    }
    let total = |s: Sum| {
        let v: Vec<f64> = ids.iter().filter_map(|&i| s.own(m, i)).collect();
        (!v.is_empty()).then(|| (s.name.clone(), v.iter().sum(), v.len(), s.unit.clone()))
    };
    sums.into_iter().filter_map(total).collect()
}

fn any(s: &Session, _: NodeId) -> Result<()> {
    if of(&s.map).is_empty() { Err(NONE.into()) } else { Ok(()) }
}

pub const NONE: &str = "es wird noch nichts hochgerechnet";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("sums.set", "Zahlen hochrechnen", ["Einfügen", "Rechnen"], None, "{sums: [{name: Attribut (leer = Zahl am Ende des Texts, etwa „Miete 800 €“), how?: sum|avg|min|max|count, unit?: string, onlyBranches?: bool (nicht an Punkten mit eigener Zahl)}]} – zeigt an jedem Ast das Ergebnis aus allen Unterpunkten; Zahlen eintragen mit node.attribute; leer schaltet es aus; Ergebnisse: inspect.sums", always, |s, p| {
            let mut sums: Vec<Sum> = serde_json::from_value(p.get("sums").cloned().ok_or("`sums` fehlt")?).map_err(|e| format!("sums: {e}"))?;
            if sums.len() > MAX_SUMS {
                return Err(format!("höchstens {MAX_SUMS} Zahlen"));
            }
            for s in &mut sums {
                s.name = crate::model::clean_text(s.name.trim());
                s.unit = crate::model::clean_text(s.unit.trim());
            }
            set(&mut s.map, &sums);
            Ok(json!({"points": labels(&s.map).len()}))
        }),
        cmd!("sums.clear", "Hochrechnen ausschalten", ["Einfügen", "Rechnen"], None, "{}", any, |s, _| {
            set(&mut s.map, &[]);
            Ok(json!({}))
        }),
        cmd!(query "inspect.sums", "Hochgerechnete Zahlen", [], None, "{} – {sums: [{name, how, unit, points: [{id, text, value, fromBelow}]}]}", always, |s, _| {
            let list: Vec<Json> = of(&s.map).iter().map(|x| {
                let points: Vec<Json> = values(&s.map, x).into_iter().map(|(id, v, below)| json!({"id": id, "text": s.map.nodes[id].text, "value": v, "fromBelow": below})).collect();
                let mut v = json!(x);
                v["points"] = json!(points);
                v
            }).collect();
            Ok(json!({"sums": list}))
        }),
        cmd!(query "inspect.selection", "Auswahl zusammenzählen", [], None, "{ids: Punkte (sonst id|path|find)} – Anzahl und Summe der Zahlen dieser Punkte: {count, sums: [{name, sum, numbers, unit}]}", always, |s, p| {
            let ids = crate::more::ids_param(s, p)?;
            Ok(json!({"count": ids.len(), "sums": of_selection(&s.map, &ids).into_iter().map(|(name, sum, n, unit)| json!({"name": name, "sum": sum, "numbers": n, "unit": unit})).collect::<Vec<_>>()}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_at_the_end_of_a_text() {
        for (t, v) in [("Miete 800 €", 800.0), ("120", 120.0), ("Aufbau: 3,5 h", 3.5), ("Strom 30€", 30.0), ("Kosten 1.250,50 EUR", 1250.5), ("Rabatt -20", -20.0), ("Miete 1 000 €", 1000.0), ("Umsatz 1 250 000,50 €", 1_250_000.5), ("Bau 1\u{202f}000\u{202f}000", 1e6), ("Woche 12 80 €", 80.0), ("Rabatt −20 €", -20.0), ("Miete (30 €)", 30.0), ("Fahrt 30,- €", 30.0), ("Raum 100.-", 100.0), ("Total 1,234,567", 1_234_567.0)] {
            assert_eq!(number_in(t), Some(v), "{t}");
        }
        for t in ["Woche", "", "2026 geht es weiter", "am 12.05.2026", "Abgabe 12.05.", "Blatt A4"] {
            assert_eq!(number_in(t), None, "{t}");
        }
    }

    #[test]
    fn branches_show_the_total_of_everything_below() {
        let mut s = Session::new(Map::new("Umzug"));
        for (path, text) in [("", "Miete"), ("", "Fahrt"), ("0", "Kaution"), ("0", "Erste"), ("0/1", "Nebenkosten")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        for (path, v) in [("0/0", "1.200"), ("0/1", "600,50"), ("0/1/0", "99,5"), ("1", "50")] {
            s.execute("node.attribute", json!({"path": path, "name": "Kosten", "value": v})).unwrap();
        }
        s.execute("sums.set", json!({"sums": [{"name": "Kosten", "unit": "€"}]})).unwrap();
        let of = |s: &Session, p: &str| labels(&s.map).into_iter().find(|l| l.0 == s.resolve_path(p).unwrap()).map(|l| l.1);
        assert_eq!(of(&s, "").as_deref(), Some("Σ Kosten 1.950 €"));
        assert_eq!(of(&s, "0").as_deref(), Some("Σ Kosten 1.900 €"));
        assert_eq!(of(&s, "0/1").as_deref(), Some("Σ Kosten 700 €"), "eigene Zahl zählt mit");
        assert_eq!(of(&s, "1").as_deref(), Some("Kosten 50 €"));
        assert!(crate::rules::dressed(&s.map, 0).unwrap().nodes[0].prop(P_LABEL).is_some());
        assert!(!crate::mm::write(&s.map).contains(P_LABEL));
        s.execute("sums.set", json!({"sums": [{"name": "Kosten", "how": "avg", "onlyBranches": true}, {"name": "Kosten", "how": "count"}]})).unwrap();
        assert_eq!(of(&s, "").as_deref(), Some("Ø Kosten 487,5  ·  # Kosten 4"));
        assert_eq!(of(&s, "1"), None);
        let r = s.execute("inspect.selection", json!({"ids": ["0/0", "1", "0"]})).unwrap();
        assert_eq!((r["count"].as_u64(), r["sums"][0]["sum"].as_f64(), r["sums"][0]["numbers"].as_u64()), (Some(3), Some(1250.0), Some(2)));
        s.execute("sums.clear", json!({})).unwrap();
        assert!(!s.can("sums.clear") && labels(&s.map).is_empty());
    }
}
