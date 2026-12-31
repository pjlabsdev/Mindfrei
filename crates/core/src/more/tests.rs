use super::*;

fn sample() -> Session {
    let mut s = Session::default();
    let a = s.map.add_child(0, "A");
    let b = s.map.add_child(0, "B");
    s.map.add_child(a, "A1");
    s.map.add_child(a, "A2");
    s.map.add_child(b, "B1");
    s
}

#[test]
fn selection_commands() {
    let mut s = sample();
    let r = s.execute("select.sameLevel", json!({"path": "0/0"})).unwrap();
    assert_eq!(r["count"], 3);
    let r = s.execute("select.nextLevel", json!({"ids": [0]})).unwrap();
    assert_eq!(r["count"], 2);
    let r = s.execute("select.sameType", json!({"path": "0"})).unwrap();
    assert_eq!(r["count"], 2);
    let r = s.execute("select.invert", json!({"ids": [0]})).unwrap();
    assert_eq!(r["count"], 5);
    let r = s.execute("select.branch", json!({"path": "0"})).unwrap();
    assert_eq!(r["count"], 3);
    s.execute("node.callout", json!({"path": "1", "text": "x"})).ok();
    assert!(s.execute("select.with", json!({"what": "locked"})).is_err());
}

#[test]
fn move_split_merge_lock() {
    let mut s = sample();
    s.execute("node.moveBottom", json!({"path": "0"})).unwrap();
    assert_eq!(s.map.nodes[s.map.nodes[0].children[1]].text, "A");
    s.execute("node.moveTop", json!({"find": "A"})).unwrap();
    assert_eq!(s.map.nodes[s.map.nodes[0].children[0]].text, "A");
    s.execute("node.edit", json!({"find": "A1", "newText": "x\ny\nz"})).unwrap();
    let id = s.resolve_path("0/0").unwrap();
    (s.map.nodes[id].bold, s.map.nodes[id].text_color) = (true, Some("#ff0000".into()));
    s.map.nodes[id].set_prop(crate::model::P_LINE_SPACING, Some("1.5"));
    let r = s.execute("node.split", json!({"find": "x\ny\nz"})).unwrap();
    let last = &s.map.nodes[r["ids"][2].as_u64().unwrap() as usize];
    assert!(last.bold && last.text_color.as_deref() == Some("#ff0000") && last.prop(crate::model::P_LINE_SPACING) == Some("1.5"));
    assert_eq!(r["ids"].as_array().unwrap().len(), 3);
    let ids: Vec<u64> = r["ids"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    s.execute("node.merge", json!({"ids": ids, "sep": " "})).unwrap();
    assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "x y z"));
    s.execute("node.lock", json!({"find": "B"})).unwrap();
    assert!(s.execute("node.delete", json!({"find": "B"})).is_err());
    assert!(s.execute("node.edit", json!({"find": "B", "newText": "C"})).is_err());
    s.execute("node.lock", json!({"find": "B", "locked": false})).unwrap();
    s.execute("node.edit", json!({"find": "B", "newText": "C"})).unwrap();
    // gesperrter Unterpunkt schützt beim Löschen den Ast
    s.execute("node.lock", json!({"find": "B1"})).unwrap();
    assert!(s.execute("node.delete", json!({"find": "C"})).is_err());
}

#[test]
fn paste_special_and_multiple() {
    let mut s = sample();
    let r = s.execute("edit.addMultiple", json!({"text": "eins\n  zwei\ndrei"})).unwrap();
    assert_eq!(r["ids"].as_array().unwrap().len(), 2);
    s.execute("edit.pasteSpecial", json!({"path": "0", "text": "a;b\n1;2", "as": "table"})).unwrap();
    assert!(s.map.nodes.iter().any(|n| n.table.as_ref().is_some_and(|t| t.len() == 2)));
    let r = s.execute("edit.pasteSpecial", json!({"path": "1", "text": "x\ny", "as": "lines"})).unwrap();
    assert_eq!(r["ids"].as_array().unwrap().len(), 2);
    s.execute("node.copyInto", json!({"path": "0", "to": "1"})).unwrap();
    assert_eq!(s.map.nodes[s.map.nodes[0].children[1]].children.len(), 4);
}

#[test]
fn script_and_props_roundtrip() {
    assert_eq!(script_text("H2O x2", "sub").as_deref(), Some("H₂O x₂"));
    assert_eq!(script_text("x²", "normal").as_deref(), Some("x2"));
    assert_eq!(script_text("m2", "super").as_deref(), Some("m²"));
    let mut s = sample();
    s.execute("node.border", json!({"path": "0", "color": "#ff0000", "width": 2, "dash": "dashed"}))
        .unwrap();
    s.execute("node.shadow", json!({"path": "0"})).unwrap();
    s.execute("node.size", json!({"path": "0", "width": 200})).unwrap();
    s.execute("node.line", json!({"path": "0", "arrow": true, "dash": "dotted"})).unwrap();
    s.execute("node.shape", json!({"path": "0", "shape": "hexagon"})).unwrap();
    assert!(s.execute("node.border", json!({"path": "0", "dash": "wellig"})).is_err());
    let text = crate::mm::write(&s.map);
    let m = crate::mm::parse(&text).unwrap();
    let n = &m.nodes[m.nodes[0].children[0]];
    assert_eq!(n.prop(P_SHADOW), Some("true"));
    assert_eq!(n.prop_f32(P_WIDTH), Some(200.0));
    assert_eq!(kv_get(&kv(n.prop(P_BORDER)), "dash"), Some("dashed"));
    assert_eq!(kv_get(&kv(n.prop(P_LINE)), "arrow"), Some("true"));
    assert_eq!(n.prop(P_SHAPE), Some("hexagon"));
}

#[test]
fn tags_links_formats() {
    let mut s = sample();
    s.execute("node.tags", json!({"find": "A", "tags": "rot, blau"})).unwrap();
    s.execute("node.tags", json!({"find": "B", "tags": "Rot"})).unwrap();
    let r = s.execute("inspect.tags", json!({})).unwrap();
    assert_eq!(r[1]["count"], 2);
    s.execute("tags.rename", json!({"from": "rot", "to": "grün"})).unwrap();
    assert!(s.map.nodes.iter().filter(|n| n.alive).any(|n| n.tags() == vec!["grün", "blau"]));
    s.execute("node.linkBoth", json!({"find": "A", "target": "1"})).unwrap();
    let b = s.map.nodes[0].children[1];
    assert!(s.map.nodes[b].link.as_deref().is_some_and(|l| l.starts_with('#')));
    // JSON und km hin und zurück
    let j = json_tree(&s.map);
    let m = from_json_tree(&j).unwrap();
    assert_eq!(m.count(), s.map.count());
    let k: Json = serde_json::from_str(&km(&s.map)).unwrap();
    assert_eq!(from_km(&k).unwrap().count(), s.map.count());
    // Termine
    s.execute("node.task", json!({"find": "A", "end": "2026-12-31"})).unwrap();
    let cal = ics(&[&s.map], 0);
    assert!(cal.contains("DTEND;VALUE=DATE:20270101"));
    assert!(cal.contains("SUMMARY:A"));
}

#[test]
fn html_import() {
    let m = from_html("<html><title>T</title><h1>Projekt</h1><h2>Teil &amp; Plan</h2><ul><li>eins<ul><li>zwei</li></ul></li><li>drei</li></ul><script>x</script></html>", "T");
    let texts: Vec<&str> = m.preorder().into_iter().map(|i| m.nodes[i].text.as_str()).collect();
    assert!(texts.contains(&"Teil & Plan"), "{texts:?}");
    assert!(texts.contains(&"zwei"));
    assert!(!texts.iter().any(|t| t.contains('x') && t.len() == 1));
}

/// Seiten aus anderen Programmen: Absätze in Listenpunkten, Fließtext und Tabellen gehen nicht verloren.
#[test]
fn html_from_other_programs_keeps_all_text() {
    let show = |html: &str| {
        let m = from_html(html, "Datei");
        m.preorder().into_iter().map(|i| (m.depth(i), m.nodes[i].text.clone(), m.nodes[i].note.clone(), m.nodes[i].link.clone().unwrap_or_default())).collect::<Vec<_>>()
    };
    let row = |d: usize, t: &str, n: &str, l: &str| (d, t.to_string(), n.to_string(), l.to_string());
    assert_eq!(show("<ul><li><p>Eins</p></li><li>\n<p>Zwei</p><p>mehr dazu</p><ul><li><div>Drei</div></li></ul></li></ul>"), [row(0, "Datei", "", ""), row(1, "Eins", "", ""), row(1, "Zwei", "mehr dazu", ""), row(2, "Drei", "", "")]);
    assert_eq!(show("<head><title>Name</title></head><h1>T</h1><p>Absatz <b>eins</b></p><p>zwei</p><h2>U</h2><table><tr><td>a</td><td>b</td></tr><tr><td>1</td><td>2</td></tr></table>"), [row(0, "T", "Absatz eins\nzwei", ""), row(1, "U", "", "")]);
    let table = |html: &str| from_html(html, "x").nodes.iter().find_map(|n| n.table.clone()).map(|t| t.concat().join(" "));
    assert_eq!(table("<h2>U</h2><table><tr><td>a</td><td>b</td></tr><tr><td>1</td><td>2</td></tr></table>").as_deref(), Some("a b 1 2"));
    assert_eq!(show("nur Text"), [row(0, "Datei", "nur Text", "")]);
    assert_eq!(show("<ul><li><a data-href=x href='http://a.de/?b=1&amp;c'>A</a></li><li><a href=http://b.de>B</a></li></ul>")[1..], [row(1, "A", "", "http://a.de/?b=1&c"), row(1, "B", "", "http://b.de")]);
    // die Fußzeile des eigenen Exports wird keine Notiz
    let mut m = Map::new("Mitte");
    m.add_child(m.root, "Blatt");
    assert_eq!(show(&crate::export::html(&m)), [row(0, "Mitte", "", ""), row(1, "Blatt", "", "")]);
}

#[test]
fn align_free_topics() {
    let mut s = Session::default();
    let a = s.execute("node.addFloating", json!({"x": 10, "y": 0})).unwrap()["id"].as_u64().unwrap();
    let b = s.execute("node.addFloating", json!({"x": 50, "y": 100})).unwrap()["id"].as_u64().unwrap();
    let c = s.execute("node.addFloating", json!({"x": 90, "y": 400})).unwrap()["id"].as_u64().unwrap();
    s.execute("node.alignFree", json!({"ids": [a, b, c], "mode": "left"})).unwrap();
    assert!(s.map.nodes.iter().filter(|n| n.free.is_some()).all(|n| n.free.unwrap().0 == 10.0));
    s.execute("node.alignFree", json!({"ids": [a, b, c], "mode": "distributeV"})).unwrap();
    assert_eq!(s.map.nodes[b as usize].free.unwrap().1, 200.0);
}

#[test]
fn versions_and_merge() {
    let dir = std::env::temp_dir().join(format!("mindfrei-more-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("a.mm");
    let mut s = sample();
    s.save_to(f.clone()).unwrap();
    s.execute("file.backup", json!({})).unwrap();
    let v = s.execute("file.versions", json!({})).unwrap();
    let name = v["versions"][0].as_str().unwrap().to_string();
    s.execute("node.edit", json!({"find": "A", "newText": "geändert"})).unwrap();
    s.execute("file.restoreVersion", json!({"name": name})).unwrap();
    assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "A"));
    assert!(s.execute("file.restoreVersion", json!({"name": "../x.mm"})).is_err());
    let before = s.map.count();
    s.execute("file.merge", json!({"path": f.display().to_string()})).unwrap();
    assert_eq!(s.map.count(), before * 2);
    s.execute("file.merge", json!({"path": f.display().to_string(), "as": "pages"})).unwrap();
    assert_eq!(s.map.page_count(), 2);
    let r = s
        .execute("file.exportBatch", json!({"files": [f.display().to_string()], "format": "md", "dir": dir.join("out").display().to_string()}))
        .unwrap();
    assert_eq!(r["written"].as_array().unwrap().len(), 1);
    let r = s.execute("file.exportBranch", json!({"branch": "0", "format": "md"})).unwrap();
    assert!(r["content"].to_string().contains("A1"), "{r}");
    let sub = dir.join("ordner");
    std::fs::create_dir_all(sub.join("innen")).unwrap();
    std::fs::write(sub.join("innen/datei.txt"), "x").unwrap();
    s.execute("file.importFolder", json!({"path": sub.display().to_string()})).unwrap();
    assert_eq!(s.map.count(), 3);
    let att = dir.join("anhang.txt");
    std::fs::write(&att, "Hallo").unwrap();
    s.execute("node.attachment", json!({"file": att.display().to_string()})).unwrap();
    let back = dir.join("zurueck.txt");
    s.execute("node.attachment", json!({"save": "anhang.txt", "to": back.display().to_string()}))
        .unwrap();
    assert_eq!(std::fs::read_to_string(back).unwrap(), "Hallo");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn review_fixes() {
    let dir = std::env::temp_dir().join(format!("mindfrei-review-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // Entitäten neben Umlauten: Fenster darf nicht mitten im Zeichen enden
    assert_eq!(crate::mm::unescape("&ääääääääääää;x &amp; ä"), "&ääääääääääää;x & ä");
    let long = "&ä".repeat(20_000);
    assert_eq!(crate::mm::unescape(&long), long);

    // Versionen geschützter Maps lassen sich wiederherstellen
    let f = dir.join("geschuetzt.mm");
    let mut s = sample();
    s.execute("file.protect", json!({"password": "sesam"})).unwrap();
    s.save_to(f.clone()).unwrap();
    s.execute("file.backup", json!({})).unwrap();
    let name = s.execute("file.versions", json!({})).unwrap()["versions"][0].as_str().unwrap().to_string();
    s.execute("node.edit", json!({"find": "A", "newText": "geändert"})).unwrap();
    s.execute("file.restoreVersion", json!({"name": name})).unwrap();
    assert!(s.map.nodes.iter().any(|n| n.alive && n.text == "A"));

    // Seiten zusammenführen: Namen und Reihenfolge bleiben
    let g = dir.join("seiten.mm");
    let mut src = Session::default();
    src.execute("page.rename", json!({"title": "Plan"})).unwrap();
    src.execute("page.add", json!({"title": "Budget"})).unwrap();
    src.execute("page.add", json!({"title": "Risiken"})).unwrap();
    src.save_to(g.clone()).unwrap();
    let mut s = Session::default();
    s.execute("file.merge", json!({"path": g.display().to_string(), "as": "pages"})).unwrap();
    assert_eq!(s.map.page_titles()[1..], ["Plan".to_string(), "Budget".into(), "Risiken".into()]);

    // Alle Seiten als ENEX: eine Notiz je Seite
    let enex = s.execute("file.export", json!({"format": "enex", "pages": "all"})).unwrap()["content"].as_str().unwrap().to_string();
    assert_eq!(enex.matches("<note>").count(), 4, "{enex}");

    // Ordner als neue Map: Rückgängig behält die Datei der alten Map
    let mut s = sample();
    s.save_to(f.clone()).unwrap();
    let sub = dir.join("ordner");
    std::fs::create_dir_all(&sub).unwrap();
    s.execute("file.importFolder", json!({"path": sub.display().to_string()})).unwrap();
    assert!(s.path.is_none() && s.undo.is_empty() && s.dirty);

    // Gesperrte Themen: kein neuer Text über node.set, kein neuer Elternpunkt
    let mut s = sample();
    s.execute("node.lock", json!({"find": "B"})).unwrap();
    assert!(s.execute("node.set", json!({"find": "B", "newText": "X"})).is_err());
    assert!(s.execute("node.set", json!({"find": "B", "bold": true})).is_ok());
    assert!(s.execute("node.addParent", json!({"find": "B"})).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// HTML: Umlaute und Zeichen als Kürzel, Kommentare fallen weg, ein einzelnes „&#“ löscht nichts.
#[test]
fn html_entities_and_comments() {
    let m = from_html("<!-- a > b --><h1>M&uuml;hle &amp;lt; &#x41;&#66;</h1><ul><li>A &# Rest bleibt; stehen</li><li>50 &euro; &unbekannt; R&D</li></ul>", "x");
    let texts: Vec<&str> = m.preorder().into_iter().map(|id| m.nodes[id].text.as_str()).collect();
    assert_eq!(texts, ["Mühle &lt; AB", "A &# Rest bleibt; stehen", "50 € &unbekannt; R&D"]);
}

/// Der eigene HTML-Export lässt sich mit allen Ebenen wieder öffnen.
/// Mitten in einem Tag abgeschnitten, das letzte Zeichen ist länger als ein Byte.
#[test]
fn a_cut_off_html_file_is_read_as_far_as_it_goes() {
    for tail in ["<", "<ul class=\"Ý", "<ü", "<!-- ä"] {
        let m = from_html(&format!("<h1>Plan</h1><ul><li>Eins</li>{tail}"), "x");
        assert!(m.preorder().iter().any(|&i| m.nodes[i].text == "Eins"), "{tail}");
    }
}

#[test]
fn html_export_comes_back() {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ast");
    let b = m.add_child(a, "Unterpunkt");
    m.add_child(b, "Blatt");
    m.nodes[b].note = "erste Zeile\n\ndritte < Zeile".into();
    m.nodes[a].link = Some("https://x.y/a?b=1&c=2".into());
    m.add_child(m.root, "Zweiter");
    let back = from_html(&crate::export::html(&m), "x");
    let texts: Vec<(usize, &str)> = back.preorder().into_iter().map(|id| (back.depth(id), back.nodes[id].text.as_str())).collect();
    assert_eq!(texts, [(0, "Mitte"), (1, "Ast"), (2, "Unterpunkt"), (3, "Blatt"), (1, "Zweiter")]);
    assert_eq!(back.nodes.iter().find(|n| n.text == "Ast").unwrap().link.as_deref(), Some("https://x.y/a?b=1&c=2"));
    assert_eq!(back.nodes.iter().find(|n| n.text == "Unterpunkt").unwrap().note, "erste Zeile\n\ndritte < Zeile");
}

/// Ein Rückstrich vor einem Buchstaben gehört in Markdown zum Text (Windows-Pfade).
#[test]
fn markdown_keeps_backslashes_in_paths() {
    let m = crate::import::markdown("# T\n- C:\\Daten\\neu\n- a\\*b\n- Ende\\\n", "x");
    let texts: Vec<&str> = m.preorder().into_iter().map(|id| m.nodes[id].text.as_str()).collect();
    assert_eq!(texts, ["T", "C:\\Daten\\neu", "a*b", "Ende\\"]);
}

/// Ohne Angabe eines Formats entscheidet die Endung des Ziels.
#[test]
fn export_format_follows_the_file_name() {
    let d = std::env::temp_dir().join(format!("mindfrei-endung-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let mut s = Session::default();
    for (name, start) in [("a.html", "<!DOCTYPE"), ("a.htm", "<!DOCTYPE"), ("a.opml", "<?xml"), ("a.md", "# "), ("a", "# ")] {
        let f = d.join(name);
        s.execute("file.export", json!({"path": f})).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().starts_with(start), "{name}");
    }
    assert!(s.execute("file.export", json!({"path": d.join("a.unbekannt")})).is_err());
    std::fs::remove_dir_all(d).unwrap();
}

/// OPML nimmt Links mit.
#[test]
fn opml_keeps_links() {
    let mut m = Map::new("T");
    let a = m.add_child(m.root, "A");
    m.nodes[a].link = Some("https://x.y/a?b=1&c=2".into());
    let back = crate::import::opml(&crate::export::opml(&m)).unwrap();
    assert_eq!(back.nodes.iter().find(|n| n.text == "A").unwrap().link, m.nodes[a].link);
}

/// Ein leerer Punkt bleibt in Markdown ein Punkt und wird keine Notiz.
#[test]
fn markdown_keeps_empty_items() {
    let mut m = Map::new("T");
    let a = m.add_child(m.root, "A");
    m.add_child(a, "");
    m.add_child(a, "B");
    let back = crate::import::markdown(&crate::export::markdown(&m), "x");
    let texts: Vec<&str> = back.preorder().into_iter().map(|id| back.nodes[id].text.as_str()).collect();
    assert_eq!(texts, ["T", "A", "", "B"]);
}

#[test]
fn json_with_several_pages_opens_again() {
    let mut s = Session::default();
    s.execute("page.add", json!({"title": "Zwei", "copy": true})).unwrap();
    s.execute("node.addChild", json!({"id": s.map.root, "text": "Nur hier"})).unwrap();
    let text = json_pages(&crate::export::pages(&s.map, crate::export::Scope::All));
    let m = from_json_tree(&serde_json::from_str(&text).unwrap()).unwrap();
    assert_eq!(m.page_titles(), s.map.page_titles());
    assert_eq!((m.count(), m.pages[0].map.count()), (1, 2));
}

#[test]
fn html_brings_bookmarks_and_tables() {
    let marks = "<!DOCTYPE NETSCAPE-Bookmark-file-1><TITLE>B</TITLE><H1>Lesezeichen</H1><DL><p><DT><H3 ADD_DATE=\"1\">Leiste</H3><DL><p><DT><A HREF=\"https://a.de/\">A &amp; B</A><DD>dazu<DT><H3>Unter</H3><DL><p><DT><A HREF=\"https://b.de/\">B</A></DL><p></DL><p><DT><A HREF=\"https://c.de/\">C</A></DL><p>";
    let m = from_html(marks, "x");
    let got: Vec<_> = m.preorder().into_iter().map(|i| (m.depth(i), m.nodes[i].text.as_str(), m.nodes[i].link.as_deref().unwrap_or(""), m.nodes[i].note.as_str())).collect();
    assert_eq!(got, [(0, "Lesezeichen", "", ""), (1, "Leiste", "", ""), (2, "A & B", "https://a.de/", "dazu"), (2, "Unter", "", ""), (3, "B", "https://b.de/", ""), (1, "C", "https://c.de/", "")]);
    let page = "<h1>T</h1><h2>Zahlen</h2><table class=x><thead><tr><th colspan=2>K <b>L</b> M<th>N</thead><tr><td><p>1</p><td>a|b<td> x<br>y </tr></table><p>danach</p><table><tr><td><ul><li>Punkt</ul><td>x</table>";
    let m = from_html(page, "x");
    let n = &m.nodes[m.nodes[m.root].children[0]];
    let want = [["K L M", "", "N"], ["1", "a|b", "x\ny"]].map(|r| r.map(String::from).to_vec()).to_vec();
    assert_eq!((n.table.as_ref(), n.note.as_str()), (Some(&want), "danach"));
    assert_eq!((m.nodes[n.children[0]].text.as_str(), m.nodes[n.children[0]].note.as_str()), ("Punkt", "x"));
    for cut in 0..page.len() {
        from_html(&page[..cut], "x");
    }
}

/// Nach dem Umbenennen eines Tags filtern und färben Filter und Regeln weiter dieselben Punkte.
#[test]
fn a_renamed_tag_stays_in_filters_rules_and_groups() {
    let mut s = Session::new(Map::new("M"));
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("tags.groups", json!({"groups": [{"name": "Stand", "tags": ["rot", "blau"]}]})).unwrap();
    s.execute("node.tags", json!({"path": "0", "tags": "rot"})).unwrap();
    s.execute("filter.set", json!({"tags": ["Rot", "blau"]})).unwrap();
    s.execute("rules.add", json!({"when": {"tags": ["rot"]}, "look": {"bold": true}})).unwrap();
    s.execute("tags.rename", json!({"from": "rot", "to": "grün"})).unwrap();
    assert_eq!(crate::filter::of(&s.map).unwrap().tags, ["grün", "blau"]);
    assert_eq!(crate::rules::of(&s.map)[0].when.tags, ["grün"]);
    assert_eq!(crate::content::tag_groups(&s.map)[0].1, ["grün", "blau"]);
}

#[test]
fn merged_topics_keep_what_they_carry() {
    let mut s = Session::new(Map::new("M"));
    for t in ["A", "B", "C"] {
        s.execute("node.addMain", json!({"text": t})).unwrap();
    }
    s.execute("node.tags", json!({"path": "1", "tags": "wichtig"})).unwrap();
    s.execute("node.comment", json!({"path": "1", "text": "Stimmt das?", "author": "Kim"})).unwrap();
    s.execute("node.addChild", json!({"path": "1", "text": "B1"})).unwrap();
    s.execute("node.linkTo", json!({"path": "2", "target": "1"})).unwrap();
    s.execute("node.merge", json!({"ids": ["0", "1"], "sep": " "})).unwrap();
    let a = s.resolve_path("0").unwrap();
    let n = &s.map.nodes[a];
    assert_eq!((n.text.as_str(), n.tags(), n.comments().len(), n.children.len()), ("A B", vec!["wichtig".to_string()], 1, 1));
    assert_eq!(s.map.nodes[s.resolve_path("1").unwrap()].link, Some(format!("#{}", n.uid)));
}

#[test]
fn cards_without_a_date_come_last_in_both_directions() {
    let mut s = Session::new(Map::new("M"));
    s.execute("node.addMain", json!({"text": "Spalte"})).unwrap();
    for (t, end) in [("ohne", None), ("spät", Some("2027-05-01")), ("früh", Some("2027-01-01"))] {
        s.execute("node.addChild", json!({"path": "0", "text": t})).unwrap();
        if let Some(e) = end {
            s.execute("node.task", json!({"id": s.sel, "end": e})).unwrap();
        }
    }
    for (desc, want) in [(false, ["früh", "spät", "ohne"]), (true, ["spät", "früh", "ohne"])] {
        s.execute("kanban.sort", json!({"by": "due", "desc": desc})).unwrap();
        let col = s.resolve_path("0").unwrap();
        assert_eq!(s.map.nodes[col].children.iter().map(|&c| s.map.nodes[c].text.as_str()).collect::<Vec<_>>(), want);
    }
}

#[test]
fn json_with_bare_numbers() {
    let m = from_json_tree(&json!({"root": {"text": 2027, "attributes": {"Kosten": 1200.5, "fertig": true}, "children": [{"text": "A"}]}})).unwrap();
    assert_eq!((m.nodes[0].text.as_str(), m.nodes[0].attr("Kosten"), m.nodes[0].attr("fertig")), ("2027", Some("1200.5"), Some("true")));
}

#[test]
fn sentences_end_where_a_reader_ends_them() {
    for (text, want) in [
        ("Erster Satz. Zweiter! Dritter? Rest", &["Erster Satz.", "Zweiter!", "Dritter?", "Rest"][..]),
        ("Kosten 3.5 Mio. Euro bis 30.12.2026. Siehe www.example.org.", &["Kosten 3.5 Mio. Euro bis 30.12.2026.", "Siehe www.example.org."]),
        ("Am 3. Oktober z. B. mit Dr. Berger. Ende", &["Am 3. Oktober z. B. mit Dr. Berger.", "Ende"]),
        ("Wirklich?! Er sagt „Halt!“ Gut... Weiter", &["Wirklich?!", "Er sagt „Halt!“", "Gut...", "Weiter"]),
        ("eins; zwei\ndrei", &["eins;", "zwei", "drei"]),
        ("ohne Ende", &["ohne Ende"]),
    ] {
        assert_eq!(split_text(text, Some("sentences")), want, "{text}");
    }
}

/// Umlaute machen keinen Unterschied: „Überfällig“ und „überfällig“ sind derselbe Tag.
#[test]
fn tags_with_umlauts_ignore_case() {
    let mut s = Session::new(Map::new("M"));
    for (t, tag) in [("A", "Überfällig"), ("B", "überfällig")] {
        s.execute("node.addMain", json!({"text": t})).unwrap();
        let path = (s.map.nodes[s.map.root].children.len() - 1).to_string();
        s.execute("node.tags", json!({"path": path, "tags": tag})).unwrap();
    }
    let list = s.execute("inspect.tags", json!({})).unwrap();
    assert_eq!((list.as_array().unwrap().len(), list[0]["count"].as_u64()), (1, Some(2)));
    assert_eq!(s.execute("tags.rename", json!({"from": "ÜBERFÄLLIG", "to": "Eilig"})).unwrap()["changed"], 2);
}

/// Der Pinsel nimmt wie in Word auch Rahmen, Effekte und Zeilenabstand mit; die Form bleibt.
#[test]
fn the_painter_takes_border_effects_and_line_spacing() {
    use crate::model::{P_BORDER, P_LINE_SPACING, P_SHADOW, P_SHAPE};
    let mut s = sample();
    let (a, b) = (s.resolve_path("0").unwrap(), s.resolve_path("1").unwrap());
    for (k, v) in [(P_BORDER, "2 #ff0000"), (P_LINE_SPACING, "1.5"), (P_SHAPE, "ellipse")] {
        s.map.nodes[a].set_prop(k, Some(v));
    }
    s.map.nodes[b].set_prop(P_SHADOW, Some("true"));
    s.execute("format.copyFrom", json!({"id": b, "from": a})).unwrap();
    let n = &s.map.nodes[b];
    assert_eq!([P_BORDER, P_LINE_SPACING, P_SHAPE, P_SHADOW].map(|k| n.prop(k)), [Some("2 #ff0000"), Some("1.5"), None, None]);
    s.execute("format.clear", json!({"id": b})).unwrap();
    assert_eq!([P_BORDER, P_LINE_SPACING].map(|k| s.map.nodes[b].prop(k)), [Some("2 #ff0000"), None]);
}

#[test]
fn a_tag_is_renamed_on_all_pages() {
    let mut s = Session::new(Map::new("Mitte"));
    for page in 0..2 {
        if page > 0 {
            s.execute("page.add", json!({"title": "Zwei"})).unwrap();
        }
        s.execute("node.addChild", json!({"id": 0, "text": "Punkt"})).unwrap();
        s.execute("node.tags", json!({"id": 1, "tags": ["rot"]})).unwrap();
    }
    let count = |s: &mut Session, all: bool| s.execute("inspect.tags", json!({"allPages": all})).unwrap()[0]["count"].as_u64();
    assert_eq!((count(&mut s, false), count(&mut s, true)), (Some(1), Some(2)));
    let before = s.map.clone();
    assert_eq!(s.execute("tags.rename", json!({"from": "rot", "to": "blau", "allPages": true})).unwrap()["changed"], 2);
    assert!(s.map.page_range(true).all(|j| s.map.page(j).unwrap().nodes[1].tags() == ["blau"]));
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map == before);
    s.execute("tags.rename", json!({"from": "rot", "to": ""})).unwrap();
    assert_eq!((s.map.nodes[1].tags().len(), s.map.page(0).unwrap().nodes[1].tags().len()), (0, 1));
}
