//! Inhalt einer Vorlage als eingerückter Text.
//!
//! Die erste Zeile ist das zentrale Thema, danach je Zeile ein Punkt; zwei Leerzeichen rücken um eine
//! Ebene ein. `{symbol symbol}` am Ende setzt Symbole. Zeilen mit einem Zeichen am Anfang gehören zum
//! Punkt darüber:
//!
//! | Zeile | Bedeutung |
//! |---|---|
//! | `> Text` | Notiz |
//! | `! Text` | Sprechblase |
//! | `= Text` | Zusammenfassung neben den Unterpunkten |
//! | `% #rrggbb` | Astfarbe |
//! | `\| a \| b` | Zeile einer Tabelle |
//! | `@ 0 4` | Aufgabe von Arbeitstag 0 bis 4 |
//! | `@@ 4` | Meilenstein an Arbeitstag 4 |
//! | `-> Ziel \| Text` | Beziehung zum Punkt mit diesem Text |
//! | `# nummeriert` | Äste durchnummerieren |

use crate::model::{Arrow, Map, NodeId, P_MILESTONE, TASK_END, TASK_START};
use crate::plan::day_iso;

/// Tag eines Arbeitstags; 0 ist der nächste Montag (heute, wenn heute Montag ist).
fn workday(today: i64, d: i64) -> String {
    // 1970-01-01 war ein Donnerstag: Wochentag 0 = Montag
    let monday = today + (7 - (today + 3).rem_euclid(7)) % 7;
    day_iso(monday + d.div_euclid(5) * 7 + d.rem_euclid(5))
}

fn text_and_icons(s: &str) -> (&str, Vec<String>) {
    match s.strip_suffix('}').and_then(|s| s.rsplit_once('{')) {
        Some((text, icons)) => (text.trim_end(), icons.split_whitespace().map(String::from).collect()),
        None => (s, Vec::new()),
    }
}

pub(super) fn build(src: &str, today: i64) -> Map {
    let mut lines = src.lines().filter(|l| !l.trim().is_empty());
    let (title, icons) = text_and_icons(lines.next().unwrap_or_default());
    let mut m = Map::new(title);
    let root = m.root;
    m.nodes[root].icons = icons;
    // offene Äste vom zentralen Thema bis zum letzten Punkt
    let mut open: Vec<NodeId> = vec![root];
    let mut links: Vec<(NodeId, &str)> = Vec::new();
    for line in lines {
        let body = line.trim_start();
        let last = open.last().copied().unwrap_or(root);
        if !detail(&mut m, last, body, today, &mut links) {
            open.truncate(1 + (line.len() - body.len()) / 2);
            let parent = open.last().copied().unwrap_or(root);
            let (text, icons) = text_and_icons(body);
            let id = m.add_child(parent, text);
            m.nodes[id].icons = icons;
            open.push(id);
        }
    }
    for (from, rest) in links {
        let (target, label) = rest.split_once(" | ").unwrap_or((rest, ""));
        if let Some(to) = m.preorder().into_iter().find(|&i| m.nodes[i].text == target) {
            m.arrows.push(Arrow { from, to, label: label.into(), color: None, bend: None, look: None });
        }
    }
    m
}

/// Zeile, die zum Punkt `id` gehört; `false`, wenn sie selbst ein Punkt ist.
fn detail<'a>(m: &mut Map, id: NodeId, line: &'a str, today: i64, links: &mut Vec<(NodeId, &'a str)>) -> bool {
    let Some((mark, rest)) = line.split_once(' ') else { return false };
    let n = &mut m.nodes[id];
    match mark {
        ">" => n.note = rest.into(),
        "!" => n.callout = Some(rest.into()),
        "=" => n.summary = Some(rest.into()),
        "%" => n.color = Some(rest.into()),
        "|" => n.table.get_or_insert_default().push(rest.split(" | ").map(String::from).collect()),
        "@" | "@@" => {
            let mut days = rest.split_whitespace().filter_map(|d| d.parse().ok());
            let from: i64 = days.next().unwrap_or(0);
            n.set_attr(TASK_START, Some(&workday(today, from)));
            n.set_attr(TASK_END, Some(&workday(today, days.next().unwrap_or(from))));
            if mark == "@@" {
                n.set_prop(P_MILESTONE, Some("true"));
            }
        }
        "->" => links.push((id, rest)),
        "#" => m.style.numbering = true,
        _ => return false,
    }
    true
}
