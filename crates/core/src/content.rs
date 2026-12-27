//! Tag-Gruppen (je Gruppe ein Tag), Suche nach Tags und Erinnerungen.

use crate::engine::{always, str_param, CommandSpec};
#[cfg(test)]
use crate::engine::Session;
use crate::model::{NodeId, P_REMIND, TAGS};
use crate::more::ids_param;
use serde_json::{json, Value as Json};

/// Tag-Gruppen der Map (am zentralen Thema)
pub const P_TAG_GROUPS: &str = "MINDFREI_TAGGROUPS";

/// Tag-Gruppen: Name und Tags; ein Punkt trägt aus jeder Gruppe höchstens ein Tag.
pub fn tag_groups(map: &crate::model::Map) -> Vec<(String, Vec<String>)> {
    map.nodes[map.root]
        .prop(P_TAG_GROUPS)
        .map(|v| {
            v.split(';')
                .filter_map(|g| g.split_once('='))
                .map(|(n, t)| (n.trim().to_string(), t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()))
                .collect()
        })
        .unwrap_or_default()
}

fn clean(s: &str) -> String {
    s.replace([';', '=', ','], " ").trim().to_string()
}

fn set_tags(s: &mut crate::engine::Session, id: NodeId, tags: &[String]) {
    let v = tags.join(", ");
    s.map.nodes[id].set_attr(TAGS, Some(&v));
}

/// Alle Tags der Map (sortiert), mit Anzahl.
pub fn all_tags(map: &crate::model::Map) -> Vec<(String, usize)> {
    let mut m: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for n in map.nodes.iter().filter(|n| n.alive) {
        for t in n.tags() {
            *m.entry(t).or_default() += 1;
        }
    }
    for (_, ts) in tag_groups(map) {
        for t in ts {
            m.entry(t).or_default();
        }
    }
    m.into_iter().collect()
}

/// Zeitpunkt JJJJ-MM-TT HH:MM prüfen und einheitlich schreiben.
pub fn parse_when(s: &str) -> Option<String> {
    let s = s.trim().replace('T', " ");
    let (d, t) = s.split_once(' ').unwrap_or((&s, "09:00"));
    let dp: Vec<u32> = d.split('-').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    // den 31. Februar gibt es nicht
    crate::model::date_day(d)?;
    let tp: Vec<u32> = t.split(':').take(2).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    match (dp.as_slice(), tp.as_slice()) {
        ([y, m, d], [h, mi]) if (1..=12).contains(m) && (1..=31).contains(d) && *h < 24 && *mi < 60 && *y > 1900 => Some(format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}")),
        ([y, m, d], [h]) if (1..=12).contains(m) && (1..=31).contains(d) && *h < 24 && *y > 1900 => Some(format!("{y:04}-{m:02}-{d:02} {h:02}:00")),
        _ => None,
    }
}

/// Zeitpunkt lesen wie [`parse_when`], dazu jede Schreibweise des Datums. Ohne Jahr ist das nächste
/// Mal nach `now` (JJJJ-MM-TT HH:MM) gemeint.
pub fn parse_when_after(s: &str, now: &str) -> Option<String> {
    use crate::model::{complete_date, normalize_date, YearHint};
    let s = s.trim();
    let (d, t) = s.split_once([' ', 'T']).unwrap_or((s, "09:00"));
    let on = |date: String| parse_when(&format!("{date} {}", t.trim()));
    if let Some(date) = normalize_date(d) {
        return on(date);
    }
    let today = crate::more::day_number(now.split(' ').next()?)?;
    let at = on(complete_date(d, YearHint::From(today))?)?;
    if at.as_str() > now {
        return Some(at);
    }
    on(complete_date(d, YearHint::From(today + 1))?)
}

/// Aufzählungsformate für Notizen: Punkt, Strich, Häkchen, 1., 1), (1), I., i., A., a), ohne.
pub const LIST_STYLES: [&str; 11] = ["bullet", "dash", "check", "number", "paren", "parens", "roman", "romanLower", "letter", "letterLower", "none"];

fn roman(mut n: usize) -> String {
    let mut s = String::new();
    for (v, r) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

fn letters(mut n: usize) -> String {
    // 1 → A, 26 → Z, 27 → AA
    let mut v = Vec::new();
    while n > 0 {
        n -= 1;
        v.push((b'A' + (n % 26) as u8) as char);
        n /= 26;
    }
    v.iter().rev().collect()
}

/// Beginnt die Zeile mit einer Abkürzung („z. B.“) oder einem Tag („3. Oktober“)? Das ist Text.
fn starts_with_text(tok: &str, rest: &str) -> bool {
    let mut next = rest.chars();
    let single = tok.len() == 1 && next.next().is_some_and(char::is_alphabetic) && next.next() == Some('.');
    let word = rest.split(|c: char| !c.is_alphabetic()).next().unwrap_or_default();
    single || tok.bytes().all(|b| b.is_ascii_digit()) && crate::series::is_month(word)
}

/// Zählen die Buchstaben vor den Zeilen von „a“ oder „i“ an aufwärts? Sonst sind es Anfänge von
/// Namen und Ähnliches („K. Berger“).
fn lettered(text: &str) -> bool {
    let marks: Vec<String> = text.lines().filter_map(|l| mark_of(l).map(|m| m.0.to_lowercase())).filter(|m| !m.bytes().all(|b| b.is_ascii_digit())).collect();
    let rising = |name: fn(usize) -> String| {
        let at: Option<Vec<usize>> = marks.iter().map(|m| (1..=text.lines().count().max(26)).find(|&i| name(i).to_lowercase() == *m)).collect();
        at.is_some_and(|v| v.first() == Some(&1) && v.windows(2).all(|w| w[0] < w[1]))
    };
    rising(letters) || rising(roman)
}

/// Nummer oder Buchstabe am Zeilenanfang und die Länge samt Leerzeichen danach.
fn mark_of(line: &str) -> Option<(&str, usize)> {
    let t = line.trim_start();
    let (body, open) = t.strip_prefix('(').map_or((t, false), |r| (r, true));
    let tok = &body[..body.bytes().take_while(u8::is_ascii_alphanumeric).count()];
    if tok.is_empty() || tok.len() > 6 {
        return None;
    }
    let numeric = tok.bytes().all(|c| c.is_ascii_digit());
    let romanish = tok.chars().all(|c| "IVXLCDMivxlcdm".contains(c));
    let letter = tok.len() <= 2 && tok.bytes().all(|c| c.is_ascii_alphabetic());
    let rest = &body[tok.len()..];
    let point = rest.starts_with('.') && !open;
    let rest = if point { &rest[1..] } else { rest.strip_prefix(')')? }.strip_prefix(' ')?;
    let mark = (numeric || romanish || letter) && !(point && starts_with_text(tok, rest));
    mark.then_some((tok, line.len() - rest.len()))
}

/// Vorhandenes Aufzählungszeichen am Zeilenanfang (Länge in Bytes, mit Leerzeichen danach);
/// `lettered`: auch Buchstaben zählen hier auf.
fn list_prefix(line: &str, lettered: bool) -> usize {
    let t = line.trim_start();
    let lead = line.len() - t.len();
    for b in ["• ", "- ", "– ", "* ", "☐ ", "☑ ", "✓ "] {
        if t.starts_with(b) {
            return lead + b.len();
        }
    }
    mark_of(line).filter(|m| lettered || m.0.bytes().all(|b| b.is_ascii_digit())).map_or(0, |m| m.1)
}

/// Setzt ein Aufzählungsformat auf alle nicht leeren Zeilen eines Texts (Einrückung bleibt).
pub fn list_format(text: &str, style: &str) -> String {
    let mut i = 0;
    let lettered = lettered(text);
    text.lines()
        .map(|line| {
            if line.trim().is_empty() {
                return line.to_string();
            }
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            let body = &line[list_prefix(line, lettered)..];
            let body = body.trim_start();
            i += 1;
            let mark = match style {
                "bullet" => "•".to_string(),
                "dash" => "–".to_string(),
                "check" => "☐".to_string(),
                "number" => format!("{i}."),
                "paren" => format!("{i})"),
                "parens" => format!("({i})"),
                "roman" => format!("{}.", roman(i)),
                "romanLower" => format!("{}.", roman(i).to_lowercase()),
                "letter" => format!("{}.", letters(i)),
                "letterLower" => format!("{})", letters(i).to_lowercase()),
                _ => return format!("{indent}{body}"),
            };
            format!("{indent}{mark} {body}")
        })
        .collect::<Vec<_>>()
        .join("\n")
        + if text.ends_with('\n') { "\n" } else { "" }
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec {
            id: "note.list",
            label: "Aufzählung in der Notiz",
            menu: &["Einfügen", "Notiz"],
            shortcut: None,
            params: "{ids?: [Punkte] (sonst der gewählte), style: bullet|dash|check|number|paren|parens|roman|romanLower|letter|letterLower|none} – jede nicht leere Zeile der Notiz bekommt das Zeichen",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let style = str_param(p, "style").ok_or("`style` fehlt")?;
                if !LIST_STYLES.contains(&style) {
                    return Err(format!("style: {}", LIST_STYLES.join(", ")));
                }
                for id in ids_param(s, p)? {
                    if s.map.nodes[id].locked() {
                        return Err(crate::engine::LOCKED.into());
                    }
                    let t = list_format(&s.map.nodes[id].note, style);
                    s.map.nodes[id].note = t;
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "tags.groups",
            label: "Tag-Gruppen",
            menu: &["Einfügen", "Inhalt"],
            shortcut: None,
            params: "{groups?: [{name: string, tags: [string]}]} – ohne groups: Gruppen und alle Tags der Map abfragen; je Gruppe trägt ein Punkt höchstens ein Tag",
            enabled: always,
            undoable: true,
            run: |s, p| {
                if let Some(Json::Array(gs)) = p.get("groups") {
                    let mut out = Vec::new();
                    for g in gs {
                        let name = clean(g.get("name").and_then(Json::as_str).ok_or("Gruppe ohne Namen")?);
                        if name.is_empty() {
                            return Err("Gruppe ohne Namen".into());
                        }
                        let tags: Vec<String> = g.get("tags").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(clean).filter(|t| !t.is_empty()).collect()).unwrap_or_default();
                        out.push(format!("{name}={}", tags.join(",")));
                    }
                    let r = s.map.root;
                    let v = out.join(";");
                    s.map.nodes[r].set_prop(P_TAG_GROUPS, Some(v.as_str()).filter(|v| !v.is_empty()));
                }
                let groups: Vec<Json> = tag_groups(&s.map).into_iter().map(|(n, t)| json!({"name": n, "tags": t})).collect();
                let tags: Vec<Json> = all_tags(&s.map).into_iter().map(|(t, c)| json!({"tag": t, "count": c})).collect();
                Ok(json!({"groups": groups, "tags": tags}))
            },
        },
        CommandSpec {
            id: "node.tag",
            label: "Tag setzen",
            menu: &[],
            shortcut: None,
            params: "{ids?: [Punkte], tag: string, on?: bool (ohne: umschalten)} – ein Tag aus einer Tag-Gruppe ersetzt das andere Tag derselben Gruppe",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let tag = clean(str_param(p, "tag").ok_or("`tag` fehlt")?);
                if tag.is_empty() {
                    return Err("leeres Tag".into());
                }
                let group: Vec<String> = tag_groups(&s.map).into_iter().find(|(_, ts)| ts.contains(&tag)).map(|(_, ts)| ts).unwrap_or_default();
                for id in ids_param(s, p)? {
                    let mut tags = s.map.nodes[id].tags();
                    let has = tags.contains(&tag);
                    let on = p.get("on").and_then(Json::as_bool).unwrap_or(!has);
                    tags.retain(|t| *t != tag && !(on && group.contains(t)));
                    if on {
                        tags.push(tag.clone());
                    }
                    set_tags(s, id, &tags);
                }
                Ok(json!({}))
            },
        },
        CommandSpec {
            id: "select.tag",
            label: "Tag suchen",
            menu: &["Start", "Bearbeiten"],
            shortcut: None,
            params: "{tag: string} – liefert ids aller Punkte mit diesem Tag",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let tag = str_param(p, "tag").ok_or("`tag` fehlt")?.trim().to_lowercase();
                let ids: Vec<NodeId> = (0..s.map.nodes.len()).filter(|&i| s.map.nodes[i].alive && s.map.nodes[i].tags().iter().any(|t| t.to_lowercase() == tag)).collect();
                Ok(json!({"ids": ids}))
            },
        },
        CommandSpec {
            id: "node.remind",
            label: "Erinnerung",
            menu: &["Einfügen", "Inhalt"],
            shortcut: None,
            params: "{ids?: [Punkte], at: \"JJJJ-MM-TT HH:MM\" (auch 30.12 14:00: das nächste Mal)|null} – Erinnerung, die die Oberfläche zur Zeit meldet und in den Kalender-Export übernimmt",
            enabled: always,
            undoable: true,
            run: |s, p| {
                let at = match p.get("at") {
                    Some(Json::String(t)) if !t.trim().is_empty() => {
                        let now = format!("{} 00:00", crate::plan::day_iso(crate::model::today_day()));
                        Some(parse_when_after(t, &now).ok_or_else(|| format!("Zeit „{t}“: JJJJ-MM-TT HH:MM erwartet"))?)
                    }
                    _ => None,
                };
                for id in ids_param(s, p)? {
                    s.map.nodes[id].set_prop(P_REMIND, at.as_deref());
                }
                Ok(json!({"at": at}))
            },
        },
        CommandSpec {
            id: "reminders.due",
            label: "Fällige Erinnerungen",
            menu: &[],
            shortcut: None,
            params: "{now: \"JJJJ-MM-TT HH:MM\", after?: \"JJJJ-MM-TT HH:MM\"} – Punkte aller Seiten mit Erinnerung bis now (und nach after); `page` ist die Seite, auf der `id` gilt",
            enabled: always,
            undoable: false,
            run: |s, p| {
                let now = parse_when(str_param(p, "now").ok_or("`now` fehlt")?).ok_or("now: JJJJ-MM-TT HH:MM")?;
                let after = str_param(p, "after").and_then(parse_when);
                let mut due: Vec<Json> = Vec::new();
                for (page, (_, map)) in crate::export::pages(&s.map, crate::export::Scope::All).into_iter().enumerate() {
                    for (i, n) in map.nodes.iter().enumerate().filter(|(_, n)| n.alive) {
                        if let Some(t) = n.prop(P_REMIND).filter(|t| **t <= *now && after.as_ref().is_none_or(|a| **t > **a)) {
                            due.push(json!({"id": i, "page": page, "at": t, "text": n.text}));
                        }
                    }
                }
                Ok(json!(due))
            },
        },
    ]
}

#[cfg(test)]
mod list_tests {
    use super::*;

    #[test]
    fn list_styles() {
        let t = "Eins\n\n  Zwei\nDrei";
        assert_eq!(list_format(t, "number"), "1. Eins\n\n  2. Zwei\n3. Drei");
        assert_eq!(list_format(&list_format(t, "number"), "roman"), "I. Eins\n\n  II. Zwei\nIII. Drei");
        assert_eq!(list_format(&list_format(t, "roman"), "letterLower"), "a) Eins\n\n  b) Zwei\nc) Drei");
        assert_eq!(list_format(&list_format(t, "parens"), "none"), t);
        assert_eq!(list_format("• A\n• B", "bullet"), "• A\n• B");
        assert_eq!(letters(27), "AA");
        assert_eq!(roman(1994), "MCMXCIV");
        // Text, der nur so aussieht, bleibt
        for t in ["Ich gehe", "z. B. Strom", "i. d. R. offen", "3. Oktober feiern", "K. Berger\nA. Maier", "Dr. Berger"] {
            assert_eq!(list_format(&list_format(t, "dash"), "none"), t);
        }
        assert_eq!(list_format("a) Eins\nohne\nc) Drei", "dash"), "– Eins\n– ohne\n– Drei");
        assert_eq!(list_format("(1) Eins\n12. Zwei", "none"), "Eins\nZwei");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Map;

    #[test]
    fn command_ids_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in crate::engine::command_specs() {
            assert!(seen.insert(c.id), "Befehl {} doppelt", c.id);
        }
    }

    #[test]
    fn tag_groups_search_and_reminders() {
        let mut s = Session::new(Map::new("M"));
        s.execute("node.addChild", json!({"text": "A"})).unwrap();
        let a = s.sel;
        s.execute("tags.groups", json!({"groups": [{"name": "Status", "tags": ["offen", "erledigt"]}]})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "offen"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "wichtig"})).unwrap();
        s.execute("node.tag", json!({"ids": [a], "tag": "erledigt"})).unwrap();
        assert_eq!(s.map.nodes[a].tags(), vec!["wichtig".to_string(), "erledigt".to_string()]);
        let found = s.execute("select.tag", json!({"tag": "Erledigt"})).unwrap();
        assert_eq!(found["ids"], json!([a]));
        let g = s.execute("tags.groups", json!({})).unwrap();
        assert_eq!(g["groups"][0]["tags"], json!(["offen", "erledigt"]));
        let m = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
        assert_eq!(tag_groups(&m)[0].1, vec!["offen".to_string(), "erledigt".to_string()]);

        s.execute("node.remind", json!({"ids": [a], "at": "2026-12-24 18:00"})).unwrap();
        assert!(s.execute("node.remind", json!({"ids": [a], "at": "morgen"})).is_err());
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 17:59"})).unwrap(), json!([]));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-24 18:00"})).unwrap()[0]["id"], json!(a));
        assert_eq!(s.execute("reminders.due", json!({"now": "2026-12-25 08:00", "after": "2026-12-24 18:00"})).unwrap(), json!([]));
        // auch auf einer Seite, die gerade nicht offen ist
        s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        let due = s.execute("reminders.due", json!({"now": "2026-12-24 18:00"})).unwrap();
        assert_eq!((&due[0]["id"], &due[0]["page"]), (&json!(a), &json!(0)));
        assert_eq!(parse_when("2026-1-5 9:5").as_deref(), Some("2026-01-05 09:05"));
        // ohne Jahr: das nächste Mal
        let near = |t| parse_when_after(t, "2026-12-22 18:44");
        assert_eq!(near("30.12 14:00").as_deref(), Some("2026-12-30 14:00"));
        assert_eq!(near("2.1").as_deref(), Some("2027-01-02 09:00"));
        assert_eq!(near("22.12. 19:00").as_deref(), Some("2026-12-22 19:00"));
        assert_eq!(near("22.12 9:00").as_deref(), Some("2027-12-22 09:00"));
        assert_eq!(near("30.12.2026 14").as_deref(), Some("2026-12-30 14:00"));
        assert_eq!(near("2026-12-24T18:00").as_deref(), Some("2026-12-24 18:00"));
        assert_eq!(near("morgen"), None);
        assert_eq!(near("30.12 25:00"), None);
    }
}
