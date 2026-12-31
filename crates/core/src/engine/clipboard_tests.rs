//! Zwischenablage: mehrere Themen, nur Text, einzelne Inhalte und Einfügearten.

use super::*;

fn sample() -> (Session, NodeId, NodeId, NodeId) {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let a1 = m.add_child(a, "A1");
    let b = m.add_child(m.root, "B");
    m.nodes[a].note = "Notiz A".into();
    m.nodes[a].background = Some("#ffee00".into());
    m.nodes[a].bold = true;
    m.nodes[a].icons = vec!["star".into()];
    m.nodes[a].image = Some("clip:rocket".into());
    m.nodes[a1].link = Some("https://example.com".into());
    (Session::new(m), a, a1, b)
}

fn texts(s: &Session, parent: NodeId) -> Vec<&str> {
    s.map.nodes[parent].children.iter().map(|&c| s.map.nodes[c].text.as_str()).collect()
}

#[test]
fn copy_text_only_drops_everything_but_words() {
    let (mut s, a, _, b) = sample();
    let v = s.execute("edit.copy", json!({"id": a, "what": "text"})).unwrap();
    assert_eq!(v["text"], "A\n  A1\n");
    let id = s.execute("edit.paste", json!({"id": b})).unwrap()["id"].as_u64().unwrap() as usize;
    let n = &s.map.nodes[id];
    assert_eq!((n.text.as_str(), n.note.as_str(), n.bold), ("A", "", false));
    assert!(n.background.is_none() && n.icons.is_empty() && n.image.is_none());
    assert_eq!(texts(&s, id), ["A1"]);
    assert!(s.map.nodes[n.children[0]].link.is_none());
}

#[test]
fn paste_modes_for_own_topics() {
    let (mut s, a, _, b) = sample();
    s.execute("edit.copy", json!({"id": a})).unwrap();
    let mut paste = |how: &str| {
        let id = s.execute("edit.paste", json!({"id": b, "as": how})).unwrap()["id"].as_u64().unwrap() as usize;
        s.map.nodes[id].clone()
    };
    let n = paste("all");
    assert!(n.bold && n.note == "Notiz A" && n.children.len() == 1);
    let n = paste("target");
    assert!(!n.bold && n.background.is_none(), "Aussehen vom Ziel");
    assert!(n.note == "Notiz A" && n.icons.len() == 1 && n.image.is_some() && n.children.len() == 1, "Inhalte bleiben");
    let n = paste("text");
    assert!(n.note.is_empty() && n.image.is_none() && n.children.len() == 1);
    let n = paste("topic");
    assert!(n.bold && n.note == "Notiz A" && n.children.is_empty());
    assert!(s.execute("edit.paste", json!({"id": b, "as": "quatsch"})).is_err());
}

#[test]
fn single_contents_go_into_the_target() {
    let (mut s, a, a1, b) = sample();
    let count = s.map.count();
    s.execute("edit.copy", json!({"id": a, "what": "note"})).unwrap();
    s.execute("edit.paste", json!({"id": b})).unwrap();
    s.execute("edit.paste", json!({"id": b})).unwrap();
    assert_eq!(s.map.nodes[b].note, "Notiz A\nNotiz A", "Notizen hängen an");
    let v = s.execute("edit.copy", json!({"id": a, "what": "image"})).unwrap();
    assert_eq!(v["image"], "clip:rocket");
    s.execute("edit.paste", json!({"id": b})).unwrap();
    assert_eq!(s.map.nodes[b].image.as_deref(), Some("clip:rocket"));
    let v = s.execute("edit.copy", json!({"id": a1, "what": "link"})).unwrap();
    assert_eq!(v["text"], "https://example.com");
    s.execute("edit.paste", json!({"id": b})).unwrap();
    assert!(s.map.nodes[b].link.is_some());
    assert_eq!((s.map.nodes[b].text.as_str(), s.map.count()), ("B", count), "kein neues Thema");
    assert!(s.execute("edit.copy", json!({"id": b, "what": "table"})).is_err(), "keine Tabelle vorhanden");
}

#[test]
fn several_topics_with_the_relation_between_them() {
    let (mut s, a, a1, b) = sample();
    s.execute("arrow.add", json!({"from": a1, "to": b})).unwrap();
    // A1 liegt in A: nur die obersten zählen
    let v = s.execute("edit.copy", json!({"ids": [b, a1, a]})).unwrap();
    assert_eq!((v["count"].as_u64(), v["text"].as_str()), (Some(2), Some("A\n  A1\nB\n")));
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    assert_eq!(texts(&s, s.map.root), ["A", "B", "A", "B"]);
    assert_eq!(s.map.arrows.len(), 2);
    let k = s.map.nodes[s.map.root].children.clone();
    assert_eq!((s.map.arrows[1].from, s.map.arrows[1].to), (s.map.nodes[k[2]].children[0], k[3]));
    // Ausschneiden und Einfügen verschiebt beide samt Beziehung, als je ein Schritt
    let undo = s.undo.len();
    s.execute("edit.cut", json!({"id": a, "ids": [a, b]})).unwrap();
    assert_eq!((texts(&s, s.map.root).len(), s.map.arrows.len(), s.undo.len()), (2, 1, undo + 1));
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    assert_eq!((texts(&s, s.map.root).len(), s.map.arrows.len()), (4, 2));
}

#[test]
fn cut_guards_root_and_locked_topics() {
    let (mut s, a, a1, b) = sample();
    let root = s.map.root;
    assert!(s.execute("edit.cut", json!({"id": a, "ids": [root, a]})).is_err());
    s.execute("node.lock", json!({"id": a1})).unwrap();
    assert!(s.execute("edit.cut", json!({"id": b, "ids": [b, a]})).is_err());
    assert_eq!(texts(&s, root), ["A", "B"]);
}

#[test]
fn image_goes_into_the_topic_or_a_child() {
    let (mut s, a, _, b) = sample();
    let file = "data:image/png;base64,AAAA";
    s.execute("edit.pasteImage", json!({"id": b, "file": file})).unwrap();
    assert_eq!(s.map.nodes[b].image.as_deref(), Some(file));
    let id = s.execute("edit.pasteImage", json!({"id": a, "file": file})).unwrap()["id"].as_u64().unwrap() as usize;
    assert_eq!(s.map.nodes[id].parent, Some(a), "das vorhandene Bild bleibt");
    assert_eq!(s.map.nodes[a].image.as_deref(), Some("clip:rocket"));
}

/// Andere Programme bekommen eine verschachtelte Liste; der Text daneben bleibt derselbe.
#[test]
fn copying_gives_a_nested_list_on_request() {
    let mut s = Session::default();
    let root = s.map.root;
    let a = s.map.add_child(root, "A & <B>\nzweite Zeile");
    let a1 = s.map.add_child(a, "Seite");
    let b = s.map.add_child(root, "Ende");
    s.map.nodes[a].bold = true;
    s.map.nodes[a1].link = Some("https://example.org/?a=1&b=\"2\"".into());
    let plain = s.execute("edit.copy", json!({"id": a, "ids": [a, b]})).unwrap();
    assert!(plain.get("html").is_none(), "nur auf Wunsch");
    let v = s.execute("edit.copy", json!({"id": a, "ids": [a, b], "html": true})).unwrap();
    assert_eq!(v["text"], plain["text"]);
    let list = "<ul><li><b>A &amp; &lt;B&gt;<br>zweite Zeile</b><ul><li><a href=\"https://example.org/?a=1&amp;b=&quot;2&quot;\">Seite</a></li></ul></li><li>Ende</li></ul>";
    assert_eq!(v["html"], list);
    // nur die Texte: ohne Schrift und Links
    let v = s.execute("edit.copy", json!({"id": a, "what": "text", "html": true})).unwrap();
    assert_eq!(v["html"], "<ul><li>A &amp; &lt;B&gt;<br>zweite Zeile<ul><li>Seite</li></ul></li></ul>");
    // ein einzelnes Wort soll im fremden Satz nicht zur Aufzählung werden
    assert!(s.execute("edit.copy", json!({"id": b, "html": true})).unwrap().get("html").is_none());
    assert_eq!(s.execute("edit.cut", json!({"id": a, "ids": [a, b], "html": true})).unwrap()["html"], list);
}

/// Einfügen und Kanban ändern gesperrte Themen so wenig wie das Bearbeiten.
#[test]
fn locked_topics_take_no_pasted_content() {
    let (mut s, a, a1, b) = sample();
    s.map.nodes[a].note = "Notiz".into();
    s.execute("node.lock", json!({"id": b})).unwrap();
    s.execute("node.lock", json!({"id": a1})).unwrap();
    s.execute("edit.copy", json!({"id": a, "what": "note"})).unwrap();
    let was = s.map.clone();
    for (id, p) in [
        ("edit.paste", json!({"id": b})),
        ("edit.pasteSpecial", json!({"id": b, "text": "x", "as": "plain"})),
        ("node.table", json!({"id": b, "rows": 2, "cols": 2})),
        ("node.clipart", json!({"id": b, "name": "star"})),
        ("node.formula", json!({"id": b, "tex": "x^2"})),
        ("kanban.move", json!({"id": a1, "column": b})),
    ] {
        assert!(s.execute(id, p).unwrap_err().contains("gesperrt"), "{id}");
    }
    assert!(s.map == was);
}

/// Ein kopiertes Bild bringt Korrekturen und Rahmen mit, ein kopiertes Callout seine Schrift.
#[test]
fn a_single_content_keeps_its_look() {
    let (mut s, a, _, b) = sample();
    s.map.nodes[a].set_prop(crate::imaging::P_IMG_FRAME, Some("round"));
    s.map.nodes[b].set_prop(crate::imaging::P_IMG_FX, Some("alt"));
    s.map.nodes[a].callout = Some("Hinweis".into());
    s.map.nodes[a].set_prop(crate::textfmt::P_CALLOUT_FMT, Some("b"));
    for what in ["image", "callout"] {
        s.execute("edit.copy", json!({"id": a, "what": what})).unwrap();
        s.execute("edit.paste", json!({"id": b})).unwrap();
    }
    let n = &s.map.nodes[b];
    assert_eq!((n.prop(crate::imaging::P_IMG_FRAME), n.prop(crate::imaging::P_IMG_FX), n.prop(crate::textfmt::P_CALLOUT_FMT)), (Some("round"), None, Some("b")));
}

/// `behind` stellt Eingefügtes in seiner Reihenfolge direkt hinter das Ziel, ein einzelner Inhalt
/// geht trotzdem hinein.
#[test]
fn pasting_behind_a_topic() {
    let mut s = Session::new(Map::new("Mitte"));
    let ids: Vec<NodeId> = ["A", "B", "C"].iter().map(|t| s.map.add_child(0, t)).collect();
    let row = |s: &Session| s.map.nodes[0].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect::<Vec<_>>().join(" ");
    s.execute("edit.paste", json!({"id": ids[0], "behind": true, "text": "x\n  y\nz"})).unwrap();
    assert_eq!(row(&s), "A x z B C");
    s.execute("edit.copy", json!({"ids": [ids[0], ids[2]]})).unwrap();
    s.execute("edit.paste", json!({"id": ids[1], "behind": true})).unwrap();
    assert_eq!(row(&s), "A x z B A C C");
    s.execute("edit.paste", json!({"id": 0, "behind": true, "text": "Ende"})).unwrap();
    assert_eq!(row(&s), "A x z B A C C Ende", "neben dem zentralen Thema ist kein Platz");
    s.map.nodes[ids[0]].note = "Notiz".into();
    s.execute("edit.copy", json!({"id": ids[0], "what": "note"})).unwrap();
    s.execute("edit.paste", json!({"id": ids[1], "behind": true})).unwrap();
    assert_eq!(s.map.nodes[ids[1]].note, "Notiz");
    for (cmd, how) in [("edit.addMultiple", ""), ("edit.pasteSpecial", "outline"), ("edit.pasteSpecial", "lines"), ("edit.pasteSpecial", "single"), ("edit.pasteSpecial", "table")] {
        let was = s.map.nodes[0].children.len();
        let text = if how == "table" { "eins\tzwei" } else { "neu" };
        s.execute(cmd, json!({"id": ids[1], "behind": true, "text": text, "as": how})).unwrap();
        let kids = &s.map.nodes[0].children;
        assert!(kids.len() == was + 1 && kids[kids.iter().position(|&k| k == ids[1]).unwrap() + 1] == s.sel, "{cmd} {how}");
    }
}

/// Die Kopie eines freien Themas liegt neben dem Original, hinter einem Punkt steht sie in der Reihe.
#[test]
fn copies_of_a_free_topic_do_not_cover_it() {
    let mut s = Session::new(Map::new("M"));
    let a = s.map.add_child(s.map.root, "A");
    let f = s.map.add_child(s.map.root, "F");
    s.map.nodes[f].free = Some((300.0, 200.0));
    s.execute("edit.copy", json!({"id": f})).unwrap();
    let root = s.map.root;
    let mut seen = vec![s.map.nodes[f].free];
    for _ in 0..2 {
        let id = s.execute("edit.paste", json!({"id": root})).unwrap()["id"].as_u64().unwrap() as usize;
        assert!(s.map.nodes[id].free.is_some() && !seen.contains(&s.map.nodes[id].free));
        seen.push(s.map.nodes[id].free);
    }
    let id = s.execute("edit.paste", json!({"id": a, "behind": true})).unwrap()["id"].as_u64().unwrap() as usize;
    assert_eq!((s.map.nodes[id].free, s.map.nodes[root].children[1]), (None, id));
}
