//! Regeln, die für jeden Befehl gelten müssen: Nachverfolgen, Vergleichen und Makros sehen dasselbe wie der Befehl.

use super::commands::{all_specs, any_step};
use super::*;
use mindfrei_core::macros::{Macro, Recorder};
use mindfrei_core::model::{Map, COMMENT};
use mindfrei_core::track::Verdict;
use serde_json::Value;
use std::collections::BTreeMap;

/// Felder, die zum Inhalt oder Aussehen eines Punkts gehören.
const FIELDS: [&str; 20] = [
    "text", "note", "link", "image", "formula", "table", "callout", "summary", "icons", "background", "color", "bold", "not_bold", "italic", "underline", "strike", "font", "font_scale", "text_color", "align",
];

/// Inhalt in Leserichtung, ohne Kennungen und innere Nummern. `all`: auch, was die Nachverfolgung nicht aufzeichnet.
fn content(m: &Map, all: bool) -> Vec<String> {
    let mut out: Vec<String> = m
        .preorder()
        .into_iter()
        .map(|id| {
            let n = &m.nodes[id];
            let mut v = serde_json::to_value(n).unwrap();
            // ein Link in der Kopie führt zu ihrem eigenen Punkt
            if n.link.as_deref().is_some_and(|l| l.starts_with("#ID_")) {
                v["link"] = json!("#");
            }
            let mut line = format!("{} ", m.depth(id));
            for f in FIELDS {
                if v[f] != Value::Null && v[f] != json!(false) && v[f] != json!("") && v[f] != json!([]) {
                    line.push_str(&format!("{f}={} ", v[f]));
                }
            }
            let mut attrs: Vec<_> = n.attributes.iter().filter(|a| all || a.0 != COMMENT).collect();
            attrs.sort();
            line.push_str(&format!("{attrs:?}"));
            if all {
                let mut own = n.extra_attrs.clone();
                // ebenso wartet die Kopie einer Aufgabe auf die Kopie ihres Vorgängers
                for (_, v) in own.iter_mut().filter(|a| a.0 == mindfrei_core::model::P_AFTER) {
                    let parts = v.split("ID_").map(|t| t.trim_start_matches(|c: char| c.is_ascii_digit()).to_string());
                    *v = parts.collect::<Vec<_>>().join("ID");
                }
                own.sort();
                line.push_str(&format!("{own:?} {:?} {:?}", n.boundary, n.free.is_some()));
            }
            line
        })
        .collect();
    if all {
        let place: BTreeMap<usize, usize> = m.preorder().into_iter().enumerate().map(|(i, id)| (id, i)).collect();
        out.extend(m.arrows.iter().map(|a| format!("{:?} -> {:?} {:?}", place.get(&a.from), place.get(&a.to), a.label)));
    }
    out
}

fn first_difference(a: &[String], b: &[String]) -> String {
    let i = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let short = |v: &[String]| v.get(i).map_or("–".to_string(), |l| l.chars().take(260).collect());
    format!("{} statt {} Zeilen; {} | {}", b.len(), a.len(), short(a), short(b))
}

#[test]
fn every_way_sees_the_same_change() {
    let specs = all_specs();
    let file = std::env::temp_dir().join(format!("mindfrei-fuzz-makro-{}.json", std::process::id()));
    mindfrei_core::macros::set_file(file.clone());
    let mut wrong = BTreeMap::<String, String>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..40 {
            let start = commands::settled(seed);
            let mut plain = start.clone();
            let (id, p) = any_step(&mut r, &specs, &start);
            // eine Beziehung heißt nach ihrer Nummer, ein Objekt an ihrer Stelle gibt es nicht
            if p["index"].is_object() || p["indices"].is_array() || id.starts_with("track.") || id.starts_with("edit.") || id.starts_with("page.") || plain.execute(id, p.clone()).is_err() || plain.map == start.map {
                continue;
            }
            let note = |wrong: &mut BTreeMap<String, String>, what: &str, a: &[String], b: &[String]| {
                if a != b {
                    wrong.entry(format!("{id}: {what}")).or_insert_with(|| format!("Startwert {seed}: {p:.300}\n     {}", first_difference(a, b)));
                }
            };
            let (before, after) = (content(&start.map, true), content(&plain.map, true));
            // Nachverfolgung: ablehnen ist wie nie getan, annehmen wie ohne sie
            let mut s = start.clone();
            s.author = "Kim".into();
            s.execute("track.set", json!({"on": true})).unwrap();
            if s.execute(id, p.clone()).is_ok() {
                note(&mut wrong, "abgelehnt", &content(&start.map, false), &content(&s.map.settled(Verdict::Reject), false));
                note(&mut wrong, "angenommen", &content(&plain.map, false), &content(&s.map.settled(Verdict::Accept), false));
            }
            // Vergleichen findet jede Änderung und sonst nichts
            let found = mindfrei_core::compare::compare(&start.map, &plain.map);
            if found.is_empty() != (before == after) {
                note(&mut wrong, &format!("Vergleich findet {}", found.len()), &before, &after);
                if before == after {
                    note(&mut wrong, &format!("Vergleich findet {found:?}"), &[], &[String::new()]);
                }
            }
            // für mehrere Punkte auf einmal wie für jeden einzeln
            let ids: Vec<usize> = (0..3).map(|_| r.of(&start.map.preorder())).collect();
            let (mut one, mut many) = (start.clone(), start.clone());
            let each = ids.iter().filter(|&&i| {
                let mut p = p.clone();
                p["id"] = json!(i);
                one.map.nodes[i].alive && one.execute(id, p).is_ok()
            });
            if each.count() > 0 {
                match many.execute_many(&ids, id, p.clone()) {
                    Ok(_) => note(&mut wrong, "für mehrere", &content(&one.map, true), &content(&many.map, true)),
                    Err(e) => note(&mut wrong, "für mehrere", &[], &[e]),
                }
            }
            // kopiert und eingefügt ist es noch einmal dasselbe
            let from = r.of(&plain.map.preorder());
            let mut c = plain.clone();
            // eingefügt hängt auch ein freies Thema am Ziel
            c.map.nodes[from].free = None;
            let place = c.map.add_child(c.map.root, "Ziel");
            let depth = c.map.depth(from).saturating_sub(1);
            if from != c.map.root && c.execute("edit.copy", json!({"id": from})).is_ok() {
                match c.execute("edit.paste", json!({"id": place})) {
                    Err(e) => note(&mut wrong, "kopiert", &[], &[e]),
                    Ok(_) => {
                        let branch = |top: usize, less: usize| {
                            let mut m = c.map.clone();
                            m.arrows.clear();
                            let all = m.preorder();
                            let lines = content(&m, true);
                            let of = |i: usize| i == top || m.is_ancestor(top, i);
                            all.into_iter().zip(lines).filter(|(i, _)| of(*i)).map(|(i, l)| format!("{} {}", m.depth(i) - less, l.split_once(' ').unwrap().1)).collect::<Vec<_>>()
                        };
                        note(&mut wrong, "kopiert", &branch(from, depth), &branch(c.map.nodes[place].children[0], 1));
                    }
                }
            }
            // auch nach mehreren Schritten und einmal Speichern führt Ablehnen zum Anfang zurück
            let mut did = Vec::new();
            for _ in 0..4 {
                let (id, p) = any_step(&mut r, &specs, &s);
                if !["track.", "edit.", "page."].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                    did.push(format!("{id} {p:.120}"));
                }
            }
            let saved = mindfrei_core::mm::parse(&mindfrei_core::mm::write(&s.map)).unwrap();
            let (old, new) = (content(&start.map, false), content(&saved.settled(Verdict::Reject), false));
            if old != new {
                wrong.entry(format!("mehrere Schritte abgelehnt, zuletzt {}", did.last().map_or("", |d| d.split(' ').next().unwrap_or("")))).or_insert_with(|| format!("Startwert {seed}: {id} {p:.120}; {}\n     {}", did.join("; "), first_difference(&old, &new)));
            }
            // Makro: aufgezeichnet und noch einmal abgespielt
            let mut s = start.clone();
            s.recorder = Some(Recorder::new(&s));
            if s.execute(id, p.clone()).is_ok() {
                let rec = s.recorder.take().unwrap();
                if rec.skipped() == 0 && !rec.is_empty() {
                    let m = Macro { name: "x".into(), steps: rec.steps() };
                    let _ = std::fs::remove_file(&file);
                    mindfrei_core::macros::save(&file, &m.name, m.steps, true).unwrap();
                    let mut t = start.clone();
                    match t.execute("macro.run", json!({"name": "x", "id": start.sel})) {
                        Ok(_) => note(&mut wrong, "als Makro", &content(&s.map, true), &content(&t.map, true)),
                        Err(e) => note(&mut wrong, "als Makro", &[String::new()], &[e]),
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_file(file);
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Was ein Format einmal gelesen hat, übersteht jedes weitere Schreiben und Lesen unverändert.
#[test]
fn a_second_trip_changes_nothing() {
    use mindfrei_core::{export, import};
    let odd = [
        "a*b_c", "1. Punkt", "- Strich", "# Raute", "> Zitat", "[x](y)", "`Code`", "a\\nb", "C:\\neu", "a|b", "<b>fett</b>", "&amp;", "x  y", " vorn", "hinten ", "Zeile 1\nZeile 2", "z\n\nz", "- a\n- b", "=1+1", "\"Zitat\"", "ä€😀", "$x^2$", "~~weg~~",
        "http://a.de/?a=1&b=2", "Ende: 2026-01-05", "Kommentar: x", "---", "[ ] offen", "[x] fertig", "***", "+ plus", "a: b", "(Start: 1)", "Tags: a", "| a | b |", "```", "!", "![x](y)", "a\tb",
    ];
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-reisen-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut wrong = BTreeMap::<String, String>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        for id in s.map.preorder() {
            for _ in 0..r.u(3) {
                let t = r.of(&odd).to_string();
                let n = &mut s.map.nodes[id];
                match r.u(6) {
                    0..=2 => n.text = t,
                    // eine Notiz „Tags: a“ ist von echten Tags nicht zu unterscheiden
                    3 | 4 if t != "Tags: a" => n.note = t,
                    3 | 4 => {}
                    _ => n.link = Some("https://a.de/b(c)?d=1&e=\"2\"".into()),
                }
            }
        }
        for ext in ["opml", "html", "docx", "xmind", "mmap", "km", "md", "txt", "json"] {
            let trip = |m: &Map| -> Result<Map, String> {
                let path = dir.join(format!("Mitte.{ext}"));
                std::fs::write(&path, export::document(m, ext, export::Scope::Current, None)?).unwrap();
                import::import_file(&path)
            };
            let told = match trip(&s.map) {
                Err(e) => format!("erste Reise: {e}"),
                Ok(once) => {
                    let texts = |m: &Map| m.preorder().into_iter().map(|i| format!("{} {:?}", m.depth(i), m.nodes[i].text.split_whitespace().collect::<Vec<_>>().join(" "))).collect::<Vec<_>>();
                    // wie breit ein Tabulator ist, sagt Markdown
                    let flat = |m: &Map| content(m, true).iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
                    let (a, b) = (texts(&s.map), texts(&once));
                    match trip(&once) {
                        Err(e) => format!("zweite Reise: {e}"),
                        Ok(twice) if flat(&once) != flat(&twice) => first_difference(&flat(&once), &flat(&twice)),
                        // reiner Text kennt keine Maskierung, und in OPML ist „<b>“ eine Auszeichnung
                        Ok(_) if a != b && ext != "txt" && !(ext == "opml" && a.iter().any(|t| t.contains("<b>"))) => format!("Texte: {}", first_difference(&a, &b)),
                        Ok(_) => continue,
                    }
                }
            };
            if wrong.keys().filter(|k| k.starts_with(ext)).count() < 12 {
                wrong.entry(format!("{ext}: {told}")).or_insert(format!("Startwert {seed}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Callout, Kommentar, Tabelle und alles andere am Punkt übersteht schon die erste Reise durch ein Austauschformat.
#[test]
fn the_first_trip_loses_nothing() {
    use mindfrei_core::{export, import};
    let odd = [
        "Achtung: Lieferzeit", "Zeile 1\nZeile 2", "a\n\nb", "  vorn", "hinten  ", "a | b", "a\\b", "C:\\neu", "Weitere Angaben:", "Weitere Angaben:\nx: y", "Tabelle: 3", "Kosten:", "x & \"y\" 'z'", "1 < 2 > 0", "ä€😀", "\nleer davor", "leer danach\n", "a\tb", "- Strich",
    ];
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-erste-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut wrong = BTreeMap::<String, String>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        for id in s.map.preorder() {
            let mut t = || r.of(&odd).to_string();
            let (one, two, three) = (t(), t(), t());
            let n = &mut s.map.nodes[id];
            match r.u(9) {
                0 => n.callout = Some(one),
                1 => n.summary = Some(one),
                2 => n.formula = Some("\\frac{a}{b} + x^2".into()),
                3 => n.table = Some(vec![vec![one, two], vec![three, String::new()]]),
                4 => n.attributes.push((COMMENT.into(), format!("Kim (2027-01-02): {one}"))),
                5 => n.attributes.push(("Kosten".into(), one)),
                6 => n.set_attr("Fortschritt", Some(&r.u(101).to_string())),
                // eine Notiz, die genau so aussieht wie die Liste, ist von ihr nicht zu unterscheiden
                _ if one.starts_with("Weitere") => {}
                7 => (n.note, n.callout) = (one, Some(two)),
                _ => n.note = one,
            }
        }
        for ext in ["opml", "xmind", "mmap", "km", "json"] {
            let path = dir.join(format!("Mitte.{ext}"));
            let back = export::document(&s.map, ext, export::Scope::Current, None).and_then(|b| {
                std::fs::write(&path, b).unwrap();
                import::import_file(&path)
            });
            let kept = |m: &Map| {
                let line = |id: usize| {
                    let n = &m.nodes[id];
                    let mut a = n.attributes.clone();
                    a.sort();
                    // Leerraum am Rand einer Beschriftung ist nicht zu sehen
                    let label = |t: &Option<String>| t.as_deref().map(|t| t.trim().to_string());
                    format!("{} {:?} {:?} {:?} {:?} {:?} {a:?}", n.text, n.note, label(&n.callout), label(&n.summary), n.formula, n.table)
                };
                m.preorder().into_iter().map(line).collect::<Vec<_>>()
            };
            let told = match back {
                Err(e) => format!("einlesen: {e}"),
                Ok(m) if kept(&m) != kept(&s.map) => first_difference(&kept(&s.map), &kept(&m)),
                Ok(_) => continue,
            };
            if wrong.keys().filter(|k| k.starts_with(ext)).count() < 6 {
                wrong.entry(format!("{ext}: {told}")).or_insert(format!("Startwert {seed}"));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Zwei Fenster derselben Mindmap: Nach jedem Schritt im einen zeigt das andere dasselbe, auch nach Rückgängig.
#[test]
fn two_windows_show_the_same() {
    let specs = all_specs();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut w = [commands::settled(seed), Session::default()];
        w[1] = w[0].clone();
        for step in 0..40 {
            let k = r.u(2);
            let (id, p) = any_step(&mut r, &specs, &w[k]);
            // eine neue Mindmap bekommt ihr eigenes Fenster
            if id == "file.new" || id.starts_with("macro.") {
                continue;
            }
            let [a, b] = &mut w;
            let (a, b) = if k == 0 { (a, b) } else { (b, a) };
            let _ = a.execute(id, p.clone());
            let page = b.map.page_index;
            b.follow(a);
            // wie das Fenster selbst: Auf einer anderen Seite gilt deren Auswahl
            if b.map.page_index != page {
                b.sel = a.sel;
            }
            b.fix_selection();
            assert!(a.map == b.map && a.dirty == b.dirty && a.undo.len() == b.undo.len() && a.redo.len() == b.redo.len(), "Startwert {seed}, Schritt {step}: {id} {p:.300}");
            assert!(!b.follow(a), "Startwert {seed}, Schritt {step}: {id} {p:.300}: noch einmal");
            let (a, b) = (mindfrei_core::mm::write(&a.map), mindfrei_core::mm::write(&b.map));
            assert!(a == b);
        }
    }
}

/// Schritt und Gegenschritt ergeben den Anfang.
#[test]
fn opposite_steps_cancel_out() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let mut wrong = 0;
    let mut ran: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        for _ in 0..r.u(6) {
            let (id, p) = any_step(&mut r, &specs, &s);
            if !["file.", "page.", "edit.", "macro."].iter().any(|x| id.starts_with(x)) {
                let _ = s.execute(id, p);
            }
        }
        for id in s.map.preorder() {
            let d = r.u(60) as f64 - 30.0;
            for (cmd, there, back) in [
                ("node.moveUp", json!({"id": id}), ("node.moveDown", json!({"id": id}))),
                ("node.moveDown", json!({"id": id}), ("node.moveUp", json!({"id": id}))),
                ("node.moveUp", json!({"id": id, "list": true}), ("node.moveDown", json!({"id": id, "list": true}))),
                ("node.toggleFold", json!({"id": id}), ("node.toggleFold", json!({"id": id}))),
                ("node.fontStep", json!({"id": id, "delta": 1, "points": true}), ("node.fontStep", json!({"id": id, "delta": -1, "points": true}))),
                ("node.move", json!({"id": id, "dx": d, "dy": 7}), ("node.move", json!({"id": id, "dx": -d, "dy": -7}))),
                ("image.transform", json!({"ids": [id], "flipH": true}), ("image.transform", json!({"ids": [id], "flipH": true}))),
                ("task.milestone", json!({"id": id}), ("task.milestone", json!({"id": id}))),
            ] {
                // eine krumme Größe rundet der erste Schritt auf ganze Punkt
                if cmd == "node.fontStep" && s.map.nodes[id].font_scale.is_some() {
                    continue;
                }
                let mut t = s.clone();
                t.map.set_tracking(false);
                let start = t.map.clone();
                if t.execute(cmd, there.clone()).is_err() || t.map == start {
                    continue;
                }
                *ran.entry(cmd).or_default() += 1;
                let out = t.execute(back.0, back.1);
                let (a, b) = (content(&start, true), content(&t.map, true));
                if out.is_err() || a != b {
                    wrong += 1;
                    if wrong <= 12 {
                        println!("FUND {cmd}, Startwert {seed}: {there} {:?}\n     {}", out.err(), first_difference(&a, &b));
                    }
                }
            }
        }
    }
    // sonst prüft der Test nichts
    assert!(ran.len() == 7, "{ran:?}");
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Eine Änderung nach der anderen entschieden, in beliebiger Reihenfolge, ergibt dasselbe wie alle auf einmal.
#[test]
fn deciding_one_by_one_is_like_deciding_all() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let (mut wrong, mut ran) = (0, 0);
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..10 {
            let mut s = commands::settled(seed);
            s.execute("track.set", json!({"on": true})).unwrap();
            let mut did = Vec::new();
            for _ in 0..1 + r.u(5) {
                s.author = r.of(&["Kim", "Lee"]).into();
                let (id, p) = any_step(&mut r, &specs, &s);
                if !["file.", "page.", "edit.", "macro.", "track.", "node.lock"].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                    did.push(format!("{id} {p:.120}"));
                }
            }
            if !s.map.has_changes() || s.map.changes().iter().any(|e| s.map.nodes[e.id].locked()) {
                continue;
            }
            ran += 1;
            for (cmd, v) in [("track.accept", Verdict::Accept), ("track.reject", Verdict::Reject)] {
                let mut t = s.clone();
                let mut order = Vec::new();
                while t.map.has_changes() && order.len() < 500 {
                    let e = r.of(&t.map.changes());
                    order.push(format!("{} {:?}", e.id, e.change.kind));
                    if let Err(e) = t.execute(cmd, json!({"id": e.id, "index": e.index})) {
                        order.push(e);
                        break;
                    }
                }
                let (all, each) = (content(&s.map.settled(v), false), content(&t.map, false));
                if all != each || t.map.has_changes() {
                    wrong += 1;
                    if wrong <= 12 {
                        println!("FUND {cmd}, Startwert {seed}: {}\n     {}\n     {}", did.join("; "), order.join(", ").chars().take(400).collect::<String>(), first_difference(&all, &each));
                    }
                }
            }
        }
    }
    assert!(ran > 0);
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Wer alle Änderungen ablehnt, hat wieder, was vor dem Nachverfolgen da war.
#[test]
fn rejecting_everything_brings_back_the_old_map() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let (mut wrong, mut ran) = (0, 0);
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..10 {
            let mut s = commands::settled(seed);
            let before = content(&s.map, false);
            s.execute("track.set", json!({"on": true})).unwrap();
            let mut did = Vec::new();
            for _ in 0..1 + r.u(5) {
                s.author = r.of(&["Kim", "Lee"]).into();
                let (id, p) = any_step(&mut r, &specs, &s);
                if !["file.", "page.", "edit.", "macro.", "track.", "node.lock"].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                    did.push(format!("{id} {p:.120}"));
                }
            }
            if !s.map.has_changes() || s.map.changes().iter().any(|e| s.map.nodes[e.id].locked()) {
                continue;
            }
            ran += 1;
            let out = s.execute("track.rejectAll", json!({}));
            let after = content(&s.map, false);
            if out.is_err() || before != after {
                wrong += 1;
                if wrong <= 12 {
                    println!("FUND Startwert {seed}: {} {:?}\n     {}", did.join("; "), out.err(), first_difference(&before, &after));
                }
            }
        }
    }
    assert!(ran > 0);
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Zwei Rechner ändern dieselbe Datei mit beliebigen Befehlen: Zusammengeführt zeigen beide dasselbe,
/// und wer nichts geändert hat, bekommt genau die Fassung des anderen.
#[test]
fn two_computers_end_up_the_same() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 12));
    let specs = all_specs();
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-zwei-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (one, two) = (dir.join("Plan.mm"), dir.join("Plan-LAPTOP.mm"));
    let whole = |m: &Map| {
        // gerundet, wie es in der Datei steht
        let m = &mindfrei_core::mm::parse(&mindfrei_core::mm::write(m)).unwrap();
        let mut v = content(m, true);
        v.push(format!("{:?}", m.style));
        for p in &m.pages {
            v.push(p.title.clone());
            v.extend(content(&p.map, true));
            v.push(format!("{:?}", p.map.style));
        }
        v
    };
    let mut wrong = BTreeMap::<String, String>::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..8 {
            let _ = (std::fs::remove_file(&one), std::fs::remove_file(&two));
            commands::settled(seed).save_to(one.clone()).unwrap();
            let idle = Session::open(&one).unwrap();
            let (mut a, mut b) = (idle.clone(), idle.clone());
            (a.author, b.author) = ("Kim".into(), "Lee".into());
            let mut did = Vec::new();
            for s in [&mut a, &mut b] {
                for _ in 0..1 + r.u(2) {
                    let (id, p) = any_step(&mut r, &specs, s);
                    if !["file.", "page.", "edit.", "macro."].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                        did.push((id, format!("{} {id} {p:.160}", s.author)));
                    }
                }
            }
            a.save_to(one.clone()).unwrap();
            b.save_to(two.clone()).unwrap();
            let mut c = idle.clone();
            c.merge_file(&two).unwrap();
            let name = did.iter().map(|d| d.0).collect::<Vec<_>>().join(" + ");
            let how = || format!("Startwert {seed}: {}", did.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join("; "));
            let mut note = |what: &str, x: &Map, y: &Map| {
                let (x, y) = (whole(x), whole(y));
                if x != y {
                    wrong.entry(format!("{what}: {name}")).or_insert_with(|| format!("{}\n     {}", how(), first_difference(&x, &y)));
                }
            };
            note("nur übernommen", &b.map, &c.map);
            a.merge_file(&two).unwrap();
            b.merge_file(&one).unwrap();
            note("zusammengeführt", &a.map, &b.map);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    for (what, how) in wrong.iter().take(15) {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Einer ändert etwas, übernimmt die Fassung des anderen und nimmt seine Schritte zurück: Dann steht genau
/// die Fassung des anderen da, und Wiederholen führt zum gemeinsamen Stand zurück.
#[test]
fn undo_after_a_merge_leaves_the_others_work() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 12));
    let specs = all_specs();
    let dir = std::env::temp_dir().join(format!("mindfrei-fuzz-danach-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let one = dir.join("Plan.mm");
    let whole = |m: &Map| {
        let m = &mindfrei_core::mm::parse(&mindfrei_core::mm::write(m)).unwrap();
        // jeder bleibt auf seiner Seite: nach der Reihenfolge vergleichen, nicht nach der offenen
        let mut v = m.page_titles();
        for p in (0..m.page_count()).filter_map(|i| m.page(i)) {
            v.extend(content(p, true));
            v.push(format!("{:?}", p.style));
        }
        v
    };
    let mut wrong = BTreeMap::<String, String>::new();
    let mut ran = 0;
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        for _ in 0..8 {
            let _ = std::fs::remove_file(&one);
            let mut start = commands::settled(seed);
            start.execute("track.set", json!({"on": r.u(4) == 0})).unwrap();
            if r.u(3) == 0 {
                // bis 0.8.0 trug eine kopierte Seite dieselbe Kennung wie ihre Vorlage
                start.execute("page.add", json!({"copy": true, "title": r.of(&["Kopie", "Seite 1"])})).unwrap();
                if r.u(2) == 0 {
                    start.map.nodes[start.map.root].uid = start.map.page(0).unwrap().nodes[0].uid.clone();
                }
            }
            start.save_to(one.clone()).unwrap();
            let idle = Session::open(&one).unwrap();
            let (mut a, mut b) = (idle.clone(), idle.clone());
            (a.author, b.author) = ("Kim".into(), "Lee".into());
            let mut did = Vec::new();
            for s in [&mut a, &mut b] {
                let want = 1 + r.u(3);
                // die meisten zufälligen Befehle gehen an ihrer Stelle nicht oder ändern nichts
                for _ in 0..60 {
                    if s.undo.len() >= want {
                        break;
                    }
                    let (id, p) = any_step(&mut r, &specs, s);
                    if !["file.", "edit.", "macro."].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                        did.push((id, format!("{} {id} {p:.160}", s.author)));
                    }
                }
            }
            b.execute("file.save", json!({})).unwrap();
            let steps = a.undo.len();
            if steps == 0 || a.take_over(&std::fs::read(&one).unwrap()).is_err() {
                continue;
            }
            let both = a.map.clone();
            ran += usize::from(whole(&both) != whole(&b.map) && whole(&b.map) != whole(&idle.map));
            let name = did.iter().map(|d| d.0).collect::<Vec<_>>().join(" + ");
            let how = || format!("Startwert {seed}: {}", did.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join("; "));
            let mut note = |what: &str, x: &Map, y: &Map| {
                let (x, y) = (whole(x), whole(y));
                if x != y {
                    wrong.entry(format!("{what}: {name}")).or_insert_with(|| format!("{}\n     {}", how(), first_difference(&x, &y)));
                }
            };
            for _ in 0..steps {
                a.execute("edit.undo", json!({})).unwrap();
            }
            note("zurück", &b.map, &a.map);
            for _ in 0..steps {
                a.execute("edit.redo", json!({})).unwrap();
            }
            note("wiederholt", &both, &a.map);
            // gespeichert und vom anderen übernommen sehen beide dasselbe
            a.execute("file.save", json!({})).unwrap();
            b.take_over(&std::fs::read(&one).unwrap()).unwrap();
            note("bei beiden", &both, &b.map);
            let mut idle = idle;
            idle.take_over(&std::fs::read(&one).unwrap()).unwrap();
            note("beim Dritten", &both, &idle.map);
            if b.dirty || idle.dirty {
                wrong.entry(format!("nur übernommen, trotzdem zu speichern: {name}")).or_insert_with(how);
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    for (what, how) in wrong.iter().take(15) {
        println!("FUND {what}\n     {how}");
    }
    assert!(ran as u64 > count * 4, "zu selten haben beide etwas geändert: {ran}");
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Wer von einer Aufgabe abhängt, beginnt nach jedem Befehl noch nach ihrem Ende.
#[test]
fn followers_never_start_too_early() {
    use mindfrei_core::plan;
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let early = |m: &Map| -> Vec<String> {
        let dates = |i: usize| { let (s, e) = plan::dates_of(&m.nodes[i]); (s.or(e), e.or(s)) };
        let bad = plan::links(m).into_iter().filter(|l| {
            let (Some(end), Some(start)) = (dates(l.from).1, dates(l.to).0) else { return false };
            // Tag 0 war ein Donnerstag
            let gap = (end + 1..start).filter(|d| (d + 3).rem_euclid(7) < 5).take(l.lag as usize).count();
            start <= end || gap < l.lag as usize
        });
        bad.map(|l| format!("{} -> {} ({}): {:?} {:?}", l.from, l.to, l.lag, plan::dates_of(&m.nodes[l.from]), plan::dates_of(&m.nodes[l.to]))).collect()
    };
    let mut wrong = BTreeMap::<String, String>::new();
    let mut moved = 0;
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut start = commands::settled(seed);
        let dated: Vec<usize> = start.map.preorder().into_iter().filter(|&n| start.map.nodes[n].attr("Start").is_some()).collect();
        for _ in 0..6 {
            let _ = start.execute("task.link", json!({"from": r.of(&dated), "to": r.of(&dated), "lag": r.u(3)}));
        }
        assert!(early(&start.map).is_empty(), "Startwert {seed}: {:?}", early(&start.map));
        for _ in 0..80 {
            let mut s = start.clone();
            let (id, p) = if r.u(3) == 0 {
                let day = format!("2026-0{}-{:02}", 1 + r.u(9), 1 + r.u(28));
                let key = r.of(&["start", "end", "Start", "Ende", "duration"]);
                (r.of(&["node.task", "node.attribute"]), json!({"id": r.of(&dated), key: day, "name": r.of(&["Start", "Ende"]), "value": day}))
            } else {
                any_step(&mut r, &specs, &s)
            };
            if s.execute(id, p.clone()).is_err() || s.map == start.map {
                continue;
            }
            moved += u32::from(dated.iter().any(|&i| s.map.nodes.get(i).is_some_and(|n| n.alive) && plan::dates_of(&s.map.nodes[i]) != plan::dates_of(&start.map.nodes[i])));
            let bad = early(&s.map);
            if !bad.is_empty() {
                wrong.entry(id.to_string()).or_insert_with(|| format!("Startwert {seed}: {p:.200}\n     {}", bad.join("; ")));
            }
        }
    }
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(moved > 10, "nur {moved} Termine geändert");
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Der Punkt mit allem darunter, in Leserichtung.
fn branch(m: &Map, id: usize) -> Vec<usize> {
    let depth = m.depth(id);
    let mut rest = m.preorder().into_iter().skip_while(|&i| i != id);
    let first = rest.next();
    first.into_iter().chain(rest.take_while(|&i| m.depth(i) > depth)).collect()
}

/// Tiefe und Text jedes Punkts ab `id`, ein Leerraum je Lücke.
fn outline(m: &Map, id: usize) -> Vec<(usize, String)> {
    let base = m.depth(id);
    branch(m, id).into_iter().map(|i| (m.depth(i) - base, m.nodes[i].text.split_whitespace().collect::<Vec<_>>().join(" "))).collect()
}

/// Kopieren und Einfügen, Ausschneiden und Einfügen, Duplizieren und der Umweg über ein anderes Programm:
/// Das Eingefügte gleicht dem Kopierten, und sonst ändert sich nichts.
#[test]
fn the_clipboard_loses_nothing() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let mut wrong = 0;
    let mut ran: BTreeMap<&str, u32> = BTreeMap::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        for _ in 0..r.u(8) {
            let (id, p) = any_step(&mut r, &specs, &s);
            if !["file.", "page.", "edit.", "macro."].iter().any(|x| id.starts_with(x)) {
                let _ = s.execute(id, p);
            }
        }
        s.map.set_tracking(false);
        // was in Gliederungen und HTML eine Bedeutung haben könnte
        for id in s.map.preorder().into_iter().skip(1) {
            if r.u(4) == 0 {
                s.map.nodes[id].text = r.of(&["#ff8800", "#Stichwort", "1. Januar", "2.5 kg", "- minus", "-5 °C", "* Stern", "> 5", "a & b < c > d", "&amp;", "C# lernen", "Zeile 1\nZeile 2", "a) Punkt", "[x] fertig", "**nicht fett**", "Ende #", "http://example.org/a_b_c"]).to_string();
            }
        }
        let place = |m: &Map, id: usize| m.preorder().iter().position(|&i| i == id).unwrap();
        for id in s.map.preorder().into_iter().skip(1) {
            let size = branch(&s.map, id).len();
            let whole = content(&s.map, false);
            let at = place(&s.map, id);
            let own = whole[at..at + size].to_vec();
            let mut tell = |what: &'static str, a: &[String], b: &[String]| {
                *ran.entry(what).or_default() += 1;
                if a != b {
                    wrong += 1;
                    if wrong <= 12 {
                        println!("FUND {what}, Startwert {seed}, Punkt {id}\n     {}", first_difference(a, b));
                    }
                }
            };
            for (what, cmds) in [("kopieren", vec![("edit.copy", json!({"id": id})), ("edit.paste", json!({"id": id, "behind": true}))]), ("duplizieren", vec![("edit.duplicate", json!({"id": id}))])] {
                let mut t = s.clone();
                if cmds.into_iter().any(|(c, p)| t.execute(c, p).is_err()) {
                    continue;
                }
                let mut now = content(&t.map, false);
                let new = place(&t.map, t.sel);
                let copy: Vec<String> = now.drain(new..new + size.min(now.len() - new)).collect();
                tell(what, &own, &copy);
                tell("Rest der Mindmap", &whole, &now);
            }
            let kids = &s.map.nodes[s.map.nodes[id].parent.unwrap()].children;
            if let Some(before) = kids.iter().position(|&k| k == id).filter(|&i| i > 0).map(|i| kids[i - 1]) {
                let mut t = s.clone();
                if t.execute("edit.cut", json!({"id": id})).is_ok() && t.execute("edit.paste", json!({"id": before, "behind": true})).is_ok() {
                    tell("ausschneiden", &whole, &content(&t.map, false));
                }
            }
            let mut t = s.clone();
            let Ok(v) = t.execute("edit.copy", json!({"id": id, "html": true})) else { continue };
            // ein Punkt ohne Text (nur Bild) hat in einer Gliederung keine Zeile
            if outline(&s.map, id).iter().any(|l| l.1.is_empty()) {
                continue;
            }
            let lines = |v: Vec<(usize, String)>| v.into_iter().map(|(d, t)| format!("{d} {t}")).collect::<Vec<_>>();
            let shown = lines(outline(&s.map, id));
            for (what, p) in [("über Text", json!({"id": t.map.root, "text": v["text"]})), ("über HTML", json!({"id": t.map.root, "text": v["text"], "html": v["html"]}))] {
                // im bloßen Text sind solche Anfänge gewollte Aufzählungen und Überschriften
                let marked = |l: &String| [" - ", " * ", " 1. ", " a) ", " **", " [x]", " # ", " ## "].iter().any(|m| l[1..].starts_with(m) || l[2.min(l.len())..].starts_with(m));
                if (what == "über Text" || size == 1) && shown.iter().any(marked) {
                    continue;
                }
                let mut t = t.clone();
                if t.execute("edit.paste", p).is_ok() {
                    tell(what, &shown, &lines(outline(&t.map, t.sel)));
                }
            }
        }
    }
    println!("{ran:?}");
    assert!(ran.len() == 6, "{ran:?}");
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Keine zwei Punkte der Datei tragen nach beliebigen Befehlen dieselbe Kennung, auch nicht auf zwei Seiten.
#[test]
fn no_two_topics_share_an_identifier() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 12));
    let specs = all_specs();
    let twice = |m: &Map| {
        let mut seen = std::collections::HashSet::new();
        (0..m.page_count()).filter_map(|i| m.page(i)).flat_map(|p| p.preorder().into_iter().filter(|&i| !p.marked_deleted(i)).map(|i| p.nodes[i].uid.clone()).collect::<Vec<_>>()).find(|u| !u.is_empty() && !seen.insert(u.clone()))
    };
    let mut wrong = BTreeMap::<String, String>::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        s.map.name_nodes();
        let mut did: Vec<(&str, String)> = Vec::new();
        for _ in 0..300 {
            let (id, p) = match r.u(12) {
                0 => ("page.add", json!({"copy": r.u(2) == 0})),
                1 => ("page.switch", json!({"delta": 1})),
                2 => (r.of(&["edit.undo", "edit.redo"]), json!({})),
                3 => (r.of(&["edit.copy", "edit.cut", "edit.paste", "edit.duplicate", "node.duplicate"]), json!({"id": s.map.preorder()[r.u(s.map.preorder().len())]})),
                _ => any_step(&mut r, &specs, &s),
            };
            if id.starts_with("file.") || id.starts_with("macro.") || s.execute(id, p.clone()).is_err() {
                continue;
            }
            did.push((id, format!("{id} {p:.120}")));
            if let Some(u) = twice(&s.map) {
                let last: Vec<&str> = did.iter().rev().take(12).map(|d| d.1.as_str()).collect();
                wrong.entry(id.to_string()).or_insert_with(|| format!("Startwert {seed}, {u}: {}", last.join(" <= ")));
                break;
            }
        }
    }
    for (what, how) in wrong.iter().take(20) {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Blättern ändert nichts am Inhalt: Nach einmal durch alle Seiten steht die Datei wie vorher.
#[test]
fn turning_pages_changes_nothing() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 12));
    let specs = all_specs();
    let mut wrong = BTreeMap::<String, String>::new();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        let mut did: Vec<String> = Vec::new();
        // Blättern darf einer unbenannten Seite ihren gezeigten Namen fest geben
        let content = |m: &Map| ((0..m.page_count()).filter_map(|i| m.page(i)).map(|p| (p.root, p.nodes.clone(), p.arrows.clone(), p.style.clone())).collect::<Vec<_>>(), m.page_titles(), m.page_index);
        for _ in 0..120 {
            let (id, p) = match r.u(10) {
                0 => ("page.add", json!({"copy": r.u(2) == 0})),
                1 => ("page.switch", json!({"delta": 1})),
                2 => ("track.set", json!({"on": r.u(2) == 0})),
                3 => (r.of(&["edit.copy", "edit.paste", "node.duplicate", "node.delete"]), json!({"id": s.map.preorder()[r.u(s.map.preorder().len())]})),
                _ => any_step(&mut r, &specs, &s),
            };
            if id.starts_with("file.") || id.starts_with("macro.") || s.execute(id, p.clone()).is_err() {
                continue;
            }
            did.push(format!("{id} {p:.100}"));
            if r.u(8) == 0 && s.map.page_count() > 1 {
                let before = s.map.clone();
                for _ in 0..before.page_count() {
                    let _ = s.execute("page.switch", json!({"delta": 1}));
                }
                if content(&s.map) != content(&before) {
                    let last: Vec<&String> = did.iter().rev().take(8).collect();
                    wrong.entry(id.to_string()).or_insert_with(|| format!("Startwert {seed}: {last:?}"));
                    break;
                }
            }
        }
    }
    for (what, how) in wrong.iter().take(20) {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}

/// Auch über mehrere Seiten: Auf jeder Seite alles abgelehnt steht die Datei wie vor dem Nachverfolgen.
#[test]
fn rejecting_on_every_page_brings_back_the_old_file() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let mut wrong = 0;
    let all = |m: &Map| (0..m.page_count()).map(|i| { let mut m = m.clone(); m.switch_page(i).unwrap(); content(&m, false) }).collect::<Vec<_>>();
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        s.execute("page.add", json!({"copy": true})).unwrap();
        if r.u(2) == 0 { s.execute("page.add", json!({"copy": r.u(2) == 0})).unwrap(); }
        let before = all(&s.map);
        s.execute("track.set", json!({"on": true})).unwrap();
        let mut did = Vec::new();
        for _ in 0..2 + r.u(8) {
            s.author = r.of(&["Kim", "Lee"]).into();
            let (id, p) = match r.u(8) {
                0 => ("page.switch", json!({"delta": 1})),
                1 => ("edit.replace", json!({"find": r.of(&["a","e","Ast","1"]), "replace": r.of(&["x","", "ee"]), "all": true, "allPages": true, "notes": true})),
                _ => any_step(&mut r, &specs, &s),
            };
            if !(id != "page.switch" && ["file.", "page.", "macro.", "track.", "node.lock", "edit.undo", "edit.redo"].iter().any(|x| id.starts_with(x))) && s.execute(id, p.clone()).is_ok() { did.push(format!("{id} {p:.100}")); }
        }
        let locked = (0..s.map.page_count()).any(|i| { let m = s.map.page(i).unwrap(); m.changes().iter().any(|e| m.nodes[e.id].locked()) });
        if locked { continue; }
        let mut err = None;
        for i in 0..s.map.page_count() {
            let _ = s.execute("page.switch", json!({"index": i}));
            if s.map.has_changes() { if let Err(e) = s.execute("track.rejectAll", json!({})) { err = Some(e); } }
        }
        let after = all(&s.map);
        if err.is_some() || before != after {
            wrong += 1;
            if wrong <= 6 {
                let i = (0..before.len()).find(|&i| before[i] != after[i]);
                println!("FUND Startwert {seed}: {} {err:?}\n     Seite {i:?} {:?}", did.join("; "), i.map(|i| first_difference(&before[i], &after[i])));
            }
        }
    }
    assert_eq!(wrong, 0, "{wrong} Funde");
}

/// Alles rückgängig führt an den Anfang, alles wiederholen wieder ans Ende, auch mit Blättern und Seiten.
#[test]
fn all_the_way_back_and_forth() {
    let (from, count) = (setting("FUZZ_SEED", 1), setting("FUZZ_COUNT", 40));
    let specs = all_specs();
    let pages = |m: &Map| ((0..m.page_count()).map(|i| { let mut m = m.clone(); m.switch_page(i).unwrap(); content(&m, true) }).collect::<Vec<_>>(), m.page_titles());
    let mut wrong = 0;
    for seed in from..from + count {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = commands::settled(seed);
        s.map.name_nodes();
        let (start, depth) = (pages(&s.map), s.undo.len());
        let mut did = Vec::new();
        let mut tracked = false;
        for _ in 0..30 {
            let (id, p) = match r.u(10) {
                0 => ("page.add", json!({"copy": r.u(2) == 0})),
                1 => ("page.switch", json!({"delta": 1})),
                2 => ("track.set", json!({"on": r.u(2) == 0})),
                _ => any_step(&mut r, &specs, &s),
            };
            if !["file.", "macro.", "edit.undo", "edit.redo"].iter().any(|x| id.starts_with(x)) && s.execute(id, p.clone()).is_ok() {
                tracked |= id.starts_with("track.");
                did.push(format!("{id} {p:.90}"));
            }
        }
        let end = pages(&s.map);
        let mut steps = 0;
        while s.undo.len() > depth && s.execute("edit.undo", json!({})).is_ok() {
            steps += 1;
        }
        let back = pages(&s.map);
        for _ in 0..steps {
            let _ = s.execute("edit.redo", json!({}));
        }
        // das Ein- und Ausschalten der Aufzeichnung nimmt Rückgängig nicht zurück
        if (!tracked && back != start) || pages(&s.map) != end {
            wrong += 1;
            if wrong <= 6 {
                println!("FUND Startwert {seed}: {}", did.join("; "));
            }
        }
    }
    assert_eq!(wrong, 0, "{wrong} Funde");
}
