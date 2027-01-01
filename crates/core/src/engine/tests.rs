use super::*;

#[test]
fn change_case_modes() {
    assert_eq!(change_case("hallo WELT. noch was", "sentence").as_deref(), Some("Hallo welt. Noch was"));
    assert_eq!(change_case("hallo welt", "title").as_deref(), Some("Hallo Welt"));
    assert_eq!(change_case("Straße", "upper").as_deref(), Some("STRAßE"));
    assert_eq!(change_case("STRAßE", "lower").as_deref(), Some("straße"));
    assert_eq!(change_case("maß 3.5 mm, siehe mindfrei.de. (ja!) nein", "sentence").as_deref(), Some("Maß 3.5 mm, siehe mindfrei.de. (Ja!) Nein"));
    assert_eq!(change_case("rohr 3.5mm auf mindfrei.de", "title").as_deref(), Some("Rohr 3.5mm Auf Mindfrei.de"));
    assert_eq!(change_case("AbC", "toggle").as_deref(), Some("aBc"));
    assert_eq!(change_case("ÄÖÜ", "lower").as_deref(), Some("äöü"));
    assert!(change_case("x", "quer").is_none());
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "neues thema"})).unwrap();
    let id = s.sel;
    s.execute("node.changeCase", json!({"id": id, "mode": "upper"})).unwrap();
    assert_eq!(s.map.nodes[id].text, "NEUES THEMA");
    assert!(s.execute("node.changeCase", json!({"id": id, "mode": "quer"})).is_err());
}

#[test]
fn commands_build_and_undo() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addSibling", json!({"text": "B"})).unwrap();
    s.execute("node.addChild", json!({"text": "B1"})).unwrap();
    assert_eq!(s.map.count(), 4);
    assert_eq!(s.map.nodes[s.resolve_path("1/0").unwrap()].text, "B1");
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.count(), 3);
    s.execute("edit.redo", json!({})).unwrap();
    assert_eq!(s.map.count(), 4);
    assert!(s.execute("node.delete", json!({"path": ""})).is_err());
    assert_eq!(s.map.count(), 4, "fehlgeschlagener Befehl ändert nichts");
}

#[test]
fn format_painter_copies_the_look() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"text": "A1"})).unwrap();
    let a = s.resolve_path("0").unwrap();
    let a1 = s.resolve_path("0/0").unwrap();
    s.sel = s.map.root;
    s.execute("node.addChild", json!({"text": "B"})).unwrap();
    s.execute("node.addChild", json!({"text": "B1"})).unwrap();
    let b = s.resolve_path("1").unwrap();
    let b1 = s.resolve_path("1/0").unwrap();
    s.execute("format.branchColor", json!({"id": a, "color": "#c00000"})).unwrap();
    s.execute("node.font", json!({"id": a, "family": "Lato", "size": 20, "underline": true, "strike": true, "align": "right", "color": "#112233"})).unwrap();
    s.execute("format.marker", json!({"id": a, "color": "#ffee00"})).unwrap();
    let icon = crate::model::icons().next().unwrap_or_default().to_string();
    s.execute("node.icon", json!({"id": b1, "icon": icon})).unwrap();
    s.execute("node.icon", json!({"id": a, "icon": crate::model::icons().nth(5).unwrap_or_default()})).unwrap();
    let icons_before = s.map.nodes[b1].icons.clone();
    assert!(!icons_before.is_empty());
    // Hauptast (16 pt) auf Unterpunkt (14 pt): Größe in Punkt, alles Weitere gleich
    s.execute("format.copyFrom", json!({"id": b1, "from": a})).unwrap();
    let (src, n) = (&s.map.nodes[a], &s.map.nodes[b1]);
    assert_eq!(n.font.as_deref(), Some("Lato"));
    let pt = |d: usize, sc: Option<f32>| crate::model::base_font_size(d) * sc.unwrap_or(1.0);
    assert!((pt(2, n.font_scale) - pt(1, src.font_scale)).abs() < 0.01, "gleiche Größe in Punkt");
    assert!(n.underline && n.strike);
    assert_eq!(n.align.as_deref(), Some("right"));
    assert_eq!(n.text_color.as_deref(), Some("#112233"));
    assert_eq!(n.background.as_deref(), Some("#ffee00"));
    assert_eq!(n.color.as_deref(), Some("#c00000"), "Astfarbe wie an der Quelle sichtbar");
    assert_eq!(n.icons, icons_before, "Symbole sind Inhalt und bleiben");
    // Unterpunkt ohne eigene Farbe zeigt die Farbe seines Hauptasts – die kommt mit
    s.execute("format.copyFrom", json!({"id": b, "from": a1})).unwrap();
    assert_eq!(s.map.nodes[b].color.as_deref(), Some("#c00000"));
    assert!((pt(1, s.map.nodes[b].font_scale) - 14.0).abs() < 0.01, "14 pt wie die Quelle");
    s.execute("format.copyFrom", json!({"id": b, "from": a1})).unwrap();
    s.execute("format.copyFrom", json!({"id": b1, "from": a1})).unwrap();
    assert_eq!(s.map.nodes[b1].font_scale, None, "gleiche Ebene, Standardgröße bleibt Standard");
    // innerhalb desselben Asts keine überflüssige eigene Farbe
    s.execute("format.copyFrom", json!({"id": a1, "from": b1})).unwrap();
    assert_eq!(s.map.nodes[a1].color, None);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.map.nodes[a1].font, None);
    // automatische Farbe (Farbreihe des Designs) kommt so mit, wie sie zu sehen ist
    s.sel = s.map.root;
    s.execute("node.addChild", json!({"text": "C"})).unwrap();
    let c = s.resolve_path("2").unwrap();
    let pal = json!(["#000001", "#000002", "#000003"]);
    s.execute("format.copyFrom", json!({"id": b1, "from": c, "palette": pal, "fromAuto": "center", "toAuto": "left"})).unwrap();
    assert_eq!(s.map.nodes[b1].color.as_deref(), Some("#000003"));
    assert_eq!(s.map.nodes[b1].align.as_deref(), Some("center"), "Hauptthema ist von sich aus mittig");
    s.execute("format.copyFrom", json!({"id": b1, "from": c, "palette": pal, "fromAuto": "center", "toAuto": "center"})).unwrap();
    assert_eq!(s.map.nodes[b1].align, None, "Ziel wäre ohnehin mittig");
    // ohne Angabe der automatischen Ausrichtung bleibt eine feste Angabe fest
    s.execute("node.font", json!({"id": c, "align": "left"})).unwrap();
    s.execute("format.copyFrom", json!({"id": b1, "from": c})).unwrap();
    assert_eq!(s.map.nodes[b1].align.as_deref(), Some("left"));
    // sehr kleine Schrift auf das zentrale Thema: bleibt 6 pt, auch nach dem Speichern
    s.execute("node.font", json!({"id": b1, "size": 6})).unwrap();
    s.execute("format.copyFrom", json!({"id": s.map.root, "from": b1})).unwrap();
    let sc = s.map.nodes[s.map.root].font_scale.unwrap_or(1.0);
    assert!((crate::model::FONT_SCALE_MIN..=crate::model::FONT_SCALE_MAX).contains(&sc) && (sc * 22.0 - 6.0).abs() < 0.01, "6 pt wie die Quelle");
    // Hauptast zurück auf seine eigene automatische Farbe: keine feste Farbe nötig
    s.execute("format.branchColor", json!({"id": b, "color": null})).unwrap();
    s.execute("node.addChild", json!({"id": b, "text": "B2"})).unwrap();
    let b2 = s.resolve_path("1/1").unwrap();
    s.execute("format.copyFrom", json!({"id": b1, "from": b2, "palette": pal})).unwrap();
    assert_eq!(s.map.nodes[b1].color, None);
}

#[test]
fn bends_reset_when_the_line_changes_place() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"text": "A1"})).unwrap();
    s.execute("node.addSibling", json!({"text": "A2"})).unwrap();
    let a = s.resolve_path("0").unwrap();
    let a1 = s.resolve_path("0/0").unwrap();
    let a2 = s.resolve_path("0/1").unwrap();
    let bend = json!([[40, -30], [-20, 10]]);
    for id in [a, a1, a2] {
        s.execute("node.bend", json!({"id": id, "bend": bend})).unwrap();
    }
    // Farbe ändern: Biegung bleibt
    s.execute("node.set", json!({"id": a1, "color": "#ff0000"})).unwrap();
    assert!(s.map.nodes[a1].bend.is_some());
    // eine Ebene tiefer: nur die Linie des umgehängten Punkts wird wieder automatisch
    s.execute("node.indent", json!({"id": a2})).unwrap();
    assert!(s.map.nodes[a2].bend.is_none() && s.map.nodes[a1].bend.is_some() && s.map.nodes[a].bend.is_some());
    // Hauptast wechselt die Seite: alle Linien seines Asts
    let other = if s.map.nodes[a].side == Side::Left { "right" } else { "left" };
    s.execute("node.set", json!({"id": a, "side": other})).unwrap();
    assert!(s.map.nodes[a].bend.is_none() && s.map.nodes[a1].bend.is_none());
    // Rückgängig bringt die Biegungen zurück
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.nodes[a1].bend.is_some());
    // andere Anordnung: alle Äste wieder automatisch
    s.execute("layout.direction", json!({"dir": "down"})).unwrap();
    assert!(s.map.nodes.iter().all(|n| n.bend.is_none()));
}

#[test]
fn make_main_moves_the_topic_itself() {
    let mut s = Session::default();
    let id = |v: serde_json::Value| v["id"].as_u64().unwrap() as usize;
    let a = id(s.execute("node.addChild", json!({"text": "A"})).unwrap());
    let b = id(s.execute("node.addChild", json!({"text": "B"})).unwrap());
    let c = id(s.execute("node.addChild", json!({"text": "C"})).unwrap());
    let d = id(s.execute("node.addChild", json!({"text": "D"})).unwrap());
    s.execute("node.addMain", json!({"text": "Z"})).unwrap();
    s.execute("node.set", json!({"id": a, "side": "left"})).unwrap();
    s.execute("node.move", json!({"id": c, "dx": 40, "dy": 20})).unwrap();
    let before = s.map.nodes.iter().filter(|n| n.alive).count();
    // tief liegender Punkt: samt Unterpunkt direkt hinter den bisherigen Hauptast, gleiche Seite
    let v = s.execute("node.makeMain", json!({"id": c})).unwrap();
    assert_eq!(v, json!({"id": c, "path": "1"}));
    assert_eq!((s.sel, s.map.nodes[c].parent, s.map.nodes[d].parent), (c, Some(s.map.root), Some(c)));
    assert_eq!((s.map.nodes[c].side, s.map.nodes[c].offset), (s.map.nodes[a].side, None));
    assert!(s.map.nodes[b].children.is_empty());
    assert_eq!(s.map.nodes[s.resolve_path("2").unwrap()].text, "Z");
    assert_eq!(s.map.nodes.iter().filter(|n| n.alive).count(), before, "es entsteht kein neuer Punkt");
    // schon Hauptast oder zentrales Thema: Hinweis statt Verlaufsschritt
    assert!(s.execute("node.makeMain", json!({"id": c})).is_err());
    assert!(s.execute("node.makeMain", json!({"id": s.map.root})).is_err());
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.path_of(c), "0/0/0");
    // freies Thema wird angehängt
    let f = id(s.execute("node.addFloating", json!({"text": "Frei", "x": 300, "y": 100})).unwrap());
    s.execute("node.makeMain", json!({"id": f})).unwrap();
    assert_eq!((s.map.nodes[f].free, s.map.nodes[f].parent), (None, Some(s.map.root)));
    // gesperrte Punkte bleiben, wo sie sind
    s.execute("node.lock", json!({"id": c})).unwrap();
    assert!(s.execute("node.makeMain", json!({"id": c})).is_err());
}

#[test]
fn indent_and_outdent() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"text": "A1"})).unwrap();
    s.execute("node.addSibling", json!({"text": "A2"})).unwrap();
    s.execute("node.addSibling", json!({"text": "A3"})).unwrap();
    let a2 = s.resolve_path("0/1").unwrap();
    // eine Ebene tiefer: wird letzter Unterpunkt von A1
    s.execute("node.indent", json!({"id": a2})).unwrap();
    assert_eq!(s.path_of(a2), "0/0/0");
    assert!(s.execute("node.indent", json!({"path": "0/0"})).is_err(), "erster Punkt hat keinen Nachbarn davor");
    // eine Ebene höher: direkt hinter den bisherigen Elternpunkt
    s.execute("node.outdent", json!({"id": a2})).unwrap();
    assert_eq!(s.path_of(a2), "0/1");
    assert_eq!(s.map.nodes[s.resolve_path("0/2").unwrap()].text, "A3");
    assert!(s.execute("node.outdent", json!({"path": "0"})).is_err(), "Hauptast bleibt am zentralen Thema");
    s.execute("node.outdent", json!({"id": a2})).unwrap();
    assert_eq!(s.path_of(a2), "1", "wird Hauptast direkt hinter A");
    assert_eq!(s.map.nodes[a2].side, s.map.nodes[s.resolve_path("0").unwrap()].side);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(s.path_of(a2), "0/1");
}

#[test]
fn no_color_option() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"text": "A1"})).unwrap();
    // Füllung „Keine Farbe“ geht auf jeder Ebene, auch am zentralen Thema
    for path in ["", "0", "0/0"] {
        s.execute("format.marker", json!({"path": path, "color": "none"})).unwrap();
        assert_eq!(s.map.nodes[s.resolve_path(path).unwrap()].background.as_deref(), Some("none"));
    }
    s.execute("format.branchColor", json!({"path": "0/0", "color": "NONE"})).unwrap();
    let a = s.resolve_path("0").unwrap();
    assert_eq!(s.map.nodes[a].color.as_deref(), Some("none"));
    s.execute("style.set", json!({"background": "none"})).unwrap();
    assert_eq!(s.map.style.background.as_deref(), Some("none"));
    assert!(s.execute("format.marker", json!({"path": "0", "color": "blau"})).is_err());
    assert!(s.execute("style.set", json!({"background": "blau"})).is_err());
    // Speichern und wieder öffnen; Freeplane-Farben bleiben gültig
    let text = mm::write(&s.map);
    assert!(!text.contains("BACKGROUND_COLOR=\"none\"") && !text.contains("COLOR=\"none\""));
    let back = mm::parse(&text).unwrap();
    assert_eq!(back.style.background.as_deref(), Some("none"));
    assert_eq!(back.nodes[back.root].background.as_deref(), Some("none"));
    let ba = back.nodes[back.root].children[0];
    assert_eq!(back.nodes[ba].color.as_deref(), Some("none"));
    assert_eq!(back.nodes[back.nodes[ba].children[0]].background.as_deref(), Some("none"));
    // zurück auf automatisch
    s.execute("format.marker", json!({"path": "0", "color": null})).unwrap();
    assert!(s.map.nodes[a].background.is_none());
}

#[test]
fn copy_paste_and_duplicate() {
    let mut s = Session::default();
    s.execute("node.addChild", json!({"text": "A"})).unwrap();
    s.execute("node.addChild", json!({"text": "A1"})).unwrap();
    s.execute("edit.copy", json!({"path": "0"})).unwrap();
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    assert_eq!(s.map.count(), 5);
    s.execute("edit.duplicate", json!({"path": "0"})).unwrap();
    assert_eq!(s.map.count(), 7);
    assert_eq!(s.map.nodes[s.resolve_path("1").unwrap()].text, "A");
}

/// Map: Mitte → A (A1, A2), B. Beziehungen A1→A2 (innen), A1→B und B→A (nach draußen),
/// Link von B auf A1, Link von A2 auf A1.
fn linked_session() -> (Session, [NodeId; 4]) {
    let mut s = Session::default();
    let a = s.map.add_child(s.map.root, "A");
    let a1 = s.map.add_child(a, "A1");
    let a2 = s.map.add_child(a, "A2");
    let b = s.map.add_child(s.map.root, "B");
    let arrow = |from, to, label: &str| Arrow { from, to, label: label.into(), color: Some("#ff0000".into()), bend: Some([(1.0, 2.0), (3.0, 4.0)]), look: None };
    s.map.arrows = vec![arrow(a1, a2, "innen"), arrow(a1, b, "raus"), arrow(b, a, "rein")];
    s.execute("node.linkTo", json!({"id": b, "target": a1})).unwrap();
    s.execute("node.linkTo", json!({"id": a2, "target": a1})).unwrap();
    (s, [a, a1, a2, b])
}

fn find(s: &Session, text: &str) -> Vec<NodeId> {
    s.map.preorder().into_iter().filter(|&i| s.map.nodes[i].text == text).collect()
}

fn arrows_by_text(s: &Session) -> Vec<(String, String, String)> {
    let mut v: Vec<_> = s.map.arrows.iter().map(|a| (s.map.nodes[a.from].text.clone(), s.map.nodes[a.to].text.clone(), a.label.clone())).collect();
    v.sort();
    v
}

fn link_target(s: &Session, id: NodeId) -> Option<NodeId> {
    let l = s.map.nodes[id].link.clone()?;
    s.map.nodes.iter().position(|n| n.alive && Some(n.uid.as_str()) == l.strip_prefix('#'))
}

#[test]
fn cut_paste_keeps_relations_and_links() {
    let (mut s, [a, _, _, b]) = linked_session();
    let before = arrows_by_text(&s);
    s.execute("edit.cut", json!({"id": a})).unwrap();
    // Ausgeschnitten: alle drei Beziehungen hängen am Teilbaum und sind weg
    assert!(s.map.arrows.is_empty());
    assert!(link_target(&s, b).is_none());
    s.execute("edit.paste", json!({"id": b})).unwrap();
    assert_eq!(arrows_by_text(&s), before);
    // Biegung, Farbe und Beschriftung bleiben
    assert!(s.map.arrows.iter().all(|x| x.color.as_deref() == Some("#ff0000") && x.bend == Some([(1.0, 2.0), (3.0, 4.0)])));
    let a1 = find(&s, "A1");
    assert_eq!(a1.len(), 1);
    // Link von draußen (B) und von drinnen (A2) zeigen auf das verschobene A1
    assert_eq!(link_target(&s, b), Some(a1[0]));
    assert_eq!(link_target(&s, find(&s, "A2")[0]), Some(a1[0]));
    // neues A hängt unter B
    assert_eq!(s.map.nodes[find(&s, "A")[0]].parent, Some(b));
    // Rückgängig und wieder einfügen: noch einmal ein Verschieben
    s.execute("edit.undo", json!({})).unwrap();
    assert!(s.map.arrows.is_empty());
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    assert_eq!(arrows_by_text(&s), before);
    assert_eq!(link_target(&s, b), Some(find(&s, "A1")[0]));
}

#[test]
fn second_paste_after_cut_is_a_copy() {
    let (mut s, [a, _, _, b]) = linked_session();
    s.execute("edit.cut", json!({"id": a})).unwrap();
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    let a1 = find(&s, "A1");
    let a2 = find(&s, "A2");
    assert_eq!((a1.len(), a2.len()), (2, 2));
    // die Kopie hat eigene Kennungen
    assert_ne!(s.map.nodes[a1[0]].uid, s.map.nodes[a1[1]].uid);
    // B zeigt weiter auf das verschobene Original
    assert_eq!(link_target(&s, b), Some(a1[0]));
    // die Kopie nimmt nur die innere Beziehung mit; ihr Link zeigt auf die eigene Kopie
    let inner = s.map.arrows.iter().filter(|x| x.label == "innen").count();
    assert_eq!((inner, s.map.arrows.len()), (2, 4));
    assert_eq!(link_target(&s, a2[1]), Some(a1[1]));
    assert_eq!(link_target(&s, a2[0]), Some(a1[0]));
}

#[test]
fn copy_and_duplicate_keep_inner_relations() {
    let (mut s, [a, a1, a2, b]) = linked_session();
    s.execute("edit.copy", json!({"id": a})).unwrap();
    s.execute("edit.paste", json!({"id": b})).unwrap();
    let copies = find(&s, "A1");
    assert_eq!(copies.len(), 2);
    let (c1, c2) = (copies[1], find(&s, "A2")[1]);
    assert!(s.map.arrows.iter().any(|x| x.from == c1 && x.to == c2 && x.label == "innen"));
    // Original bleibt unverändert verlinkt, die Kopie zeigt auf sich selbst
    assert_eq!(link_target(&s, b), Some(a1));
    assert_eq!(link_target(&s, a2), Some(a1));
    assert_eq!(link_target(&s, c2), Some(c1));
    // Beziehungen nach draußen werden beim Kopieren nicht verdoppelt
    assert_eq!(s.map.arrows.len(), 4);
    s.execute("edit.duplicate", json!({"id": a})).unwrap();
    assert_eq!(s.map.arrows.iter().filter(|x| x.label == "innen").count(), 3);
    assert_eq!(s.map.arrows.len(), 5);
}

#[test]
fn cut_paste_drops_relation_to_deleted_partner() {
    // Partner außerhalb wurde in der Zwischenzeit gelöscht: Beziehung entfällt, kein Fehler
    let (mut s, [a, _, _, b]) = linked_session();
    s.execute("edit.cut", json!({"id": a})).unwrap();
    s.execute("node.delete", json!({"id": b})).unwrap();
    s.execute("edit.paste", json!({"path": ""})).unwrap();
    assert_eq!(arrows_by_text(&s), vec![("A1".into(), "A2".into(), "innen".into())]);
}

#[test]
fn outline_roundtrip() {
    let subs = parse_outline("Ziele\n  Umsatz\n  Kunden\n    neu\nRisiken\n");
    assert_eq!(subs.len(), 2);
    assert_eq!(subs[0].count(), 4);
    // ohne Leerraum gehört das Zeichen zum Wort
    let tags: Vec<String> = parse_outline("#ff8800\n#Stichwort hier\n#").iter().map(|m| m.nodes[m.root].text.clone()).collect();
    assert_eq!(tags, ["#ff8800", "#Stichwort hier", "#"]);
    let md = parse_outline("# Titel\n## A\n- a1\n## B\n");
    assert_eq!(md.len(), 1);
    assert_eq!(md[0].count(), 4);
}

#[test]
fn headless_needs_paths() {
    let mut s = Session::default();
    assert!(s.execute_headless("file.save", json!({})).is_err());
}

fn review_pair() -> (Session, usize, usize) {
    let mut m = Map::new("Root");
    let a = m.add_child(m.root, "Alpha");
    let b = m.add_child(m.root, "Beta");
    let mut s = Session::new(m);
    s.execute("node.lock", json!({"id": a, "locked": true})).unwrap();
    s.sel = s.map.root;
    (s, a, b)
}

#[test]
fn review_merge() {
    let (mut s, a, b) = review_pair();
    let before = s.map.clone();
    let r = s.execute("node.merge", json!({"ids":[a,b]}));
    assert!(r.is_err() && s.map == before, "{r:?}, first={}, alive={}",s.map.nodes[a].text,s.map.nodes[b].alive);
}

#[test]
fn review_replace() {
    let (mut s, a, _) = review_pair();
    let r = s.execute("edit.replace", json!({"find":"Alpha","replace":"Changed","all":true}));
    assert_eq!(s.map.nodes[a].text,"Alpha","{r:?}");
}

#[cfg(not(target_arch="wasm32"))]
fn review_dir(id:&str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mf-review-{id}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&d).unwrap();
    d
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_versions() {
    let d = review_dir("versions");
    let p = d.join("Plan.mm");
    let mut paths = Vec::new();
    for t in ["A","B","C"] {
        Session::new(Map::new(t)).save_to(p.clone()).unwrap();
        paths.push(crate::more::backup(&p,50).unwrap());
    }
    let n = crate::more::list_versions(&p).len();
    std::fs::remove_dir_all(d).unwrap();
    assert_eq!(n,3,"{paths:?}");
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_folder() {
    let d = review_dir("folder");
    let mut s = Session::new(Map::new("Alt"));
    s.execute("file.importFolder",json!({"path":d,"as":"new"})).unwrap();
    std::fs::remove_dir_all(d).unwrap();
    assert!(s.undo.is_empty(),"undo={}",s.undo.len());
}

#[test]
#[cfg(not(target_arch="wasm32"))]
fn review_source() {
    let d = review_dir("source");
    let p = d.join("Plan.mm");
    let mut s = Session::new(Map::new("Alpha"));
    s.save_to(p.clone()).unwrap();
    let old = std::fs::read(&p).unwrap();
    let r = s.execute("file.export",json!({"format":"md","path":p}));
    let same = std::fs::read(&p).unwrap()==old;
    let valid = Session::open(&p).is_ok();
    std::fs::remove_dir_all(d).unwrap();
    assert!(same && valid,"{r:?}, valid={valid}");
}

/// Die Form der Map gilt für Haupt- und Unterthemen und bleibt beim Speichern erhalten; ein Design setzt sie zurück.
#[test]
fn map_shape_covers_main_topics() {
    use crate::model::{MapStyle, Shape};
    let mut s = Session::new(Map::new("Mitte"));
    assert_eq!((s.map.style.main_shape, s.map.style.one_shape()), (None, None));
    assert!(!s.map.style.underlined(1) && s.map.style.underlined(2));
    s.execute("style.set", json!({"shape": "underline"})).unwrap();
    assert_eq!(s.map.style.one_shape(), Some(Shape::Underline));
    assert!(s.map.style.underlined(1) && !s.map.style.underlined(0));
    assert_eq!(MapStyle::decode(&s.map.style.encode()), s.map.style);
    s.execute("style.set", json!({"mainShape": "capsule"})).unwrap();
    assert_eq!((s.map.style.shape, s.map.style.main_shape), (Shape::Underline, Some(Shape::Capsule)));
    assert!(s.execute("style.set", json!({"mainShape": "stern"})).is_err());
    s.execute("style.set", json!({"mainShape": null})).unwrap();
    assert_eq!(s.map.style.main_shape, None);
    s.execute("style.set", json!({"shape": "rect"})).unwrap();
    let name = crate::theme::designs()[0].name;
    s.execute("style.design", json!({"name": name})).unwrap();
    assert_eq!(s.map.style.main_shape, None);
}
