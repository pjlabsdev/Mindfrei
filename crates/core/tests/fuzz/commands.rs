//! Alle Befehle mit zufälligen Werten für die Parameter, die sie selbst nennen.

use super::*;
use mindfrei_core::engine::command_specs;
use mindfrei_core::mm;
use serde_json::Value;
use std::collections::BTreeMap;

/// Namen und Auswahlwerte aus der Beschreibung der Parameter: `dir: up|down` → („dir“, [up, down]),
/// bei freiwilligen mit einem Fragezeichen am Ende des Namens.
fn named(params: &str) -> Vec<(String, Vec<String>)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut found = Vec::new();
    for (i, _) in params.match_indices(':') {
        let free = if params[..i].ends_with('?') { "?" } else { "" };
        let before = params[..i].trim_end_matches('?');
        let start = before.rfind(|c: char| !word(c) && c != '|').map_or(0, |p| p + before[p..].chars().next().unwrap().len_utf8());
        let after = params[i + 1..].trim_start();
        let end = after.find(|c: char| !word(c) && !matches!(c, '|' | '-' | '.' | '#')).unwrap_or(after.len());
        let choices: Vec<String> = after[..end].split('|').filter(|c| !c.is_empty()).map(String::from).collect();
        for name in before[start..].split('|').filter(|n| !n.is_empty()) {
            found.push((format!("{name}{free}"), choices.clone()));
        }
    }
    for name in ["id", "row", "col", "ids", "index", "to"] {
        if params.contains(name) {
            // Zeile und Spalte brauchen die meisten Tabellenbefehle, den Rest nennt die Beschreibung nur nebenbei
            let free = if matches!(name, "row" | "col") { "" } else { "?" };
            found.push((format!("{name}{free}"), Vec::new()));
        }
    }
    found
}

/// Der Punkt, für den der Befehl gemeint ist: Tabellenbefehle treffen meist eine Tabelle.
fn point(r: &mut R, id: &str, s: &Session) -> usize {
    let all = s.map.preorder();
    let fits: Vec<usize> = all.iter().copied().filter(|&n| {
        let n = &s.map.nodes[n];
        match id.split('.').next() {
            Some("table") => n.table.is_some(),
            Some("image") => n.image.is_some(),
            Some("track") => !n.changes.is_empty(),
            _ => id.starts_with("node.comment") && n.has_comments(),
        }
    }).collect();
    if fits.is_empty() || r.u(6) == 0 { r.of(&all) } else { r.of(&fits) }
}

fn value(r: &mut R, name: &str, choices: &[String], s: &Session, deep: usize) -> Value {
    let points = s.map.preorder();
    match name {
        "id" | "parent" | "from" | "to" | "target" if r.u(8) > 0 => return json!(r.of(&points)),
        "icon" if r.u(4) > 0 => return json!(r.of(&["yes", "full-1", "full-2", "flag", "25%", "bookmark"])),
        "key" if r.u(5) > 0 => {
            let keys: Vec<String> = mindfrei_core::sources::bibliography(&s.map, true).into_iter().map(|q| q.0).collect();
            if !keys.is_empty() {
                return json!(r.of(&keys));
            }
        }
        "tag" | "tags" if r.u(4) > 0 => return json!(r.of(&["wichtig", "neu", "a,b"])),
        "ids" if r.u(6) > 0 => return json!((0..r.u(5)).map(|_| r.of(&points)).collect::<Vec<_>>()),
        "row" | "col" | "rows" | "cols" | "index" if r.u(5) > 0 => return json!(r.u(5)),
        _ => {}
    }
    let kind = choices.first().map_or("", String::as_str);
    if (matches!(kind, "string" | "Text" | "Tag" | "Name") || matches!(name, "text" | "name" | "find" | "replace" | "style" | "query" | "title")) && r.u(3) > 0 {
        return json!(r.of(&["wichtig", "neu", "x", "Punkt 1.1", "Kind", "a\tb\nc\td", "Ozean", "grid", "ä€😀", ""]));
    }
    if (matches!(kind, "n" | "number" | "Zahl" | "px") || kind.starts_with(|c: char| c.is_ascii_digit())) && r.u(3) > 0 {
        return json!(r.of(&[-1, 0, 1, 2, 3, 20, 100, 1200]));
    }
    if choices.len() > 1 && r.u(4) > 0 {
        let c = r.of(choices);
        return c.parse::<f64>().map_or(json!(c), |n| json!(n));
    }
    match r.u(18) {
        0 => Value::Null,
        1 => json!(true),
        2 => json!(false),
        3 => json!(-1),
        4 => json!(r.of(&[0.0, 0.5, 1.0, 12.0, 90.0, 100.0, 5000.0])),
        5 => json!(r.of(&[1e300, -1e300, 1e-300, 4294967296.0, f64::from(f32::MAX)])),
        6 => json!(u64::MAX),
        7 => json!(i64::MIN),
        8 => json!("#ff8800"),
        9 => json!(r.of(&["", " ", "x", "ä€😀", "a\u{301}\u{200d}\u{0}", "a|b;c=d,e:f%g", "\"<&>'", "\t\n\r", "]]>", "-", "0", "-1", "1e400", "NaN"])),
        10 => json!(r.of(&["2026-01-05", "2026-02-31", "0000-00-00", "9999-12-31", "99999-01-01", "-9999-01-01", "2026-01-05T25:61"])),
        11 => json!(r.of(&["=SUM(ABOVE)", "=1/0", "=((((", "\\frac{1}{", "**fett** _k", "# a\n## b", "a\tb\nc\td", "{seite}"])),
        12 => json!("ü".repeat(r.of(&[40, 400, 4000]))),
        13 => json!((0..r.u(4)).map(|_| r.u(6)).collect::<Vec<_>>()),
        14 => json!([[r.u(100), r.u(100)], [-5, 1e30]]),
        15 if deep < 2 => {
            let mut o = serde_json::Map::new();
            for k in ["name", "text", "x", "y", "color", "index", "value", "tags", "from", "to", "width", "set", "pos"] {
                if r.u(3) == 0 {
                    o.insert(k.into(), value(r, k, &[], s, deep + 1));
                }
            }
            Value::Object(o)
        }
        16 if deep < 2 => Value::Array((0..r.u(4)).map(|_| value(r, "", choices, s, deep + 1)).collect()),
        _ => choices.first().map_or(json!(r.u(20)), |c| json!(c)),
    }
}

/// Nicht im Zufallstest: Befehle, die Dateien oder die Einstellungen dieses Rechners anfassen.
fn touches_disk(id: &str, params: &str) -> bool {
    let store = ["file.", "sheet.", "app.", "macro.", "spell.", "grid.setDefault", "style.setDefault", "style.delete", "style.designGroups", "style.designFavorite", "style.colorFavorite", "format.setDefault", "color.", "colors.", "font.install", "logs.", "speech.read"];
    store.iter().any(|p| id.starts_with(p)) || ["xport", "mport", "save", "ompress"].iter().any(|w| id.contains(w)) || params.contains("atei")
}

/// Darf der Befehl mehr als die offene Seite ändern? Quellen gelten wie in Word dem ganzen Dokument.
fn other_pages(id: &str, p: &Value) -> bool {
    ["page.", "edit.", "source."].iter().any(|x| id.starts_with(x)) || p.get("allPages").and_then(Value::as_bool) == Some(true) || p.get("page").is_some() || matches!(id, "track.acceptAll" | "track.rejectAll")
}

/// Wie `sample`, dazu eine zweite Seite mit eigenem Inhalt und in jedem zweiten Lauf, was viele Befehle
/// erst voraussetzen: Quellen, eine gespeicherte Ansicht, Regeln, Summen, freie Themen, offene Änderungen.
fn paged(seed: u64) -> Session {
    let mut s = sample();
    if seed % 2 == 0 {
        let a = s.map.nodes[s.map.root].children.clone();
        let free: Vec<Value> = ["Frei 1", "Frei 2", "Frei 3"].iter().map(|t| s.execute("node.addChild", json!({"id": 0, "text": t})).unwrap()["id"].clone()).collect();
        for (i, id) in free.iter().enumerate() {
            s.execute("node.float", json!({"id": id, "x": 40.0 * i as f64, "y": 300.0})).unwrap();
        }
        for (id, p) in [
            ("source.add", json!({"title": "Buch", "authors": ["Muster, Max"], "year": "2020"})),
            ("filter.set", json!({"tags": ["neu"]})),
            ("view.save", json!({"name": "neu"})),
            ("rules.add", json!({"name": "neu", "when": {"tags": ["neu"]}, "look": {"fill": "#ffcc00"}})),
            ("sums.set", json!({"sums": [{"name": "", "how": "sum"}]})),
            ("node.set", json!({"id": a[3], "text": "Erste Zeile\nZweite Zeile\nMiete 800 €"})),
            ("node.boundary", json!({"id": a[0]})),
            ("node.summary", json!({"id": a[1], "text": "Kurz"})),
            ("track.set", json!({"on": true})),
            ("node.set", json!({"id": a[2], "text": "geändert"})),
            ("node.addChild", json!({"id": a[2], "text": "eingefügt"})),
            ("node.font", json!({"id": a[0], "bold": true, "italic": true})),
            ("node.delete", json!({"id": s.map.nodes[a[1]].children[0]})),
            ("node.reparent", json!({"id": s.map.nodes[a[1]].children[1], "parent": a[3]})),
        ] {
            s.execute(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
        }
    }
    s.execute("page.add", json!({"copy": true, "title": "Zweite"})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    s
}

/// Wie `paged`, aber ohne offene Änderungen: Ausgaben lassen Gelöschtes weg, auch wenn es noch vermerkt ist.
pub(super) fn settled(seed: u64) -> Session {
    let mut s = paged(seed);
    let _ = s.execute("track.acceptAll", json!({}));
    s.execute("track.set", json!({"on": false})).unwrap();
    s.dirty = false;
    s
}

/// Schreibt eine kleine Liste auf den Datenträger: Wie lange das dauert, liegt am Rechner.
fn keeps_a_list(id: &str) -> bool {
    matches!(id, "autocorrect.add" | "autocorrect.remove")
}

/// Ein Befehl mit den Namen und Auswahlwerten seiner Parameter.
pub(super) type Spec = (&'static str, Vec<(String, Vec<String>)>);

pub(super) fn all_specs() -> Vec<Spec> {
    command_specs().iter().filter(|c| !touches_disk(c.id, c.params)).map(|c| (c.id, named(c.params))).collect()
}

/// Sinnvolle Angaben für Befehle, die mit zufälligen fast nie etwas tun.
fn sensible(r: &mut R, id: &str, s: &Session) -> Option<Value> {
    let root = &s.map.nodes[s.map.root].children;
    let dated: Vec<usize> = s.map.preorder().into_iter().filter(|&n| s.map.nodes[n].attr("Start").is_some()).collect();
    let after: Vec<usize> = s.map.preorder().into_iter().filter(|&n| s.map.nodes[n].prop(mindfrei_core::model::P_AFTER).is_some()).collect();
    let n = r.u(3);
    let mut p = match id {
        "table.sort" => json!({"keys": [{"col": n, "type": r.of(&["text", "number", "date"]), "desc": r.u(2) == 0}, {"col": r.u(3)}], "header": r.u(2) == 0}),
        "table.calc" => json!({"fn": r.of(&["sum", "avg", "count", "max", "min"]), r.of(&["row", "col"]): n, "write": r.u(4) > 0}),
        "table.format" => json!({"row": n, "col": r.u(3), "bold": r.u(2) == 0, "color": "#ff8800", "align": r.of(&["left", "center", "right"])}),
        "table.merge" | "table.splitCells" | "table.split" | "table.insertCells" | "table.deleteCells" => json!({"row": n, "col": r.u(3), "rows": 1 + r.u(2), "cols": 1 + r.u(3), "shift": r.of(&["right", "down", "left", "up"])}),
        "table.cell" => json!({"row": n, "col": r.u(3), "text": r.of(&["12", "3,5", "2026-01-05", "Äpfel", "zehn", ""])}),
        "table.formula" => json!({"row": n, "col": r.u(3), "formula": r.of(&["=SUM(ABOVE)", "=A1*B2", "=AVERAGE(A1:B3)", "=IF(A1>2;1;0)", "=A1/0", "=SUM(LEFT)"])}),
        "image.transform" => json!({"rotate": r.of(&[0, 90, 180, 270]), "flipH": r.u(2) == 0, "crop": [0.1, 0.2, 0.5, 0.6]}),
        "filter.set" => json!({r.of(&["tags", "icons", "owners"]): ["neu"], "text": r.of(&["", "Punkt"])}),
        "source.set" => json!({"key": value(r, "key", &[], s, 0), "source": {"title": "Neu", "authors": ["Beispiel, Bea"]}}),
        "source.remove" => json!({"key": value(r, "key", &[], s, 0)}),
        "style.design" => json!({"name": r.of(mindfrei_core::edraw::designs()).name}),
        "task.link" if !dated.is_empty() => json!({"from": r.of(&dated), "to": r.of(&dated), "lag": n}),
        "task.unlink" if !after.is_empty() => json!({"to": r.of(&after)}),
        "node.alignFree" => json!({"ids": root.iter().filter(|&&i| s.map.nodes[i].free.is_some()).collect::<Vec<_>>(), "mode": r.of(&["left", "center", "right", "top", "middle", "bottom", "distributeH", "distributeV"])}),
        "image.adjust" => json!({"brightness": r.of(&[-1, 0, 20, 100]), "contrast": r.of(&[-50, 0, 50])}),
        "image.frame" => json!({"width": n, "color": "#ff8800", "radius": r.of(&[0, 8, 400])}),
        "tags.rename" => json!({"from": r.of(&["neu", "wichtig"]), "to": r.of(&["neu", "wichtig", "", "Drei"])}),
        "node.split" if !root.is_empty() => json!({"id": r.of(root), "by": r.of(&["lines", "sentences", " "])}),
        "view.apply" | "view.remove" => json!({"name": "neu"}),
        _ => return None,
    };
    if ["table.", "image."].iter().any(|x| id.starts_with(x)) {
        let at = point(r, id, s);
        p["id"] = json!(at);
        if id.starts_with("image.") {
            p["ids"] = json!([at]);
        }
    }
    Some(p)
}

/// Ein zufälliger Befehl mit zufälligen Werten.
pub(super) fn any_step(r: &mut R, specs: &[Spec], s: &Session) -> (&'static str, Value) {
    let (id, names) = &specs[r.u(specs.len())];
    if r.u(2) == 0 {
        if let Some(p) = sensible(r, id, s) {
            return (id, p);
        }
    }
    let mut p = serde_json::Map::new();
    for (name, choices) in names {
        // was der Befehl braucht, fehlt nur selten
        let name = name.trim_end_matches('?').to_string();
        let must = names.iter().any(|n| n.0 == name) && !p.contains_key(&name);
        if r.u(if must { 12 } else { 3 }) > 0 || name == "id" {
            let v = if name == "id" && r.u(8) > 0 { json!(point(r, id, s)) } else { value(r, &name, choices, s, 0) };
            p.insert(name, v);
        }
    }
    (id, Value::Object(p))
}

#[test]
fn commands_survive_their_own_parameters() {
    // nie die AutoKorrektur dessen, der die Tests startet
    let list = std::env::temp_dir().join(format!("mindfrei-fuzz-{}.json", std::process::id()));
    mindfrei_core::autocorrect::own::set_file(list.clone());
    let specs = all_specs();
    let mut wrong = BTreeMap::<String, String>::new();
    // je Befehl: gelaufen und davon mit einer Änderung
    let mut runs = BTreeMap::<&str, (u32, u32)>::new();
    let from = setting("FUZZ_SEED", 1);
    for seed in from..from + setting("FUZZ_COUNT", 12) {
        let mut r = R(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = paged(seed);
        for step in 0..250 {
            let (id, p) = any_step(&mut r, &specs, &s);
            let short = |p: &Value| p.to_string().chars().take(400).collect::<String>();
            let began = std::time::Instant::now();
            let undo = s.revision();
            let before = s.map.clone();
            let ran = s.execute(id, p.clone());
            let mut note = |what: String| {
                wrong.entry(format!("{id}: {what}")).or_insert_with(|| format!("Startwert {seed}: {}", short(&p)));
            };
            if ran.as_ref().is_err_and(|e| e.contains("interner Fehler")) {
                note("interner Fehler".into());
            }
            if ran.is_err() && s.map != before {
                note("Fehler, aber die Map ist geändert".into());
            }
            if began.elapsed().as_secs_f32() > 3.0 && !keeps_a_list(id) {
                note(format!("langsam, {:.1} s", began.elapsed().as_secs_f32()));
            }
            if let Err(e) = &ran {
                if std::env::var("FUZZ_ERRORS").is_ok() {
                    println!("ABGELEHNT {e:.90}");
                }
            }
            let count = runs.entry(id).or_default();
            count.0 += u32::from(ran.is_ok());
            count.1 += u32::from(s.map != before);
            if s.revision() == undo && s.map == before {
                continue;
            }
            // was einem Punkt oder der Map gilt, bleibt auf der offenen Seite
            let place = |m: &mindfrei_core::model::Map| (m.page_index, m.pages.len());
            if place(&before) == place(&s.map) && !other_pages(id, &p) {
                for (old, new) in before.pages.iter().zip(&s.map.pages) {
                    if old.map != new.map {
                        note("ändert eine andere Seite".into());
                    }
                }
            }
            // Rückgängig führt genau zurück, Wiederholen genau wieder hin
            if s.revision() != undo && !id.starts_with("edit.") {
                let after = s.map.clone();
                let back = s.execute("edit.undo", json!({})).is_ok() && s.map == before;
                let again = s.execute("edit.redo", json!({})).is_ok() && s.map == after;
                if !back || !again {
                    note(format!("Rückgängig stimmt: {back}, Wiederholen stimmt: {again}"));
                }
            }
            let text = mm::write(&s.map);
            match mm::parse(&text) {
                Err(e) => note(format!("Datei unlesbar: {}", e.0)),
                Ok(back) => {
                    let again = mm::write(&back);
                    if again != text {
                        let at = again.lines().zip(text.lines()).find(|(a, b)| a != b);
                        note(format!("nach dem Speichern anders: {:.300} | {:.300}", at.map_or("", |l| l.1), at.map_or("", |l| l.0)));
                        s = paged(seed);
                    }
                }
            }
            if step % 40 == 39 || s.map.nodes.len() > 400 {
                s = paged(seed);
            }
        }
    }
    let _ = std::fs::remove_file(list);
    for (id, (ran, changed)) in &runs {
        println!("{id}: {ran} gelaufen, {changed} mit Änderung");
    }
    for (what, how) in &wrong {
        println!("FUND {what}\n     {how}");
    }
    assert!(wrong.is_empty(), "{} Funde", wrong.len());
}
