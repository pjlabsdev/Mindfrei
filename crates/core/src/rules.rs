//! Regeln fürs Aussehen: Punkte, die eine Bedingung erfüllen, sehen von selbst anders aus, etwa
//! überfällige Aufgaben rot. Am Punkt selbst ändert sich nichts, gezeichnet und exportiert wird die
//! abgeleitete Map ([`dressed`]).

use crate::condition::{Condition, State};
use crate::engine::{always, cmd, CommandSpec, Result, Session};
use crate::model::{Map, Node, NodeId};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as Json};

/// Regeln der Seite als JSON (am zentralen Thema)
pub const P_RULES: &str = "MINDFREI_RULES";
const MAX_RULES: usize = 50;

/// Aussehen, das eine Regel gibt; was fehlt, bleibt wie am Punkt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Farbe des Asts
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub strike: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub when: Condition,
    pub look: Look,
    /// gilt auch für alle Unterpunkte
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub below: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
}

/// Fertige Regeln für die Auswahl: Kennung, deutscher Name, Stand, Füllung, Schrift, durchgestrichen.
const PRESETS: [(&str, &str, State, &str, &str, bool); 4] = [
    ("overdue", "Überfällige rot", State::Overdue, "#fde0df", "#b3261e", false),
    ("due", "Bald fällige gelb", State::Due, "#fff3cd", "#7a5200", false),
    ("done", "Erledigte grau", State::Done, "#ededed", "#6b6b6b", true),
    ("started", "Begonnene blau", State::Started, "#dcebfa", "#0b5394", false),
];

/// Die fertigen Regeln mit ihrer Kennung.
pub fn presets() -> Vec<(&'static str, Rule)> {
    PRESETS
        .iter()
        .map(|&(id, name, state, fill, text, strike)| {
            let look = Look { fill: Some(fill.into()), text: Some(text.into()), strike, ..Default::default() };
            (id, Rule { name: name.into(), when: Condition { states: vec![state], ..Default::default() }, look, ..Default::default() })
        })
        .collect()
}

pub fn of(m: &Map) -> Vec<Rule> {
    m.nodes.get(m.root).and_then(|n| n.prop(P_RULES)).and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
}

pub fn set(m: &mut Map, rules: &[Rule]) {
    let t = (!rules.is_empty()).then(|| serde_json::to_string(rules).ok()).flatten();
    let root = m.root;
    m.nodes[root].set_prop(P_RULES, t.as_deref());
}

impl Look {
    pub fn is_empty(&self) -> bool {
        *self == Look::default()
    }

    fn put(&self, n: &mut Node) {
        for (from, to) in [(&self.fill, &mut n.background), (&self.text, &mut n.text_color), (&self.branch, &mut n.color)] {
            if from.is_some() {
                to.clone_from(from);
            }
        }
        if self.fill.is_some() {
            // Verlauf und Muster des Punkts lägen sonst über der Farbe
            n.set_prop(crate::model::P_FILL, None);
        }
        if self.bold {
            (n.bold, n.not_bold) = (true, false);
        }
        n.italic |= self.italic;
        n.strike |= self.strike;
        if let Some(i) = self.icon.as_ref().filter(|i| !n.icons.contains(i)) {
            n.icons.push(i.clone());
        }
    }
}

/// Prüft eine Regel aus einem Befehl und macht Farben einheitlich.
fn checked(v: &Json) -> Result<Rule> {
    if let Some(id) = v.get("preset").and_then(Json::as_str) {
        return presets().into_iter().find(|p| p.0 == id).map(|p| p.1).ok_or_else(|| format!("unbekannte fertige Regel „{id}“"));
    }
    let when = Condition::from_params(v.get("when").ok_or("`when` fehlt")?)?;
    let mut r: Rule = serde_json::from_value(v.clone()).map_err(|e| format!("Regel: {e}"))?;
    r.when = when;
    for c in [&mut r.look.fill, &mut r.look.text, &mut r.look.branch].into_iter().flatten() {
        *c = crate::theme::valid_color(c).ok_or_else(|| format!("Farbe „{c}“: #rrggbb erwartet"))?.to_lowercase();
    }
    if let Some(i) = r.look.icon.as_deref().filter(|i| !crate::model::icons().any(|x| x == *i)) {
        return Err(format!("unbekanntes Symbol „{i}“ (siehe inspect.icons)"));
    }
    if r.when.is_empty() || r.look.is_empty() {
        return Err("eine Regel braucht eine Bedingung (`when`) und ein Aussehen (`look`)".into());
    }
    Ok(r)
}

/// Punkte, für die eine Regel gilt.
pub fn hits(m: &Map, r: &Rule, today: i64) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = m.preorder().into_iter().filter(|&i| r.when.holds(&m.nodes[i], today)).collect();
    if r.below {
        let mut seen: std::collections::HashSet<NodeId> = out.iter().copied().collect();
        let mut stack = out.clone();
        while let Some(id) = stack.pop() {
            for &c in &m.nodes[id].children {
                if seen.insert(c) {
                    out.push(c);
                    stack.push(c);
                }
            }
        }
    }
    out
}

/// Kann [`dressed`] überhaupt etwas ändern? Schnell genug für jedes Bild.
pub fn may_dress(m: &Map) -> bool {
    let n = &m.nodes[m.root];
    [P_RULES, crate::rollup::P_SUMS, crate::sources::P_SOURCES].iter().any(|k| n.prop(k).is_some())
}

/// Zeigen beide Stände dieselben Verweise auf Quellen? Deren Nummern hängen an allen Seiten.
pub fn same_sources(a: &Map, b: &Map) -> bool {
    b.nodes[b.root].prop(crate::sources::P_SOURCES).is_none() || a.pages == b.pages
}

/// Die Seite mit angewandten Regeln und den Summen an den Ästen ([`crate::rollup`]); `None`, wenn
/// sie dadurch nicht anders aussieht. Nummern der Punkte bleiben gleich.
pub fn dressed(m: &Map, today: i64) -> Option<Map> {
    let (rules, sums, cites) = (of(m), crate::rollup::labels(m), crate::sources::labels(m));
    let work: Vec<(NodeId, &Rule)> = rules.iter().rev().filter(|r| !r.off).flat_map(|r| hits(m, r, today).into_iter().map(move |i| (i, r))).collect();
    if work.is_empty() && sums.is_empty() && cites.is_empty() {
        return None;
    }
    let mut out = Map { pages: Vec::new(), ..m.clone() };
    // von hinten: Die oberste Regel hat das letzte Wort
    for (id, r) in work {
        r.look.put(&mut out.nodes[id]);
    }
    for (id, t) in sums {
        out.nodes[id].set_prop(crate::rollup::P_LABEL, Some(&t));
    }
    for (id, t) in cites {
        out.nodes[id].set_prop(crate::sources::P_CITE_LABEL, Some(&t));
    }
    Some(out)
}

fn index(s: &Session, p: &Json) -> Result<usize> {
    let i = p.get("index").and_then(Json::as_u64).ok_or("`index` fehlt")? as usize;
    if i < of(&s.map).len() { Ok(i) } else { Err(format!("keine Regel mit der Nummer {i} (siehe inspect.rules)")) }
}

fn has_rules(s: &Session, _: NodeId) -> Result<()> {
    if of(&s.map).is_empty() { Err(NONE.into()) } else { Ok(()) }
}

pub const NONE: &str = "es gibt noch keine Regeln";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!("rules.add", "Regel hinzufügen", ["Gestalten", "Regeln"], None, "{preset: overdue|due|done|started} oder {name?, when: Bedingung wie bei filter.set, look: {fill?, text?, branch?: \"#rrggbb\", bold?, italic?, strike?: bool, icon?: Symbol}, below?: bool (auch Unterpunkte), index?: Platz} – Aussehen nach Bedingung; die oberste Regel hat Vorrang, am Punkt selbst ändert sich nichts", always, |s, p| {
            let mut q = p.clone();
            let at = q.as_object_mut().and_then(|o| o.remove("index")).and_then(|v| v.as_u64()).map(|v| v as usize);
            let r = checked(&q)?;
            let mut all = of(&s.map);
            if all.contains(&r) {
                return Err("diese Regel gibt es schon".into());
            }
            if all.len() >= MAX_RULES {
                return Err(format!("höchstens {MAX_RULES} Regeln"));
            }
            let at = at.unwrap_or(all.len()).min(all.len());
            let n = hits(&s.map, &r, crate::model::today_day()).len();
            all.insert(at, r);
            set(&mut s.map, &all);
            Ok(json!({"index": at, "matches": n}))
        }),
        cmd!("rules.set", "Regeln fürs Aussehen", [], None, "{rules: [Regel wie bei rules.add, dazu off?: bool]} – ersetzt alle Regeln der Seite, leer entfernt sie", always, |s, p| {
            let list = p.get("rules").and_then(Json::as_array).ok_or("`rules` fehlt")?;
            if list.len() > MAX_RULES {
                return Err(format!("höchstens {MAX_RULES} Regeln"));
            }
            let all = list.iter().map(checked).collect::<Result<Vec<_>>>()?;
            set(&mut s.map, &all);
            Ok(json!({"rules": all.len()}))
        }),
        cmd!("rules.remove", "Regel entfernen", [], None, "{index: Nummer aus inspect.rules}", has_rules, |s, p| {
            let i = index(s, p)?;
            let mut all = of(&s.map);
            all.remove(i);
            set(&mut s.map, &all);
            Ok(json!({}))
        }),
        cmd!("rules.clear", "Alle Regeln entfernen", ["Gestalten", "Regeln"], None, "{}", has_rules, |s, _| {
            set(&mut s.map, &[]);
            Ok(json!({}))
        }),
        cmd!(query "inspect.rules", "Regeln lesen", [], None, "{} – Regeln fürs Aussehen mit index und Anzahl der Punkte, für die sie gelten; presets: fertige Regeln", always, |s, _| {
            let today = crate::model::today_day();
            let rules: Vec<Json> = of(&s.map).iter().enumerate().map(|(i, r)| {
                let mut v = json!(r);
                v["index"] = json!(i);
                v["matches"] = json!(hits(&s.map, r, today).len());
                v
            }).collect();
            Ok(json!({"rules": rules, "presets": presets().into_iter().map(|(id, r)| json!({"preset": id, "name": r.name})).collect::<Vec<_>>()}))
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{date_day, TASK_END, TASK_PROGRESS};

    fn sample() -> (Session, i64) {
        let mut s = Session::new(Map::new("Plan"));
        for (path, text) in [("", "A"), ("", "B"), ("0", "A1")] {
            s.execute("node.addChild", json!({"path": path, "text": text})).unwrap();
        }
        let (a, b) = (s.resolve_path("0").unwrap(), s.resolve_path("1").unwrap());
        s.map.nodes[a].set_attr(TASK_END, Some("2026-01-10"));
        s.map.nodes[b].set_attr(TASK_END, Some("2026-01-10"));
        s.map.nodes[b].set_attr(TASK_PROGRESS, Some("100"));
        (s, date_day("2026-02-01").unwrap())
    }

    #[test]
    fn overdue_is_red_and_done_is_grey_without_touching_the_topics() {
        let (mut s, today) = sample();
        assert!(dressed(&s.map, today).is_none());
        for p in ["overdue", "done"] {
            s.execute("rules.add", json!({"preset": p})).unwrap();
        }
        assert!(s.execute("rules.add", json!({"preset": "done"})).is_err(), "nicht doppelt");
        let (a, b) = (s.resolve_path("0").unwrap(), s.resolve_path("1").unwrap());
        let d = dressed(&s.map, today).unwrap();
        assert_eq!((d.nodes[a].text_color.as_deref(), d.nodes[a].strike), (Some("#b3261e"), false));
        assert_eq!((d.nodes[b].text_color.as_deref(), d.nodes[b].strike), (Some("#6b6b6b"), true));
        assert!(s.map.nodes[a].text_color.is_none() && !s.map.nodes[b].strike);
        let back = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert_eq!(of(&back), of(&s.map));
    }

    #[test]
    fn the_first_rule_wins_and_below_reaches_the_children() {
        let (mut s, today) = sample();
        let rules = json!([{"when": {"text": "A"}, "look": {"fill": "#FF0000"}, "below": true}, {"when": {"states": ["overdue"]}, "look": {"fill": "#00ff00", "icon": "flag"}}]);
        s.execute("rules.set", json!({"rules": rules})).unwrap();
        let d = dressed(&s.map, today).unwrap();
        let (a, a1) = (s.resolve_path("0").unwrap(), s.resolve_path("0/0").unwrap());
        assert_eq!((d.nodes[a].background.as_deref(), d.nodes[a].icons.as_slice()), (Some("#ff0000"), &["flag".to_string()][..]));
        assert_eq!(d.nodes[a1].background.as_deref(), Some("#ff0000"));
        s.execute("rules.remove", json!({"index": 0})).unwrap();
        assert_eq!(dressed(&s.map, today).unwrap().nodes[a].background.as_deref(), Some("#00ff00"));
        for bad in [json!({"rules": [{"when": {}, "look": {"bold": true}}]}), json!({"rules": [{"when": {"text": "A"}, "look": {}}]}), json!({"rules": [{"when": {"text": "A"}, "look": {"fill": "rot"}}]})] {
            assert!(s.execute("rules.set", bad).is_err());
        }
        s.execute("rules.clear", json!({})).unwrap();
        assert!(!s.can("rules.clear"));
    }
}
