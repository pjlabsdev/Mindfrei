use super::*;
use mindfrei_core::props;

fn probe() -> buttons::Probe {
    surfaces::start(|_| {})
}

#[test]
fn the_filter_steps_back_and_selects() {
    let mut p = probe();
    assert!(!p.app.gate("filter.clear").open());
    p.app.exec("node.tags", json!({"id": 3, "tags": ["Wichtig"]}));
    p.app.exec("filter.set", json!({"tags": ["Wichtig"]}));
    p.app.run("view.filter");
    p.frames(vec![], 3);
    assert_eq!(p.app.filter_hits(), Some(1));
    let dim = p.app.faded().unwrap();
    assert!(!dim.contains_key(&3) && dim.contains_key(&1));
    p.app.run("filter.select");
    assert!(p.app.s.sel == 3 && p.app.multi.is_empty());
    p.app.run("filter.clear");
    assert!(p.app.faded().is_none() && p.app.pane_on("view.filter"));
    p.app.run("view.filter");
    assert!(!p.app.pane_on("view.filter"));
}

#[test]
fn a_saved_view_comes_back() {
    let mut p = probe();
    p.frames(vec![], 3);
    p.app.zoom = 0.8;
    p.app.pan = vec2(-80.0, 40.0);
    p.app.run("view.save");
    p.frames(vec![], 3);
    p.press("OK");
    let name = mindfrei_core::views::of(&p.app.s.map)[0].name.clone();
    (p.app.zoom, p.app.pan) = (2.0, vec2(0.0, 0.0));
    p.app.show_view(&name);
    assert!((p.app.zoom - 0.8).abs() < 1e-3 && (p.app.pan - vec2(-80.0, 40.0)).length() < 0.1, "{} {:?}", p.app.zoom, p.app.pan);
}

#[test]
fn a_saved_focus_comes_back_from_anywhere() {
    let mut p = probe();
    p.frames(vec![], 3);
    let root = p.app.s.map.root;
    let (a, b) = (p.app.s.map.nodes[root].children[0], p.app.s.map.nodes[root].children[1]);
    p.app.s.sel = a;
    p.app.run("view.focus");
    p.frames(vec![], 3);
    p.app.run("view.save");
    p.frames(vec![], 3);
    p.press("OK");
    let name = mindfrei_core::views::of(&p.app.s.map)[0].name.clone();
    for sel in [root, b] {
        p.app.view_root = None;
        p.app.s.sel = sel;
        p.frames(vec![], 3);
        p.app.show_view(&name);
        p.frames(vec![], 3);
        assert_eq!((p.app.view_root, p.app.s.sel), (Some(a), a));
    }
}

#[test]
fn after_the_focus_the_map_looks_as_before() {
    let mut p = probe();
    p.frames(vec![], 3);
    let a = p.app.s.map.nodes[p.app.s.map.root].children[0];
    p.app.s.sel = a;
    p.app.center_on = Some(a);
    p.frames(vec![], 30);
    p.app.zoom *= 0.9;
    p.frames(vec![], 3);
    let was = (p.app.zoom, p.app.pan);
    for way in 0..2 {
        p.app.run("view.focus");
        p.frames(vec![], 30);
        assert!(p.app.view_root == Some(a) && (p.app.zoom, p.app.pan) != was);
        if way == 0 {
            p.app.run("view.focus");
        } else {
            p.app.end_focus();
        }
        p.frames(vec![], 30);
        assert!(p.app.view_root.is_none() && (p.app.zoom - was.0).abs() < 1e-3 && (p.app.pan - was.1).length() < 1.0, "{was:?} {} {:?}", p.app.zoom, p.app.pan);
    }
}

#[test]
fn a_row_goes_on_from_the_dialog() {
    let mut p = probe();
    let root = p.app.s.map.root;
    let id = p.app.exec("node.addChild", json!({"id": root, "text": "Woche 1"})).unwrap()["id"].as_u64().unwrap() as usize;
    p.app.s.sel = id;
    p.app.run("edit.series");
    p.frames(vec![], 3);
    assert!(p.shows("Woche 4"));
    p.press("OK");
    assert_eq!(p.app.s.map.nodes[p.app.s.sel].text, "Woche 4");
    p.app.s.sel = root;
    assert!(!p.app.gate("edit.series").open());
}

#[test]
fn a_guarded_file_asks_before_it_is_saved() {
    let mut p = probe();
    let file = std::env::temp_dir().join(format!("mindfrei-nur-lesen-{}.mm", std::process::id()));
    p.app.exec("file.protectChanges", json!({"password": "auf"}));
    p.app.exec("file.saveAs", json!({"path": file, "overwrite": true}));
    p.app.opened(Session::open(&file).unwrap(), &file);
    assert!(p.app.s.read_only);
    p.app.exec("node.addChild", json!({"id": 0, "text": "Neu"}));
    assert!(!p.app.save_auto() && !p.app.data.dialog_open());
    assert!(!p.app.save(false) && p.app.data.dialog_open());
    p.app.data.dlg = None;
    p.app.exec("file.unlock", json!({"password": "auf"}));
    assert!(p.app.save(false));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn values_reach_every_selected_topic_and_the_status_line() {
    let mut p = probe();
    p.app.s.sel = 1;
    p.app.multi = [1, 2].into_iter().collect();
    p.app.run("node.valueEdit");
    if let Some(dialogs::Dlg::Value { value, .. }) = &mut p.app.data.dlg {
        *value = Some("20".into());
    }
    p.frames(vec![], 3);
    p.press("OK");
    p.app.exec("sums.set", json!({"sums": [{"name": "Kosten", "unit": "€"}]}));
    p.frames(vec![], 3);
    assert!(p.app.s.map.nodes[2].attr("Kosten") == Some("20"));
    assert!(p.shows("Summe Kosten: 40 €"));
}

/// Verschiedene Werte: Das Feld ist leer, und „OK“ macht sie nicht gleich.
#[test]
fn different_values_stay_until_one_is_typed() {
    let mut p = probe();
    p.app.exec("node.attribute", json!({"id": 1, "name": "Kosten", "value": "10"}));
    p.app.exec("node.attribute", json!({"id": 2, "name": "Kosten", "value": "30"}));
    p.app.s.sel = 1;
    p.app.multi = [2].into();
    p.app.run("node.valueEdit");
    p.frames(vec![], 3);
    assert!(matches!(&p.app.data.dlg, Some(dialogs::Dlg::Value { value: None, .. })));
    assert!(p.shows("verschieden"));
    p.press("OK");
    assert!(p.app.data.dlg.is_none());
    assert_eq!([1, 2].map(|i| p.app.s.map.nodes[i].attr("Kosten")), [Some("10"), Some("30")]);
}

#[test]
fn sources_are_cited_with_a_click() {
    let mut p = probe();
    p.app.s.sel = 1;
    p.app.exec("source.add", json!({"title": "Ordnung", "authors": ["Berger, Kim"], "year": "2020"}));
    p.app.run("view.sources");
    p.frames(vec![], 3);
    let (_, texts) = p.frames(vec![], 2);
    let row = texts.iter().find(|t| t.1.starts_with("Ordnung")).expect("Quelle in der Liste").0.center();
    p.click(row);
    assert_eq!(mindfrei_core::sources::cites(&p.app.s.map, 1).len(), 1);
    p.app.run("source.bibliography");
    assert!(props::get(&p.app.s.map, mindfrei_core::sources::P_SOURCES).is_some());
    assert!(p.app.s.map.nodes.iter().any(|n| n.alive && n.text.contains("Berger")));
}

/// Eine aufgeklappte Regel hält ihren Entwurf nicht gegen die Mindmap durch.
#[test]
fn an_open_rule_follows_the_map() {
    let mut p = probe();
    p.app.exec("rules.add", json!({"preset": "done"}));
    p.app.run("view.rules");
    p.press(&format!("{} (0)", tr("Erledigte grau")));
    assert!(p.shows(tr("Auch alle Unterpunkte")), "aufgeklappt");
    let steps = p.app.s.undo.len();
    p.press(tr("Auch alle Unterpunkte"));
    assert!(rules::of(&p.app.s.map)[0].below && p.app.s.undo.len() == steps + 1);
    // Rückgängig bleibt zurückgenommen
    p.app.exec("edit.undo", json!({}));
    p.frames(vec![], 4);
    assert!(!rules::of(&p.app.s.map)[0].below && !p.app.s.redo.is_empty());
    // von anderswo ausgeschaltet
    let mut all = rules::of(&p.app.s.map);
    all[0].off = true;
    p.app.exec("rules.set", json!({"rules": all}));
    p.frames(vec![], 4);
    assert!(rules::of(&p.app.s.map)[0].off);
    // eine andere Mindmap behält ihre Regel
    let mut other = Session::new(Map::new("Andere"));
    other.execute("rules.add", json!({"preset": "overdue"})).unwrap();
    let theirs = rules::of(&other.map);
    p.app.opened(other, std::path::Path::new("Andere.mm"));
    p.frames(vec![], 4);
    assert_eq!(rules::of(&p.app.s.map), theirs);
}
