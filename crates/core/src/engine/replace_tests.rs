use super::*;
use crate::matching::{replace, Matching};

/// Text nach dem Ersetzen; `None`, wenn nichts zu ersetzen war
fn text_of(t: &str, find: &str, rep: &str, all: bool, how: Matching) -> Option<String> {
    replace(t, find, rep, all, how).map(|r| r.0)
}

const ANY: Matching = Matching { case: false, word: false, pattern: false };
const CASE: Matching = Matching { case: true, ..ANY };

#[test]
fn replace_counts_occurrences_including_notes() {
    let mut s = Session::new(Map::new("İ A a A"));
    let id = s.map.root;
    s.map.nodes[id].note = "a a".into();
    let v = s.execute("edit.replace", json!({"find":"a", "replace":"aa", "notes":true})).unwrap();
    assert_eq!(v["replaced"], 5);
    assert_eq!(s.map.nodes[id].text, "İ Aa aa Aa");
    assert_eq!(s.map.nodes[id].note, "aa aa");
    assert_eq!(s.undo.len(), 1);
    assert_eq!(replace("AAa", "A", "A", true, CASE).unwrap().1, 2);
}

/// Wie in Word ändert „Ersetzen“ auch Tabellen und Beschriftungen, einzeln immer nur die erste Fundstelle.
#[test]
fn replace_reaches_everything_that_stands_on_the_map() {
    let mut m = Map::new("Mitte");
    let (a, b) = (m.add_child(m.root, "Rad"), m.add_child(m.root, "Ziel"));
    let n = &mut m.nodes[a];
    n.table = Some(vec![vec!["Rad".into(), "Lenker".into()]]);
    n.callout = Some("Rad fehlt".into());
    n.summary = Some("ein Rad".into());
    n.note = "Rad".into();
    m.arrows.push(crate::model::Arrow { from: a, to: b, label: "zum Rad".into(), color: None, bend: None, look: None });
    let mut s = Session::new(m);
    assert_eq!(s.map.search("Rad").iter().map(|h| h.field.as_str()).collect::<Vec<_>>(), ["text", "cell", "note", "callout", "summary", "arrow"]);
    s.sel = a;
    let v = s.execute("edit.replace", json!({"find": "Rad", "replace": "Reifen", "all": false, "notes": true})).unwrap();
    assert_eq!((&v["replaced"], s.map.nodes[a].text.as_str(), s.map.nodes[a].note.as_str()), (&json!(1), "Reifen", "Rad"));
    let v = s.execute("edit.replace", json!({"find": "Rad", "replace": "Reifen"})).unwrap();
    assert_eq!(v["replaced"], 4);
    assert_eq!(s.map.written(a, true), ["Reifen", "Reifen", "Lenker", "Reifen fehlt", "ein Reifen", "zum Reifen", "Rad"]);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.nodes[a].callout.as_deref(), Some("Rad fehlt"));
}

#[test]
fn table_paste_preserves_quotes_and_rolls_back_invalid_input() {
    let mut s = Session::new(Map::new("T"));
    s.execute("node.table", json!({"csv":"A,B\r\n\"x;y,z\",\"a\"\"b\"\r\n"})).unwrap();
    let saved = s.map.clone();
    let table = saved.nodes[saved.root].table.as_ref().unwrap();
    assert_eq!(table[1], ["x;y,z", "a\"b"]);
    for csv in ["\"offen".to_string(), "a;".repeat(crate::table::MAX_COLS), "a\n".repeat(crate::table::MAX_ROWS + 1)] {
        assert!(s.execute("node.table", json!({"csv":csv})).is_err());
        assert_eq!(s.map, saved);
        assert_eq!(s.undo.len(), 1);
    }
    let rows = crate::model::parse_table("A\tB\r\n\"a\nb\"\tc\r\n").unwrap();
    assert_eq!(rows[1], ["a\nb", "c"]);
    let rows = crate::model::parse_table("Rohr 5\";Preis, netto\n\"a;\"\"b\"\"\";2").unwrap();
    assert_eq!(rows, [["Rohr 5\"", "Preis, netto"], ["a;\"b\"", "2"]], "Zeichen mitten in der Zelle ist Text");
    s.execute("node.table", json!({"cells":[["A"],[""]]})).unwrap();
    assert_eq!(s.map.nodes[s.map.root].table.as_ref().unwrap().len(), 2);
    let saved = crate::mm::parse(&crate::mm::write(&s.map)).unwrap();
    assert_eq!(saved.nodes[saved.root].table, s.map.nodes[s.map.root].table);
}

#[test]
fn unicode_replace() {
    assert_eq!(text_of("İstanbul x", "x", "y", true, ANY).as_deref(), Some("İstanbul y"));
    assert_eq!(text_of("ẞtraße groß", "groß", "klein", true, ANY).as_deref(), Some("ẞtraße klein"));
    assert_eq!(text_of("Kelvin K k", "k", "_", true, ANY).as_deref(), Some("_elvin _ _"));
    assert_eq!(text_of("aXbXc", "x", "-", false, ANY).as_deref(), Some("a-bXc"));
}

#[test]
fn bad_ids_are_errors() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    assert!(s.execute("node.reparent", json!({"path": "0", "parent": 999})).is_err());
    assert!(s.execute("arrow.add", json!({"from": 1, "to": 999})).is_err());
    assert!(s.execute("node.linkTo", json!({"path": "0", "target": 999})).is_err());
    // Vorbedingung prüft das Ziel, nicht die Auswahl
    s.execute("node.addChild", json!({"path": "0", "text": "B"})).unwrap();
    s.sel = s.map.root;
    assert!(s.execute("format.bold", json!({"path": "0/0"})).is_ok());
    // Befehl ohne Wirkung: kein Verlaufsschritt
    let n = s.undo.len();
    s.execute("node.moveUp", json!({"path": "0/0"})).unwrap();
    assert_eq!(s.undo.len(), n);
}

#[test]
fn whole_words_only() {
    let word = Matching { word: true, ..ANY };
    let all = |t: &str, find: &str| text_of(t, find, "_", true, word);
    assert_eq!(all("Rad, Radweg, Fahrrad, rad", "rad").as_deref(), Some("_, Radweg, Fahrrad, _"));
    assert_eq!(all("Übung übungen", "übung").as_deref(), Some("_ übungen"));
    assert_eq!(all("ba a a", "a a").as_deref(), Some("ba _"), "die erste Stelle beginnt mitten im Wort");
    assert_eq!(all("C++ und C++11", "c++").as_deref(), Some("_ und _11"), "nach einem Pluszeichen endet das Wort");
    assert_eq!(all("Radweg", "rad"), None);
    assert_eq!(text_of("Rad rad", "rad", "_", true, Matching { case: true, word: true, ..ANY }).as_deref(), Some("Rad _"));
    let mut s = Session::new(Map::new("Rad Radweg"));
    let v = s.execute("edit.replace", json!({"find": "rad", "replace": "Bus", "wholeWord": true})).unwrap();
    assert_eq!((v["replaced"].as_u64(), s.map.nodes[s.map.root].text.as_str()), (Some(1), "Bus Radweg"));
}

/// Drei Seiten; offen ist die zweite.
fn three_pages() -> Session {
    let mut s = Session::new(Map::new("Rad eins"));
    for title in ["Zweite", "Dritte"] {
        s.execute("page.add", json!({"title": title})).unwrap();
        s.map.nodes[0].text = format!("Rad {title} Rad");
    }
    s.execute("node.lock", json!({"id": 0, "locked": true})).unwrap();
    s.execute("page.switch", json!({"index": 1})).unwrap();
    s.undo.clear();
    s
}

#[test]
fn all_pages_are_searched_counted_and_changed_in_one_step() {
    let mut s = three_pages();
    let v = s.execute("inspect.matches", json!({"query": "rad"})).unwrap();
    assert_eq!((&v["count"], &v["hits"][0]["page"]), (&json!(2), &json!(1)), "ohne Angabe nur die offene Seite");
    let v = s.execute("inspect.matches", json!({"query": "rad", "allPages": true})).unwrap();
    assert_eq!(v["hits"].as_array().unwrap().iter().map(|h| h["page"].as_u64().unwrap()).collect::<Vec<_>>(), [0, 1, 1, 2, 2]);
    assert_eq!(s.execute("inspect.words", json!({})).unwrap()["words"], 3);
    assert_eq!(s.execute("inspect.words", json!({"allPages": true})).unwrap()["words"], 8);
    assert!(s.execute("inspect.words", json!({"allPages": true, "id": 0})).is_err());

    let before = s.map.clone();
    let v = s.execute("edit.replace", json!({"find": "Rad", "replace": "Boot", "allPages": true})).unwrap();
    assert_eq!((&v["replaced"], &v["locked"]), (&json!(3), &json!([])));
    assert_eq!(v["pages"], json!([{"page": 0, "replaced": 1, "locked": []}, {"page": 1, "replaced": 2, "locked": []}, {"page": 2, "replaced": 0, "locked": [0]}]));
    let text = |s: &Session, j: usize| s.map.page(j).unwrap().nodes[0].text.clone();
    assert_eq!([text(&s, 0), text(&s, 1), text(&s, 2)], ["Boot eins", "Boot Zweite Boot", "Rad Dritte Rad"]);
    assert_eq!((s.undo.len(), s.map.page_index), (1, 1));
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map, before);
    // nur auf einer gesperrten anderen Seite: der Grund stimmt
    let e = s.execute("edit.replace", json!({"find": "Dritte", "replace": "x", "allPages": true})).unwrap_err();
    assert!(e.contains(LOCKED), "{e}");
    let e = s.execute("edit.replace", json!({"find": "Zebra", "replace": "x", "allPages": true})).unwrap_err();
    assert!(e.contains("auf keiner Seite"), "{e}");

    let v = s.execute("spell.replaceAll", json!({"word": "Rad", "with": "Zug", "allPages": true})).unwrap();
    assert_eq!(v, json!({"replaced": 3, "topics": 2, "locked": 1}));
    assert_eq!(text(&s, 0), "Zug eins");
    // ignoriert gilt für die Datei, gleich von welcher Seite aus
    s.execute("spell.ignore", json!({"word": "Zug"})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    assert_eq!(crate::spell::ignored(&s.map), ["Zug"]);
    s.execute("spell.ignore", json!({"word": "Zug", "remove": true})).unwrap();
    assert!(crate::spell::ignored(&s.map).is_empty());
}

/// Mit „Änderungen nachverfolgen“ steht auch auf den anderen Seiten, was ersetzt wurde.
#[test]
fn replacing_on_other_pages_is_tracked() {
    let mut s = three_pages();
    s.author = "Kim".into();
    s.execute("track.set", json!({"on": true})).unwrap();
    s.execute("edit.replace", json!({"find": "Rad", "replace": "Boot", "allPages": true})).unwrap();
    let marks: Vec<usize> = s.map.page_range(true).map(|j| s.map.page(j).unwrap().changes().len()).collect();
    assert_eq!((marks, s.map.changes_elsewhere()), (vec![1, 1, 0], 1));
    s.execute("track.rejectAll", json!({})).unwrap();
    assert_eq!(s.map.page(0).unwrap().nodes[0].text, "Rad eins");
    assert_eq!(s.map.page(1).unwrap().nodes[0].text, "Rad Zweite Rad");
    // die offene Seite ist unberührt, eine andere nicht
    s.execute("edit.replace", json!({"find": "eins", "replace": "zwei", "allPages": true})).unwrap();
    assert_eq!((s.map.has_changes(), s.map.changes_elsewhere()), (false, 1));
    s.execute("node.comment", json!({"id": 0, "text": "hier"})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    assert_eq!(s.execute("inspect.comments", json!({})).unwrap(), json!([]));
    assert_eq!(s.execute("inspect.comments", json!({"allPages": true})).unwrap()[0]["page"], 1);
}
