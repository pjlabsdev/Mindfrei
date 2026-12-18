use super::*;

#[test]
fn splits_words() {
    let w: Vec<&str> = words("Hallo Welt, E-Mail an x@y.at: 3 Äpfel (v2) https://a.b/c don't").into_iter().map(|(_, w)| w).collect();
    assert_eq!(w, ["Hallo", "Welt", "Mail", "an", "Äpfel", "don't"]);
    let t = "Grüße, Größe";
    for (at, w) in words(t) {
        assert_eq!(&t[at..at + w.len()], w);
    }
}

#[test]
fn picks_dictionary() {
    let d = |l: &str| DictFile { lang: l.into(), aff: PathBuf::new(), dic: PathBuf::new() };
    let all = [d("de_AT"), d("de_DE"), d("en_GB"), d("en_US")];
    assert_eq!(pick("de", &all).map(|d| d.lang), Some("de_DE".into()));
    assert_eq!(pick("de-AT", &all).map(|d| d.lang), Some("de_AT".into()));
    assert_eq!(pick("en_US.UTF-8", &all).map(|d| d.lang), Some("en_US".into()));
    assert_eq!(pick("en", &all).map(|d| d.lang), Some("en_GB".into()));
    assert_eq!(pick("fr", &all), None);
}

#[test]
fn checks_with_a_small_dictionary() {
    let dict = spellbook::Dictionary::new("SET UTF-8\n", "3\nHaus\nBaum\nGarten\n").expect("Wörterbuch");
    let sp = Speller { lang: "xx".into(), dict };
    let mut m = Map::new("Haus");
    let r = m.root;
    let a = m.add_child(r, "Baum Gartne");
    m.add_child(r, "NASA Haus");
    let found = check_map(&m, &sp, false, 3);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["id"], a);
    assert_eq!(found[0]["word"], "Gartne");
    assert!(found[0]["suggestions"].as_array().is_some_and(|s| s.iter().any(|x| x == "Garten")));
    assert!(!wrong(&sp, &["Gartne".into()], "Gartne"));
}

#[test]
fn replace_and_ignore_commands() {
    let mut s = crate::engine::Session::new(Map::new("Wurzel"));
    let r = s.map.root;
    let a = s.map.add_child(r, "ein Tset hier");
    s.execute("spell.replace", json!({"id": a, "at": 4, "word": "Tset", "with": "Test"})).expect("ersetzen");
    assert_eq!(s.map.nodes[a].text, "ein Test hier");
    assert!(s.execute("spell.replace", json!({"id": a, "at": 4, "word": "Tset", "with": "Test"})).is_err());
    s.execute("spell.ignore", json!({"word": "Mindfrei"})).expect("ignorieren");
    assert_eq!(ignored(&s.map), ["Mindfrei"]);
    s.execute("spell.ignore", json!({"word": "Mindfrei", "remove": true})).expect("zurück");
    assert!(ignored(&s.map).is_empty());
}
