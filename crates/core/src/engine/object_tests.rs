use super::*;

fn roundtrip(m: &Map) -> Map {
    crate::mm::parse(&crate::mm::write(m)).expect("mm lesbar")
}

#[test]
fn a_copy_without_a_distance_keeps_its_usual_place() {
    let mut s = Session::new(Map::new("Mitte"));
    let a = s.map.add_child(s.map.root, "A");
    for (dx, at) in [(0.0, None), (40.0, Some((40.0, 0.0)))] {
        let made = s.execute("edit.duplicate", json!({"id": a, "dx": dx})).unwrap();
        assert_eq!(s.map.nodes[made["id"].as_u64().unwrap() as usize].offset, at);
    }
}

#[test]
fn open_link_returns_its_target() {
    let mut s = Session::new(Map::new("Mitte"));
    s.execute("node.addMain", json!({"text": "A"})).unwrap();
    assert!(s.execute("node.openLink", json!({"path": "0"})).is_err());
    s.execute("node.set", json!({"path": "0", "link": "www.pjlabs.dev"})).unwrap();
    assert_eq!(s.execute("node.openLink", json!({"path": "0"})).unwrap(), json!({"kind": "url", "target": "https://www.pjlabs.dev"}));
}

#[test]
fn formula_table_clipart_roundtrip() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.formula", json!({"path": "0", "tex": "\\frac{a}{b} + x^2"})).unwrap();
    assert!(s.execute("node.formula", json!({"path": "0", "tex": "\\frac{a"})).is_err());
    s.execute("node.table", json!({"path": "0", "csv": "Name;Wert\nx;1\ny;2"})).unwrap();
    s.execute("node.table", json!({"path": "0", "set": {"row": 1, "col": 1, "text": "eins"}, "addCol": true})).unwrap();
    assert!(s.execute("node.table", json!({"path": "0", "set": {"row": 9, "col": 0, "text": "x"}})).is_err());
    s.execute("node.clipart", json!({"path": "0", "name": "rocket"})).unwrap();
    assert!(s.execute("node.clipart", json!({"path": "0", "name": "gibtsnicht"})).is_err());
    let m = roundtrip(&s.map);
    let a = m.nodes[m.root].children[0];
    assert_eq!(m.nodes[a].formula.as_deref(), Some("\\frac{a}{b} + x^2"));
    let t = m.nodes[a].table.clone().unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(t[0], vec!["Name", "Wert", ""]);
    assert_eq!(t[1][1], "eins");
    assert_eq!(m.nodes[a].image.as_deref(), Some("clip:rocket"));
}

#[test]
fn embedded_image_roundtrip() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "Bild"})).unwrap();
    // 1×1-PNG
    let png = crate::media::base64_decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==").unwrap();
    let dir = std::env::temp_dir().join(format!("mindfrei-embed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("x.png");
    std::fs::write(&f, &png).unwrap();
    s.execute("node.image", json!({"path": "0", "file": f.to_string_lossy()})).unwrap();
    let m = roundtrip(&s.map);
    let a = m.nodes[m.root].children[0];
    assert!(m.nodes[a].image.as_deref().unwrap().starts_with("data:image/png;base64,"));
    // ohne Einbetten: Verweis, danach file.embedImages
    s.execute("node.image", json!({"path": "0", "file": f.to_string_lossy(), "embed": false})).unwrap();
    let v = s.execute("file.embedImages", json!({})).unwrap();
    assert_eq!(v["embedded"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn font_step_keeps_proportions() {
    let mut s = Session::new(Map::new("Mitte"));
    let a = s.execute("node.addChild", json!({"text": "A"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.execute("node.addChild", json!({"id": a, "text": "a1"})).unwrap();
    let size = |s: &Session, id: usize| crate::model::base_font_size(s.map.depth(id)) * s.map.nodes[id].font_scale.unwrap_or(1.0);
    let before: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
    s.execute("node.fontStep", json!({"all": true, "delta": 1})).unwrap();
    let after: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
    assert_eq!(after, vec![24.0, 18.0, 16.0]);
    assert!(after.iter().zip(&before).all(|(a, b)| a > b));
    s.execute("edit.undo", json!({})).unwrap();
    let undone: Vec<f32> = s.map.preorder().iter().map(|&i| size(&s, i)).collect();
    assert_eq!(undone, before);
    s.execute("node.fontStep", json!({"id": a, "delta": -1})).unwrap();
    assert_eq!(size(&s, a), 14.0);
    // unter 8 Punkt für Punkt, über 72 in Zehnern, wie in Word
    for _ in 0..30 {
        s.execute("node.fontStep", json!({"id": a, "delta": -1})).unwrap();
    }
    assert_eq!(size(&s, a), 1.0);
    // um einen Punkt (Strg+] / Strg+[)
    s.execute("node.fontStep", json!({"id": a, "delta": 1, "points": true})).unwrap();
    assert_eq!(size(&s, a), 2.0);
    s.execute("node.font", json!({"id": a, "size": 400})).unwrap();
    s.execute("node.fontStep", json!({"id": a, "delta": 1, "points": true})).unwrap();
    assert_eq!(size(&s, a), 400.0);
    s.execute("node.fontStep", json!({"id": a, "delta": -1, "points": true})).unwrap();
    assert_eq!(size(&s, a), 399.0);
}

#[test]
fn title_block_presets_and_fields() {
    let mut s = Session::new(Map::new("Mitte"));
    let tb = |s: &Session| crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).title_block;
    s.execute("style.paper", json!({"titleBlock": {"preset": "compact"}})).unwrap();
    assert!(tb(&s).on);
    assert!(crate::page::TbPreset::find("compact").unwrap().matches(&tb(&s).fields));
    s.execute("style.paper", json!({"titleBlock": {"set": {"index": 1, "value": "pj"}}})).unwrap();
    assert_eq!(tb(&s).fields[1], ("Erstellt von".into(), "pj".into()));
    // Vorlage wechseln behält eingetragene Inhalte gleicher Felder
    s.execute("style.paper", json!({"titleBlock": {"preset": "standard"}})).unwrap();
    assert!(tb(&s).fields.contains(&("Erstellt von".into(), "pj".into())));
    s.execute("style.paper", json!({"titleBlock": {"preset": "compact"}})).unwrap();
    s.execute("style.paper", json!({"titleBlock": {"add": ["Kunde", "ACME"], "at": 1}})).unwrap();
    assert_eq!(tb(&s).fields[1].0, "Kunde");
    s.execute("style.paper", json!({"titleBlock": {"move": {"from": 1, "to": 4}}})).unwrap();
    assert_eq!(tb(&s).fields[4].0, "Kunde");
    s.execute("style.paper", json!({"titleBlock": {"remove": 4}})).unwrap();
    assert_eq!(tb(&s).fields.len(), 4);
    assert!(s.execute("style.paper", json!({"titleBlock": {"remove": 9}})).is_err());
    assert!(s.execute("style.paper", json!({"titleBlock": {"preset": "xyz"}})).is_err());
}

#[test]
fn paper_format_command() {
    let mut s = Session::new(Map::new("Mitte"));
    let r = s.execute("style.paper", json!({"paper": "a3", "orientation": "landscape"})).unwrap();
    assert_eq!(r["canvas"], true);
    let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.paper, "A3");
    assert_eq!(ps.orientation, crate::page::Orientation::Landscape);
    // bleibt beim Speichern erhalten
    let st = crate::model::MapStyle::decode(&s.map.style.encode());
    assert_eq!(st.page, s.map.style.page);
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.style.page.is_none());
    s.execute("style.paper", json!({"paper": "none"})).unwrap();
    assert!(!crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).canvas);
    // Schriftkopf ohne Blatt schaltet das Blatt ein
    s.execute("style.paper", json!({"header": ["{titel}", "", ""]})).unwrap();
    assert!(crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).canvas);
    s.execute("style.paper", json!({"paper": "none"})).unwrap();
    assert!(s.execute("style.paper", json!({"paper": "A9"})).is_err());
    s.execute("style.paper", json!({"scale": 50, "header": ["{titel}", "", "Seite {seite}"]})).unwrap();
    let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!((ps.scale_pct, ps.header[2].as_str()), (50.0, "Seite {seite}"));
    s.execute("style.paper", json!({"titleBlock": {"on": true, "corner": "bl", "pages": "first"}})).unwrap();
    let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert!(ps.title_block.on && ps.title_block.corner == crate::page::Corner::BottomLeft && ps.title_block.fields.len() == crate::page::TITLE_BLOCK_PRESETS[0].fields.len());
    s.execute("style.paper", json!({"titleBlock": {"fields": [["Kunde", "ACME"], ["Nr.", "7"]]}})).unwrap();
    let ps = crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap());
    assert_eq!(ps.title_block.fields, vec![("Kunde".to_string(), "ACME".to_string()), ("Nr.".to_string(), "7".to_string())]);
    assert!(s.execute("style.paper", json!({"titleBlock": {"corner": "mitte"}})).is_err());
    s.execute("style.paper", json!({"paper": "custom", "width": 600, "height": 200})).unwrap();
    assert_eq!(crate::page::PageSetup::decode(s.map.style.page.as_deref().unwrap()).custom, (600.0, 200.0));
}

#[test]
fn password_protects_file_and_backup_bytes() {
    let dir = std::env::temp_dir().join(format!("mindfrei-pw-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("geheim.mm");
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "Vertraulich"})).unwrap();
    assert!(s.execute("file.protect", json!({"password": ""})).is_err());
    s.execute("file.protect", json!({"password": "sesam"})).unwrap();
    s.execute("file.saveAs", json!({"path": f.to_string_lossy()})).unwrap();
    let raw = std::fs::read(&f).unwrap();
    assert!(crate::crypt::is_encrypted(&raw));
    assert!(!raw.windows(11).any(|w| w == b"Vertraulich"));
    assert_eq!(Session::open(&f).err().as_deref(), Some(crate::crypt::NEEDS_PASSWORD));
    assert_eq!(Session::open_with(&f, Some("falsch")).err().as_deref(), Some(crate::crypt::WRONG_PASSWORD));
    // über den Befehl öffnen; das Kennwort bleibt für das nächste Speichern
    let mut t = Session::default();
    t.execute("file.open", json!({"path": f.to_string_lossy(), "password": "sesam"})).unwrap();
    assert_eq!(t.password.as_deref(), Some("sesam"));
    assert_eq!(t.map.nodes[t.map.nodes[t.map.root].children[0]].text, "Vertraulich");
    assert!(crate::crypt::is_encrypted(&t.file_bytes().unwrap()));
    // Schutz aufheben: wieder lesbares XML
    t.execute("file.protect", json!({"remove": true})).unwrap();
    assert!(t.dirty);
    t.execute("file.save", json!({})).unwrap();
    assert!(std::fs::read_to_string(&f).unwrap().contains("Vertraulich"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_current_or_all_pages() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "Eins"})).unwrap();
    s.execute("page.add", json!({"title": "Zweite"})).unwrap();
    s.execute("node.addChild", json!({"text": "Zwei"})).unwrap();
    let content = |s: &mut Session, p: Json| s.execute("file.export", p).unwrap()["content"].as_str().unwrap().to_string();
    let cur = content(&mut s, json!({"format": "md"}));
    assert!(cur.contains("Zwei") && !cur.contains("Eins"));
    let all = content(&mut s, json!({"format": "md", "pages": "all"}));
    assert!(all.find("Eins").unwrap() < all.find("Zwei").unwrap(), "Seiten in Dateireihenfolge");
    for f in ["txt", "html", "opml"] {
        let t = content(&mut s, json!({"format": f, "pages": "all"}));
        assert!(t.contains("Eins") && t.contains("Zwei"), "{f}");
    }
    assert!(s.execute("file.export", json!({"format": "md", "pages": "beide"})).is_err());
    // aktuelle Seite bleibt die aktuelle
    assert_eq!(s.map.page_index, 1);
    let dir = std::env::temp_dir().join(format!("mindfrei-pages-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for f in ["docx", "xlsx", "xmind", "pptx"] {
        let path = dir.join(format!("x.{f}"));
        s.execute("file.export", json!({"format": f, "pages": "all", "path": path.to_string_lossy()})).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 100, "{f}");
    }
    assert!(s.execute("file.export", json!({"format": "mmap", "pages": "all", "path": dir.join("x.mmap").to_string_lossy()})).is_err());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(crate::export::numbered_path(std::path::Path::new("/a/b.png"), 1, 3), std::path::PathBuf::from("/a/b-2.png"));
    assert_eq!(crate::export::numbered_path(std::path::Path::new("/a/b.png"), 0, 1), std::path::PathBuf::from("/a/b.png"));
}

#[test]
fn move_with_avoid_never_ends_on_another_topic() {
    let mut s = Session::new(Map::new("Mitte"));
    let a = s.map.add_child(s.map.root, "Ast");
    s.map.nodes[a].free = Some((-400.0, 0.0));
    let r = s.execute("node.move", json!({"id": a, "dx": 400.0, "dy": 0.0, "avoid": true})).unwrap();
    let dx = r["dx"].as_f64().unwrap();
    assert!(dx > 0.0 && dx < 400.0, "{dx}");
    assert_eq!(s.map.nodes[a].free, Some((-400.0 + dx as f32, 0.0)));
    // ohne avoid unverändert frei
    let r = s.execute("node.move", json!({"id": a, "dx": 10.0, "dy": 5.0})).unwrap();
    assert_eq!((r["dx"].as_f64(), r["dy"].as_f64()), (Some(10.0), Some(5.0)));
    // dahinter ist Platz
    let r = s.execute("node.move", json!({"id": a, "dx": 900.0, "dy": 0.0, "avoid": true})).unwrap();
    assert_eq!(r["dx"].as_f64(), Some(900.0));
}

#[test]
fn several_topics_move_together() {
    let mut s = Session::new(Map::new("Mitte"));
    let root = s.map.root;
    let a = s.map.add_child(root, "Ast");
    let kid = s.map.add_child(a, "Unterpunkt");
    let b = s.map.add_child(root, "Frei");
    s.map.nodes[b].free = Some((300.0, 200.0));
    // der Unterpunkt geht schon mit seinem Ast mit
    s.execute("node.move", json!({"ids": [a, kid, "1"], "dx": 40, "dy": -20})).unwrap();
    assert_eq!((s.map.nodes[a].offset, s.map.nodes[kid].offset, s.map.nodes[b].free), (Some((40.0, -20.0)), None, Some((340.0, 180.0))));
    assert_eq!(s.undo.len(), 1);
    // was mitgeht, steht nicht im Weg
    let r = s.execute("node.move", json!({"ids": [root, a, b], "dx": 900, "dy": 0, "avoid": true})).unwrap();
    assert_eq!(r["dx"].as_f64(), Some(900.0));
    // eine gesperrte Auswahl stört nicht, ein gesperrter Punkt darunter schon
    s.execute("node.lock", json!({"id": kid, "locked": true})).unwrap();
    s.sel = kid;
    s.execute("node.move", json!({"ids": [a], "dx": 1, "dy": 0})).unwrap();
    let before = s.map.clone();
    assert!(s.execute("node.move", json!({"ids": [b, kid], "dx": 1, "dy": 0})).is_err());
    assert_eq!(s.map, before);
}

#[test]
fn page_navigation_keeps_history_and_copy_is_atomic() {
    let mut s = Session::new(Map::new("Original"));
    s.execute("page.add", json!({"title":"Zweite"})).unwrap();
    s.execute("page.rename", json!({"title":"Umbenannt"})).unwrap();
    s.execute("edit.undo", json!({})).unwrap();
    s.dirty = false;
    s.execute("page.switch", json!({"index":0})).unwrap();
    assert!(!s.dirty);
    assert_eq!((s.undo.len(), s.redo.len()), (1, 1));
    s.execute("edit.redo", json!({})).unwrap();
    assert_eq!(s.map.title_of_page(), "Umbenannt");
    let before = s.map.clone();
    assert!(s.execute("page.add", json!({"copy":true,"source":42})).is_err());
    assert_eq!(s.map, before);
    s.execute("page.add", json!({"copy":true,"source":0,"title":"Kopie"})).unwrap();
    assert_eq!(s.map.page_titles(), ["Seite 1", "Kopie", "Umbenannt"]);
    assert_eq!(s.map.nodes[s.map.root].text, "Original");
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map, before);
}

#[test]
fn pages_add_switch_rename_delete_roundtrip() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "auf Seite 1"})).unwrap();
    s.execute("page.add", json!({"title": "Zweite"})).unwrap();
    assert_eq!(s.map.page_index, 1);
    assert_eq!(s.map.nodes[s.map.root].children.len(), 0);
    s.execute("node.addChild", json!({"text": "auf Seite 2"})).unwrap();
    s.execute("page.add", json!({"title": "Dritte", "copy": true})).unwrap();
    assert_eq!(s.map.page_titles(), vec!["Seite 1", "Zweite", "Dritte"]);
    s.execute("page.rename", json!({"index": 0, "title": "Erste"})).unwrap();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    assert_eq!(s.map.nodes[s.map.nodes[s.map.root].children[0]].text, "auf Seite 1");
    let m = roundtrip(&s.map);
    assert_eq!(m.page_titles(), vec!["Erste", "Zweite", "Dritte"]);
    assert_eq!(m.page_index, 0);
    let mut s2 = Session::new(m);
    s2.execute("page.switch", json!({"title": "Dritte"})).unwrap();
    assert_eq!(s2.map.nodes[s2.map.nodes[s2.map.root].children[0]].text, "auf Seite 2");
    s2.execute("page.move", json!({"to": 0})).unwrap();
    assert_eq!(s2.map.page_titles(), vec!["Dritte", "Erste", "Zweite"]);
    s2.execute("page.delete", json!({})).unwrap();
    assert_eq!(s2.map.page_titles(), vec!["Erste", "Zweite"]);
    s2.execute("page.delete", json!({"index": 1})).unwrap();
    assert!(s2.execute("page.delete", json!({})).is_err());
    assert_eq!(s2.map.page_count(), 1);
    // Rückgängig stellt die Seite wieder her
    s2.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s2.map.page_count(), 2);
}

#[test]
fn kanban_preserves_layout_and_subtree() {
    let mut s = Session::default();
    let col = s.map.add_child(s.map.root, "Plan");
    let card = s.map.add_child(col, "Karte");
    let other = s.map.add_child(col, "Zweite");
    let child = s.map.add_child(card, "Detail");
    s.map.nodes[card].offset = Some((30.0, -20.0));
    assert!(s.execute("kanban.move", json!({"id": child, "column": "Neu"})).is_err());
    assert!(s.execute("kanban.move", json!({"id": card, "column": "Neu", "index": -1})).is_err());
    assert_eq!(s.map.nodes[s.map.root].children, [col]);
    s.execute("kanban.move", json!({"id": card, "column": col, "index": 1})).unwrap();
    assert_eq!(s.map.nodes[col].children, [other, card]);
    s.execute("kanban.move", json!({"id": card, "column": "Fertig"})).unwrap();
    assert_eq!(s.map.nodes[card].offset, Some((30.0, -20.0)));
    assert_eq!(s.map.nodes[card].children, [child]);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.nodes[col].children, [other, card]);
}

#[test]
fn brainstorm_and_kanban() {
    let mut s = Session::default();
    let v = s.execute("brainstorm.idea", json!({"text": "Idee 1"})).unwrap();
    let a = v["id"].as_u64().unwrap() as usize;
    s.execute("brainstorm.idea", json!({"text": "Idee 2", "group": "Später"})).unwrap();
    let root = s.map.root;
    let cols: Vec<String> = s.map.nodes[root].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect();
    assert_eq!(cols, vec!["Ideen", "Später"]);
    s.execute("kanban.move", json!({"id": a, "column": "Später", "index": 0})).unwrap();
    let spaeter = s.map.nodes[root].children[1];
    assert_eq!(s.map.nodes[spaeter].children[0], a);
    assert_eq!(s.map.nodes[spaeter].children.len(), 2);
    // Spalten selbst sind keine Karten
    assert!(s.execute("kanban.move", json!({"id": spaeter, "column": "Ideen"})).is_err());
    assert!(s.execute("brainstorm.idea", json!({"text": "  "})).is_err());
}

/// Die Kopie einer Seite ist eine eigene: Was auf ihr Thema verweist, führt auf der Kopie zur Kopie.
#[test]
fn a_copied_page_points_at_itself() {
    let mut s = Session::new(Map::new("Plan"));
    let id = s.execute("node.addChild", json!({"id": 0, "text": "Punkt"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.map.name_nodes();
    let old = s.map.nodes[0].uid.clone();
    s.execute("slide.auto", json!({})).unwrap();
    s.map.nodes[id].link = Some(format!("#{old}"));
    s.execute("page.add", json!({"copy": true})).unwrap();
    let new = s.map.nodes[s.map.root].uid.clone();
    assert!(!new.is_empty() && new != old);
    assert_eq!(s.map.nodes[id].link, Some(format!("#{new}")));
    // ein Link vom Original auf einen Punkt der Kopie führt zur Kopie
    s.execute("page.switch", json!({"index": 0})).unwrap();
    s.execute("node.linkTo", json!({"id": 0, "target": id, "page": 1})).unwrap();
    let uid = s.map.nodes[0].link.clone().unwrap();
    assert_eq!(crate::links::topic_on(&crate::compare::pages(&s.map), 0, uid.trim_start_matches('#')), Some((1, id)));
    s.execute("page.switch", json!({"index": 1})).unwrap();
    assert_eq!(crate::slides::slides(&s.map)[0].node, new);
    let first = s.map.page(0).unwrap();
    assert_eq!((first.nodes[0].uid.as_str(), first.nodes[id].link.clone()), (old.as_str(), Some(format!("#{old}"))));
}

/// Die eigene Datei noch einmal als Seiten eingefügt: Die neuen Seiten haben eigene Kennungen, und Links
/// zwischen ihnen bleiben unter ihnen.
#[test]
fn the_same_file_added_as_pages_gets_its_own_topics() {
    let dir = std::env::temp_dir().join(format!("mindfrei-seiten-doppelt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plan.mm");
    let mut s = Session::new(Map::new("Plan"));
    s.execute("page.add", json!({"title": "Zwei"})).unwrap();
    let id = s.execute("node.addChild", json!({"id": 0, "text": "Ziel"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.execute("page.switch", json!({"index": 0})).unwrap();
    let from = s.execute("node.addChild", json!({"id": 0, "text": "Von"})).unwrap()["id"].clone();
    s.execute("node.linkTo", json!({"id": from, "target": id, "page": 1})).unwrap();
    s.save_to(file.clone()).unwrap();
    s.execute("file.merge", json!({"path": file.to_str().unwrap(), "as": "pages"})).unwrap();
    let pages = crate::compare::pages(&s.map);
    let mut uids: Vec<&str> = pages.iter().flat_map(|p| p.preorder().into_iter().map(|i| p.nodes[i].uid.as_str())).filter(|u| !u.is_empty()).collect();
    let all = uids.len();
    uids.sort();
    uids.dedup();
    assert_eq!(uids.len(), all);
    let from = from.as_u64().unwrap() as usize;
    let link = pages[2].nodes[from].link.clone().unwrap();
    assert_eq!(crate::links::topic_on(&pages, 2, link.trim_start_matches('#')), Some((3, id)));
    std::fs::remove_dir_all(dir).ok();
}

/// Derselbe Punkt auf zwei neuen Seiten eingefügt ergibt zwei Kennungen, auch solange die Seiten selbst noch keine
/// tragen.
#[test]
fn the_same_paste_on_two_new_pages_gets_two_identifiers() {
    let mut s = Session::new(Map::new("Plan"));
    let id = s.execute("node.addChild", json!({"id": 0, "text": "Punkt"})).unwrap()["id"].clone();
    s.execute("edit.copy", json!({"id": id})).unwrap();
    let uids: Vec<String> = (0..2)
        .map(|_| {
            s.execute("page.add", json!({"title": "Neu"})).unwrap();
            let new = s.execute("edit.paste", json!({"id": 0})).unwrap()["id"].as_u64().unwrap() as usize;
            s.map.ensure_uid(new)
        })
        .collect();
    assert_ne!(uids[0], uids[1]);
}

/// Verschieben durch Ausschneiden: Steht ein Unterpunkt inzwischen auf einer anderen Seite wieder, wird er hier eine
/// Kopie.
#[test]
fn a_moved_branch_leaves_a_topic_that_lives_on_another_page_alone() {
    let mut s = Session::new(Map::new("Plan"));
    let top = s.execute("node.addChild", json!({"id": 0, "text": "Ast"})).unwrap()["id"].as_u64().unwrap() as usize;
    let sub = s.execute("node.addChild", json!({"id": top, "text": "Blatt"})).unwrap()["id"].as_u64().unwrap() as usize;
    let (a, b) = (s.map.ensure_uid(top), s.map.ensure_uid(sub));
    s.execute("page.add", json!({"title": "Zwei"})).unwrap();
    let other = s.execute("node.addChild", json!({"id": 0, "text": "Blatt"})).unwrap()["id"].as_u64().unwrap() as usize;
    s.map.nodes[other].uid = b.clone();
    s.execute("page.switch", json!({"index": 0})).unwrap();
    s.execute("edit.cut", json!({"id": top})).unwrap();
    let new = s.execute("edit.paste", json!({"id": 0})).unwrap()["id"].as_u64().unwrap() as usize;
    assert_eq!(s.map.nodes[new].uid, a);
    let leaf = s.map.nodes[new].children[0];
    assert_ne!(s.map.ensure_uid(leaf), b);
}
