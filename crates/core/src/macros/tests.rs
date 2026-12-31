use super::*;
use std::sync::Once;

/// Eigene Datei für alle Tests; jeder nimmt eigene Namen.
fn setup() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let f = std::env::temp_dir().join(format!("mindfrei-makros-{}", std::process::id())).join("Makros.json");
        let _ = std::fs::remove_file(&f);
        set_file(f);
    });
}

/// Map mit drei Hauptästen; A und B haben je zwei Unterpunkte.
fn session() -> (Session, [NodeId; 3]) {
    setup();
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "A");
    let b = m.add_child(m.root, "B");
    let c = m.add_child(m.root, "C");
    for (p, t) in [(a, "a1"), (a, "a2"), (b, "b1"), (b, "b2")] {
        m.add_child(p, t);
    }
    let mut s = Session::new(m);
    s.sel = a;
    (s, [a, b, c])
}

fn run(s: &mut Session, cmd: &str, p: Json) -> Json {
    s.execute(cmd, p).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

fn texts(s: &Session, n: NodeId) -> Vec<String> {
    s.map.nodes[n].children.iter().map(|&c| s.map.nodes[c].text.clone()).collect()
}

fn child(s: &Session, n: NodeId, i: usize) -> NodeId {
    s.map.nodes[n].children[i]
}

#[test]
fn ways_lead_everywhere_and_back() {
    let (mut s, _) = session();
    let all = s.map.preorder();
    for &x in &all {
        for &y in &all {
            assert_eq!(Way::between(&s.map, x, y).follow(&s.map, x), Some(y), "{x} → {y}");
        }
    }
    s.map.remove(all[1]);
    let far = Way { up: 9, shift: 0, down: vec![] };
    assert_eq!(far.follow(&s.map, s.map.root), None);
    assert_eq!(Way { up: 0, shift: i64::MAX, down: vec![] }.follow(&s.map, all[4]), None);
    assert_eq!(Way { up: 0, shift: 0, down: vec![usize::MAX] }.follow(&s.map, s.map.root), None);
}

/// Kommandozeile und MCP nennen Themen als Pfad oder Text: Auch solche Aufnahmen gelten für jedes Thema.
#[test]
fn recorded_paths_work_elsewhere() {
    let (mut s, [_, b, c]) = session();
    run(&mut s, "node.select", json!({"path": "0"}));
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.font", json!({"path": "0", "italic": true}));
    run(&mut s, "node.set", json!({"find": "a1", "bold": true}));
    run(&mut s, "arrow.add", json!({"from": "0/0", "to": "0/1"}));
    run(&mut s, "macro.stop", json!({"name": "Pfade"}));
    run(&mut s, "macro.run", json!({"name": "Pfade", "path": "1"}));
    let (b1, b2) = (child(&s, b, 0), child(&s, b, 1));
    assert!(s.map.nodes[b].italic && s.map.nodes[b1].bold && !s.map.nodes[c].italic);
    assert_eq!(s.map.arrows.iter().filter(|l| (l.from, l.to) == (b1, b2)).count(), 1);
    // Suchtext beim Ersetzen bleibt Suchtext
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "edit.replace", json!({"find": "a2", "replace": "x", "all": true}));
    run(&mut s, "macro.stop", json!({"name": "Ersetzen"}));
    let m = run(&mut s, "macro.list", json!({}));
    let step = m["macros"].as_array().unwrap().iter().find(|m| m["name"] == "Ersetzen").unwrap()["steps"][0].clone();
    assert_eq!(step["params"]["find"], "a2");
}

/// Aufnehmen an A, abspielen an B: neue Themen, Text und Format landen an der entsprechenden Stelle.
#[test]
fn record_here_play_there() {
    let (mut s, [a, b, c]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    let new = run(&mut s, "node.addChild", json!({"id": a, "text": ""}))["id"].as_u64().unwrap() as usize;
    s.sel = new;
    // so schreibt die Oberfläche den ersten Text eines neuen Themas
    s.map.nodes[new].text = "Offen".into();
    s.rec_append("node.edit", new, json!({"newText": "Offen"}));
    // mit der Maus das erste Unterthema gewählt
    let a1 = child(&s, a, 0);
    s.sel = a1;
    run(&mut s, "node.font", json!({"italic": true}));
    let r = run(&mut s, "macro.stop", json!({"name": "Hin und her"}));
    assert_eq!((r["steps"].as_u64(), r["skipped"].as_u64()), (Some(4), Some(0)));
    assert!(s.recorder.is_none());

    let before = s.map.clone();
    let undo = s.undo.len();
    run(&mut s, "macro.run", json!({"name": "hin und HER", "id": b}));
    assert_eq!(texts(&s, b), ["b1", "b2", "Offen"]);
    assert_eq!(s.map.nodes[b].bold, s.map.nodes[a].bold);
    assert_eq!(s.map.nodes[child(&s, b, 0)].italic, s.map.nodes[a1].italic);
    assert_ne!(s.map.nodes[child(&s, b, 0)].italic, before.nodes[child(&s, b, 0)].italic);
    // ein einziger Schritt im Verlauf
    assert_eq!(s.undo.len(), undo + 1);
    run(&mut s, "edit.undo", json!({}));
    assert!(s.map == before);

    // C hat keine Unterpunkte, also auch keinen zwei Stellen vor dem neuen
    assert!(s.execute("macro.run", json!({"name": "Hin und her", "ids": [b, c]})).is_err());
    assert!(s.map == before);
    let r = run(&mut s, "macro.run", json!({"name": "Hin und her", "ids": [b, a]}));
    assert_eq!(r["topics"], 2);
    assert_eq!((texts(&s, b).len(), texts(&s, a).len()), (3, 4));
}

#[test]
fn all_or_nothing() {
    let (mut s, [a, b, c]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    let id = child(&s, a, 1);
    run(&mut s, "node.font", json!({"id": id, "bold": true}));
    run(&mut s, "macro.stop", json!({"name": "Zweites fett"}));
    let before = (s.map.clone(), s.undo.len(), s.sel);
    // C hat keine Unterpunkte: auch B bleibt, wie es war
    let e = s.execute("macro.run", json!({"name": "Zweites fett", "ids": [b, c]})).unwrap_err();
    assert!(e.contains("Schritt 2"), "{e}");
    assert!(s.map == before.0 && s.undo.len() == before.1 && s.sel == before.2);
    assert!(!s.quiet && !s.bundled);
    assert!(s.execute("macro.run", json!({"name": "gibt es nicht"})).is_err());
}

#[test]
fn undo_and_redo_while_recording() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "node.font", json!({"id": a, "italic": true}));
    run(&mut s, "macro.record", json!({}));
    let n = |s: &Session| s.recorder.as_ref().map(|r| r.len()).unwrap();
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    run(&mut s, "inspect.stats", json!({}));
    let kids = s.map.nodes[a].children.clone();
    s.execute_many(&kids, "node.font", json!({"bold": true})).unwrap();
    assert_eq!(n(&s), 3);
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(n(&s), 1, "beide Unterpunkte waren ein Schritt");
    run(&mut s, "edit.redo", json!({}));
    assert_eq!(n(&s), 3);
    run(&mut s, "edit.undo", json!({"steps": 2}));
    assert_eq!(n(&s), 0);
    // vor den Anfang der Aufnahme zurück: nichts mehr zu entfernen
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(n(&s), 0);
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    assert_eq!(n(&s), 1);
}

#[test]
fn failed_batches_leave_no_steps() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.font", json!({"id": a, "bold": true}));
    assert!(s.execute_steps("x", vec![("node.font", json!({"id": a, "italic": true})), ("node.font", json!({"id": 999_999, "italic": true}))]).is_err());
    assert!(s.execute("node.font", json!({"id": 999_999, "bold": true})).is_err());
    assert_eq!(s.recorder.as_ref().unwrap().len(), 1);
    // danach zeichnet sie weiter auf
    run(&mut s, "node.font", json!({"id": a, "italic": true}));
    assert_eq!(s.recorder.as_ref().unwrap().len(), 2);
}

/// Direkte Änderungen (mit der Maus) werden gezählt, nicht verschwiegen.
#[test]
fn direct_changes_are_reported() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "macro.record", json!({}));
    s.checkpoint("Verschieben");
    s.map.nodes[a].free = Some((10.0, 10.0));
    let rec = &run(&mut s, "macro.list", json!({}))["recording"];
    assert_eq!(*rec, json!({"steps": 0, "skipped": 1}));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.recorder.as_ref().unwrap().skipped(), 0);
    assert!(s.execute("macro.stop", json!({"name": "leer"})).is_err(), "ohne Schritte nichts speichern");
    assert!(s.recorder.is_some(), "die Aufnahme läuft nach dem Fehler weiter");
    run(&mut s, "macro.discard", json!({}));
    assert!(s.execute("macro.discard", json!({})).is_err());
}

/// Tippen in der Seitenleiste ändert die Map bei jedem Zeichen; im Makro steht nur der letzte Stand.
#[test]
fn typing_is_one_step() {
    let (mut s, [a, b, _]) = session();
    run(&mut s, "macro.record", json!({}));
    let write = |s: &mut Session, id: NodeId, text: &str| {
        s.checkpoint("Eigenschaften");
        for (i, c) in text.char_indices() {
            s.map.nodes[id].note = text[..i + c.len_utf8()].into();
            s.rec_typed("node.set", id, json!({"note": s.map.nodes[id].note}));
        }
    };
    write(&mut s, a, "Größe");
    s.checkpoint("Eigenschaften");
    s.map.nodes[a].link = Some("a.de".into());
    s.rec_typed("node.set", a, json!({"link": "a.de"}));
    let r = s.recorder.as_ref().unwrap();
    assert_eq!((r.len(), r.skipped()), (2, 0), "{:?}", r.steps());
    // jede Eingabe ist im Verlauf ein eigener Schritt, also auch hier
    run(&mut s, "edit.undo", json!({}));
    assert_eq!(s.recorder.as_ref().unwrap().len(), 1);
    let child = child(&s, a, 0);
    write(&mut s, child, "Kind");
    run(&mut s, "macro.stop", json!({"name": "Getippt"}));
    run(&mut s, "macro.run", json!({"name": "Getippt", "id": b}));
    assert_eq!((s.map.nodes[b].note.as_str(), s.map.nodes[b].link.as_deref()), ("Größe", None));
    assert_eq!(s.map.nodes[self::child(&s, b, 0)].note, "Kind");
}

/// Ein Regler schickt viele Zwischenwerte: Im Makro steht nur der letzte.
#[test]
fn sliders_are_one_step() {
    let (mut s, [a, b, _]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.lineSpacing", json!({"id": a, "value": 1.5}));
    s.quiet = true;
    for i in 1..20 {
        for id in [a, b] {
            run(&mut s, "node.lineSpacing", json!({"id": id, "value": 1.0 + i as f32 * 0.05}));
        }
    }
    s.quiet = false;
    let steps = s.recorder.as_ref().unwrap().steps();
    assert_eq!(steps.len(), 3, "{steps:?}");
    assert!((steps[2].params["value"].as_f64().unwrap() - 1.95).abs() < 1e-6);
}

/// Themen in den Parametern (Beziehung, Umhängen) gehen ebenfalls relativ mit.
#[test]
fn topics_in_params_are_relative() {
    let (mut s, [a, b, _]) = session();
    run(&mut s, "macro.record", json!({}));
    let (a1, a2) = (child(&s, a, 0), child(&s, a, 1));
    run(&mut s, "arrow.add", json!({"from": a1, "to": a2, "label": "dann"}));
    run(&mut s, "node.reparent", json!({"id": a2, "parent": a1}));
    run(&mut s, "macro.stop", json!({"name": "Kette"}));
    let (b1, b2) = (child(&s, b, 0), child(&s, b, 1));
    run(&mut s, "macro.run", json!({"name": "Kette", "id": b}));
    let last = s.map.arrows.last().unwrap();
    assert_eq!((last.from, last.to), (b1, b2));
    assert_eq!(s.map.nodes[b2].parent, Some(b1));
}

/// Eine Beziehung heißt im Makro nach ihren beiden Themen, nicht nach ihrer Nummer in der Map.
#[test]
fn arrows_go_by_their_topics() {
    let (mut s, [a, b, c]) = session();
    run(&mut s, "arrow.add", json!({"from": c, "to": b, "label": "alt"}));
    let (a1, a2, b1, b2) = (child(&s, a, 0), child(&s, a, 1), child(&s, b, 0), child(&s, b, 1));
    s.sel = a1;
    run(&mut s, "macro.record", json!({}));
    let i = run(&mut s, "arrow.add", json!({"from": a1, "to": a2}))["index"].clone();
    run(&mut s, "arrow.set", json!({"index": i, "color": "#ff0000"}));
    run(&mut s, "arrow.style", json!({"indices": [i], "dash": "dot"}));
    run(&mut s, "text.format", json!({"part": "arrow", "index": i, "bold": true}));
    s.checkpoint("Eigenschaften");
    for t in ["d", "da", "dann"] {
        s.map.arrows[1].label = t.into();
        s.rec_typed("arrow.set", a1, json!({"index": i, "label": t}));
    }
    run(&mut s, "arrow.set", json!({"index": i, "from": a2, "to": a1}));
    assert_eq!(run(&mut s, "macro.stop", json!({"name": "Pfeil"})), json!({"name": "Pfeil", "steps": 6, "skipped": 0}));

    let before = s.map.arrows.clone();
    run(&mut s, "macro.run", json!({"name": "Pfeil", "id": b1}));
    assert_eq!(s.map.arrows[..2], before[..]);
    let (old, new) = (&s.map.arrows[1], &s.map.arrows[2]);
    assert_eq!((new.from, new.to, new.label.as_str(), new.color.as_deref()), (b2, b1, "dann", Some("#ff0000")));
    assert_eq!((&new.look, new.look.is_some()), (&old.look, true));
    // noch einmal: gemeint ist immer die gerade angelegte
    run(&mut s, "macro.run", json!({"name": "Pfeil", "id": b1}));
    assert_eq!((s.map.arrows.len(), &s.map.arrows[3]), (4, &s.map.arrows[2]));

    // ohne Beziehung an dieser Stelle bleibt die Map, wie sie ist
    s.sel = a1;
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "arrow.remove", json!({"index": 1}));
    run(&mut s, "macro.stop", json!({"name": "Pfeil weg"}));
    let before = s.map.clone();
    let e = s.execute("macro.run", json!({"name": "Pfeil weg", "id": a1})).unwrap_err();
    assert!(e.contains("die Beziehung dafür fehlt") && s.map == before, "{e}");
    run(&mut s, "macro.run", json!({"name": "Pfeil weg", "id": b1}));
    assert_eq!(s.map.arrows.len(), 2);
}

/// „Diese Seite“ ist beim Abspielen die dann gezeigte; auf eine neue Seite geht es nur einzeln.
#[test]
fn the_shown_page() {
    let (mut s, [a, b, _]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "page.add", json!({}));
    let i = s.map.page_index;
    run(&mut s, "page.rename", json!({"index": i, "title": "Ideen"}));
    let root = s.map.root;
    run(&mut s, "node.addChild", json!({"id": root, "text": "Erste"}));
    run(&mut s, "macro.stop", json!({"name": "Ideenseite"}));
    run(&mut s, "macro.run", json!({"name": "Ideenseite"}));
    assert_eq!((s.map.page_index, s.map.page_titles()[1..].to_vec()), (2, vec!["Ideen".to_string(); 2]));
    assert_eq!(texts(&s, s.map.root), ["Erste"]);
    run(&mut s, "page.switch", json!({"index": 0}));
    let before = s.map.clone();
    assert!(s.execute("macro.run", json!({"name": "Ideenseite", "ids": [a, b]})).unwrap_err().contains("wechselt die Seite"));
    assert!(s.map == before);
}

/// Die Aufnahme beginnt auf der gezeigten Seite, und Nummern von Themen gelten nur dort.
#[test]
fn recording_on_another_page() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "page.add", json!({}));
    let [x, y, z] = ["X", "Y", "Z"].map(|t| s.map.add_child(s.map.root, t));
    s.sel = x;
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "node.font", json!({"id": y, "bold": true}));
    run(&mut s, "macro.stop", json!({"name": "Nachbar fett"}));
    run(&mut s, "macro.run", json!({"name": "Nachbar fett", "id": y}));
    assert!(s.map.nodes[z].bold, "der Nachbar, nicht das Thema selbst");
    // dieselbe Nummer auf der anderen Seite ist ein anderes Thema
    run(&mut s, "macro.record", json!({}));
    s.rec_typed("node.set", a, json!({"note": "hier"}));
    s.map.switch_page(0).unwrap();
    s.rec_typed("node.set", a, json!({"note": "dort"}));
    assert_eq!(s.recorder.as_ref().unwrap().len(), 2);
}

/// Eine Karte in eine Spalte ziehen meint die Spalte mit diesem Namen, auch in einer anderen Map.
#[test]
fn columns_go_by_name() {
    let (mut s, [a, b, c]) = session();
    let a1 = child(&s, a, 0);
    s.sel = a1;
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "kanban.move", json!({"id": a1, "column": c, "index": 0}));
    run(&mut s, "macro.stop", json!({"name": "Nach C"}));
    let b2 = child(&s, b, 1);
    run(&mut s, "macro.run", json!({"name": "Nach C", "id": b2}));
    assert_eq!(texts(&s, c), ["b2", "a1"]);
    let mut other = Session::new(Map::new("Leer"));
    let x = other.map.add_child(other.map.root, "X");
    let card = other.map.add_child(x, "Karte");
    run(&mut other, "macro.run", json!({"name": "Nach C", "id": card}));
    assert_eq!(texts(&other, other.map.root), ["X", "C"]);
}

/// Was der ganzen Map gilt, gilt ihr auch beim Abspielen; `sheet.apply` nennt mit `id` eine Vorlage.
#[test]
fn whole_map_steps_stay_whole() {
    let (mut s, [a, b, _]) = session();
    for n in [a, b] {
        run(&mut s, "node.comment", json!({"id": n, "text": "K", "author": "P", "date": "1.1."}));
    }
    let mut again = s.clone();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "comment.clear", json!({}));
    run(&mut s, "sheet.apply", json!({"id": "iso7200"}));
    run(&mut s, "source.add", json!({"title": "Handbuch"}));
    run(&mut s, "rules.add", json!({"name": "Eilig", "when": {"tags": ["eilig"]}, "look": {"fill": "#ff0000"}}));
    run(&mut s, "filter.set", json!({"tags": ["eilig"]}));
    run(&mut s, "macro.stop", json!({"name": "Aufräumen"}));
    assert!(s.map.all_threads().is_empty() && s.map.style.page.is_some());
    run(&mut again, "macro.run", json!({"name": "Aufräumen"}));
    assert_eq!(again.map, s.map);
}

/// Beim Abspielen bekommt jeder Befehl, der an einem Thema hängt, dessen `id`. Bedeutet sie etwas
/// anderes als keine (nur dieses Thema statt der ganzen Map), gehört er in `for_map`.
#[test]
fn an_id_means_the_selection() {
    let (mut s, [a, ..]) = session();
    for n in s.map.preorder() {
        for (cmd, p) in [
            ("node.comment", json!({"id": n, "text": "K", "author": "P", "date": "1.1."})),
            ("node.note", json!({"id": n, "text": "Notiz"})),
            ("node.tags", json!({"id": n, "tags": ["t"]})),
            ("node.font", json!({"id": n, "bold": true, "size": 20})),
            ("node.shadow", json!({"id": n, "shadow": true})),
        ] {
            let _ = s.execute(cmd, p);
        }
    }
    for spec in crate::engine::command_specs().iter().filter(|c| allowed(c.id) && !for_map(c.id)) {
        let (mut without, mut with) = (s.clone(), s.clone());
        let (x, y) = (without.execute(spec.id, json!({})), with.execute(spec.id, json!({"id": a})));
        assert_eq!(x.is_ok(), y.is_ok(), "{}: {x:?} {y:?}", spec.id);
        assert!(without.map == with.map, "{} gehört in for_map", spec.id);
    }
}

/// Gelöschte Themen: Danach geht es beim Elternthema weiter.
#[test]
fn delete_inside_a_macro() {
    let (mut s, [a, b, _]) = session();
    run(&mut s, "macro.record", json!({}));
    let a1 = child(&s, a, 0);
    run(&mut s, "node.delete", json!({"id": a1}));
    let a2 = child(&s, a, 0);
    run(&mut s, "node.font", json!({"id": a2, "bold": true}));
    run(&mut s, "macro.stop", json!({"name": "Erstes weg"}));
    run(&mut s, "macro.run", json!({"name": "Erstes weg", "id": b}));
    assert_eq!(texts(&s, b), ["b2"]);
    assert_eq!(s.map.nodes[child(&s, b, 0)].bold, s.map.nodes[a2].bold);
}

#[test]
fn only_harmless_steps() {
    let (mut s, [a, ..]) = session();
    for bad in ["file.save", "file.merge", "macro.run", "inspect.stats", "gibt.esNicht"] {
        assert!(s.execute("macro.save", json!({"name": "böse", "steps": [{"cmd": bad}]})).is_err(), "{bad}");
    }
    assert!(s.execute("macro.save", json!({"name": "böse", "steps": []})).is_err());
    assert!(s.execute("macro.save", json!({"name": "böse", "steps": [{"cmd": "node.font", "params": [1]}]})).is_err());
    assert!(s.execute("macro.save", json!({"name": " ", "steps": [{"cmd": "node.font"}]})).is_err());
    // von Hand geschrieben, wie es ein Agent täte
    run(&mut s, "macro.save", json!({"name": "Von Hand", "steps": [{"cmd": "node.addChild", "params": {"text": "1"}}, {"cmd": "node.addChild", "at": {"up": 1}, "params": {"text": "2"}}]}));
    run(&mut s, "macro.run", json!({"name": "Von Hand", "id": a}));
    assert_eq!(texts(&s, a), ["a1", "a2", "1", "2"]);
    // während der Aufnahme nicht abspielen
    run(&mut s, "macro.record", json!({}));
    assert!(s.execute("macro.record", json!({})).is_err());
    assert!(s.execute("macro.run", json!({"name": "Von Hand"})).is_err());
}

#[test]
fn names_replace_rename_delete() {
    let dir = std::env::temp_dir().join(format!("mindfrei-makros-liste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let f = dir.join("neu").join("Makros.json");
    let step = |c: &str| vec![Step { cmd: c.into(), at: Way::default(), params: json!({}) }];
    assert_eq!(load(&f), Ok(vec![]));
    save(&f, " Wichtig ", step("node.font"), false).unwrap();
    save(&f, "Aufgabe", step("node.font"), false).unwrap();
    assert!(save(&f, "wichtig", step("node.font"), false).is_err());
    save(&f, "Wichtig", step("node.fill"), true).unwrap();
    assert!(rename(&f, "Aufgabe", "WICHTIG").is_err());
    rename(&f, "Aufgabe", "Zuletzt").unwrap();
    assert_eq!(load(&f).unwrap().iter().map(|m| m.name.clone()).collect::<Vec<_>>(), ["Wichtig", "Zuletzt"]);
    delete(&f, "zuletzt").unwrap();
    assert!(delete(&f, "zuletzt").is_err());
    // beschädigte Datei: melden statt überschreiben
    std::fs::write(&f, "{kaputt").unwrap();
    assert!(save(&f, "Neu", step("node.font"), false).is_err());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "{kaputt");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Nachverfolgen ein- und ausschalten gehört wie in Word ins Makro und gilt danach.
#[test]
fn a_macro_can_switch_tracking() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "track.set", json!({"on": true}));
    run(&mut s, "node.addChild", json!({"id": a, "text": "neu"}));
    run(&mut s, "track.set", json!({"on": false}));
    assert_eq!(run(&mut s, "macro.stop", json!({"name": "Nachverfolgen"}))["skipped"], 0);
    for before in [false, true] {
        let (mut t, _) = session();
        run(&mut t, "track.set", json!({"on": before}));
        run(&mut t, "macro.run", json!({"name": "Nachverfolgen"}));
        assert!(!t.map.tracking(), "das Makro hat ausgeschaltet, vorher: {before}");
        assert_eq!(t.map.changes().len(), 1, "vorher: {before}");
    }
}

/// Was auf einer anderen Seite liegt, nennt das Makro mit seinem Pfad dort, nicht mit einem Punkt der offenen Seite.
#[test]
fn a_macro_reaches_other_pages() {
    let (mut s, [a, ..]) = session();
    run(&mut s, "page.add", json!({"title": "Zweite"}));
    let far = s.map.add_child(0, "Fern");
    run(&mut s, "node.set", json!({"id": far, "background": "#ffcc00"}));
    run(&mut s, "page.switch", json!({"index": 0}));
    s.sel = a;
    run(&mut s, "macro.record", json!({}));
    run(&mut s, "format.copyFrom", json!({"id": a, "from": far, "page": 1}));
    run(&mut s, "node.linkTo", json!({"id": a, "target": far, "page": 1}));
    assert_eq!(run(&mut s, "macro.stop", json!({"name": "Fern"}))["skipped"], 0);
    let link = s.map.nodes[a].link.clone();
    assert!(link.is_some());
    run(&mut s, "edit.undo", json!({}));
    run(&mut s, "edit.undo", json!({}));
    assert_eq!((&s.map.nodes[a].link, &s.map.nodes[a].background), (&None, &None));
    s.sel = a;
    run(&mut s, "macro.run", json!({"name": "Fern"}));
    assert_eq!(s.map.nodes[a].background.as_deref(), Some("#ffcc00"));
    assert_eq!(s.map.topic_by_uid(&s.map.nodes[a].link.as_ref().unwrap()[1..]), Some((1, far)));
}
