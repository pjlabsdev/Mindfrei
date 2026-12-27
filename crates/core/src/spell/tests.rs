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

/// Trennstellen und Buchstaben aus zwei Zeichen, wie sie Text aus PDFs und vom Mac mitbringt.
#[test]
fn soft_hyphens_and_split_letters_are_no_mistakes() {
    let dict = spellbook::Dictionary::new("SET UTF-8\n", "2\nMüller\nGarten\n").expect("Wörterbuch");
    let sp = Speller { lang: "xx".into(), engine: Engine::Hunspell(Box::new(dict)) };
    let t = "Mu\u{308}ller Gar\u{ad}ten Gar\u{ad}tne";
    let bad: Vec<&str> = words(t).into_iter().map(|w| w.1).filter(|w| wrong(&sp, &[], w)).collect();
    assert_eq!(bad, ["Gar\u{ad}tne"]);
}

#[test]
fn old_dictionaries_name_their_letters() {
    let dir = std::env::temp_dir().join(format!("mindfrei-woerter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (aff, dic) = (dir.join("x.aff"), dir.join("x.dic"));
    for (set, word, want) in [("SET ISO8859-2\r\n", b"1\n\xb3ata".as_slice(), "łata"), ("", b"1\nGr\xfc\xdfe", "Grüße"), ("SET microsoft-cp1251\n", b"1\n\xe4\xee\xec", "дом"), ("SET UTF-8\n", "1\nGrüße".as_bytes(), "Grüße")] {
        std::fs::write(&aff, set).unwrap();
        std::fs::write(&dic, word).unwrap();
        assert_eq!(read_files(&aff, &dic).unwrap().1.lines().nth(1), Some(want));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn picks_dictionary() {
    let d = |l: &str| Dict { lang: l.into(), source: Source::System };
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
    let sp = Speller { lang: "xx".into(), engine: Engine::Hunspell(Box::new(dict)) };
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

#[test]
fn dictionaries_have_readable_names() {
    for (code, name) in [
        ("de_AT", "Deutsch (Österreich)"),
        ("de_DE_frami", "Deutsch (Deutschland)"),
        ("en-GB", "English (United Kingdom)"),
        ("fr", "Français"),
        ("en_ZA", "English (ZA)"),
        ("xx_YY", "xx_YY"),
    ] {
        assert_eq!(lang_name(code), name);
    }
}

#[test]
fn installed_dictionaries_come_before_the_system() {
    let files = Dict { lang: "de_DE".into(), source: Source::Files { aff: PathBuf::new(), dic: PathBuf::new() } };
    let all = with_system(vec![files.clone()], ["fr", "de", "de_AT", "en_GB"].map(String::from).to_vec());
    assert_eq!(all.iter().map(|d| d.lang.as_str()).collect::<Vec<_>>(), ["de_DE", "en_GB", "fr"]);
    assert_eq!(pick("de", &all), Some(files));
    assert_eq!(pick("en_US", &all).map(|d| d.source), Some(Source::System));
}

#[cfg(target_os = "macos")]
#[test]
fn the_system_checks_and_suggests() {
    let langs = system::languages();
    assert!(langs.iter().any(|l| l.starts_with("en")), "{langs:?}");
    let en = langs.iter().find(|l| l.starts_with("en")).unwrap();
    let mut sp = Speller { lang: en.clone(), engine: Engine::System(Default::default()) };
    assert!(sp.check("house"));
    assert!(!sp.check("hosue"));
    assert!(sp.suggest("hosue", 6).iter().any(|s| s == "house"), "{:?}", sp.suggest("hosue", 6));
    assert!(!sp.check("Mindfreiii"));
    sp.add("Mindfreiii");
    assert!(sp.check("Mindfreiii"));
}
