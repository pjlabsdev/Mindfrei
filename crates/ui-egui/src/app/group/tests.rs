use super::*;
use crate::app::headless::app;

/// Mitte mit den Ästen A B C D (A und C rechts, B und D links), unter A die Punkte a1 bis a4.
fn sample() -> (Mindfrei, [NodeId; 4], [NodeId; 4]) {
    let mut m = Map::new("Mitte");
    let main = ["A", "B", "C", "D"].map(|t| m.add_child(m.root, t));
    for (i, id) in main.into_iter().enumerate() {
        m.nodes[id].side = if i % 2 == 0 { Side::Right } else { Side::Left };
    }
    let sub = ["a1", "a2", "a3", "a4"].map(|t| m.add_child(main[0], t));
    (app(m), main, sub)
}

fn choose(app: &mut Mindfrei, ids: &[NodeId]) {
    app.s.sel = ids[0];
    app.multi = ids[1..].iter().copied().collect();
    app.notice = None;
}

fn texts(app: &Mindfrei, of: NodeId) -> String {
    app.s.map.nodes[of].children.iter().map(|&c| app.s.map.nodes[c].text.as_str()).collect::<Vec<_>>().join(" ")
}

fn hint(app: &Mindfrei) -> String {
    app.notice.as_ref().map(|n| format!("{} | {}", n.head, n.why)).unwrap_or_default()
}

/// Haben ihn erst einige, bekommen ihn alle, danach verlieren ihn alle – je ein Schritt.
#[test]
fn switches_act_like_in_word() {
    let ids = ["node.bold", "node.italic", "node.underline", "node.strike", "node.lock", "node.shadow", "node.callout", "node.boundary", "node.icon.idea", "align.right", "task.milestone"];
    for id in ids {
        let (mut app, _, sub) = sample();
        choose(&mut app, &sub[..1]);
        app.run(id);
        choose(&mut app, &sub[..3]);
        assert!(!app.is_on(id), "{id}: erst einer von dreien");
        let steps = app.s.undo.len();
        app.run(id);
        let on = |app: &mut Mindfrei, i: NodeId| {
            choose(app, &[i]);
            app.is_on(id)
        };
        assert_eq!([0, 1, 2, 3].map(|i| on(&mut app, sub[i])), [true, true, true, false], "{id}");
        assert_eq!(app.s.undo.len(), steps + 1, "{id}: ein Schritt");
        choose(&mut app, &sub[..3]);
        app.run(id);
        assert_eq!([0, 1, 2, 3].map(|i| on(&mut app, sub[i])), [false; 4], "{id}");
    }
}

/// Eine Zusammenfassung braucht Unterpunkte: Punkte ohne bleiben still außen vor.
#[test]
fn a_summary_leaves_out_topics_without_children() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[0], main[0]]);
    app.run("node.summary");
    assert!(app.s.map.nodes[main[0]].summary.is_some());
    assert_eq!(hint(&app), "");
}

#[test]
fn a_block_moves_together() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[2], sub[1]]);
    app.run("node.up");
    assert_eq!(texts(&app, main[0]), "a2 a3 a1 a4");
    assert_eq!((app.s.sel, app.multi.len()), (sub[2], 1), "die Auswahl bleibt");
    // oben ist Schluss, auch für den zweiten: der Block behält seine Reihenfolge
    app.run("node.up");
    assert_eq!(texts(&app, main[0]), "a2 a3 a1 a4");
    assert_eq!(hint(&app), "„Nach oben verschieben“ geht gerade nicht | Die ausgewählten Punkte stehen schon ganz oben.");
    app.run("node.down");
    app.run("node.down");
    assert_eq!(texts(&app, main[0]), "a1 a4 a2 a3");
    app.run("edit.undo");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4", "je Klick ein Schritt");
}

/// In der Zeichnung zählt nur die eigene Seite, in der Gliederung jede Zeile.
#[test]
fn up_and_down_follow_what_is_shown() {
    let (mut app, main, _) = sample();
    choose(&mut app, &main[2..3]);
    app.run("node.up");
    assert_eq!(texts(&app, 0), "C B A D", "A und C tauschen, B links behält seinen Platz");
    app.run("node.up");
    assert_eq!(hint(&app), "„Nach oben verschieben“ geht gerade nicht | Der Punkt steht schon an erster Stelle.");
    let (mut app, main, _) = sample();
    app.view = View::Outline;
    choose(&mut app, &main[2..3]);
    app.run("node.up");
    assert_eq!(texts(&app, 0), "A C B D");
}

#[test]
fn to_the_top_and_the_end_keep_the_order() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[3], sub[1]]);
    app.run("node.moveTop");
    assert_eq!(texts(&app, main[0]), "a2 a4 a1 a3");
    app.run("node.moveTop");
    assert!(hint(&app).starts_with("„An den Anfang“ geht gerade nicht"), "{}", hint(&app));
    choose(&mut app, &[sub[0], sub[1]]);
    app.run("node.moveBottom");
    assert_eq!(texts(&app, main[0]), "a4 a3 a2 a1");
}

#[test]
fn levels_shift_as_a_block() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[1], sub[2]]);
    app.run("node.indent");
    assert_eq!((texts(&app, main[0]).as_str(), texts(&app, sub[0]).as_str()), ("a1 a4", "a2 a3"));
    app.run("node.outdent");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4", "und wieder zurück, in derselben Reihenfolge");
    // der erste hat keinen Nachbarn darüber: dann bleibt auch der zweite
    choose(&mut app, &[sub[0], sub[1]]);
    app.run("node.indent");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4");
    assert!(hint(&app).starts_with("„Eine Ebene tiefer“ geht gerade nicht"), "{}", hint(&app));
}

#[test]
fn copies_are_selected() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[2], sub[0]]);
    app.run("edit.duplicate");
    assert_eq!(texts(&app, main[0]), "a1 a1 a2 a3 a3 a4");
    let name = |i: NodeId| app.s.map.nodes[i].text.clone();
    assert_eq!((name(app.s.sel), app.multi.iter().map(|&i| name(i)).collect::<Vec<_>>()), ("a3".into(), vec!["a1".to_string()]));
    assert!(!sub.contains(&app.s.sel));
    app.run("edit.undo");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4");
}

/// Mehrere gelöste Themen liegen nicht übereinander; Unterpunkte gehen mit.
#[test]
fn several_topics_become_free_and_back() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[main[0], sub[0], main[1]]);
    app.run("node.detach");
    let at = |app: &Mindfrei, i: NodeId| app.s.map.nodes[i].free;
    assert!(at(&app, main[0]).is_some() && at(&app, main[1]).is_some() && at(&app, main[0]) != at(&app, main[1]));
    assert_eq!(app.s.map.nodes[sub[0]].parent, Some(main[0]));
    app.run("node.attach");
    assert!(at(&app, main[0]).is_none() && at(&app, main[1]).is_none());
}

/// Was in einem eingeklappten Punkt steckt, sieht man nicht: Es bleibt nicht heimlich ausgewählt.
#[test]
fn folding_keeps_the_selection_visible() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[1], main[0]]);
    app.run("node.fold");
    assert!(app.s.map.nodes[main[0]].folded);
    assert_eq!((app.s.sel, app.multi.len()), (main[0], 0));
    app.run("node.fold");
    assert!(!app.s.map.nodes[main[0]].folded);
}

#[test]
fn locked_topics_stay_and_a_hint_says_so() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &sub[1..2]);
    app.run("node.lock");
    choose(&mut app, &[sub[2], sub[1]]);
    app.run("node.moveTop");
    assert_eq!(texts(&app, main[0]), "a3 a1 a2 a4");
    assert_eq!(hint(&app), "„An den Anfang“ ging nicht überall | Bei 1 von 2 Punkten ging es nicht: Das Thema ist gesperrt (Überprüfen › Schützen hebt es auf).");
    choose(&mut app, &[sub[1]]);
    app.run("node.moveBottom");
    assert_eq!(hint(&app), "„An das Ende“ geht gerade nicht | Das Thema ist gesperrt (Überprüfen › Schützen hebt es auf).");
}

/// Ein neuer Punkt ist allein ausgewählt; was danach kommt, trifft die alten nicht mehr.
#[test]
fn a_new_topic_ends_the_selection() {
    for id in ["node.child", "node.sibling", "node.before", "node.parent", "node.main", "node.floating", "node.sticky"] {
        let (mut app, _, sub) = sample();
        choose(&mut app, &sub[..2]);
        app.run(id);
        app.commit_edit();
        assert!(app.multi.is_empty() && !sub.contains(&app.s.sel), "{id}");
        app.run("node.italic");
        assert!(!app.s.map.nodes[sub[0]].italic && !app.s.map.nodes[sub[1]].italic, "{id}");
    }
}

/// „Alles auswählen“ und Entf: das zentrale Thema bleibt, alles andere ist weg.
#[test]
fn everything_but_the_centre_can_go() {
    let (mut app, _, _) = sample();
    app.run("edit.selectAll");
    app.run("node.delete");
    assert_eq!((app.s.map.count(), app.s.sel, app.multi.len()), (1, 0, 0));
    assert_eq!(hint(&app), "");
}

/// Die Astfarbe gilt für jeden Ast der Auswahl; das zentrale Thema hat keinen und stört nicht.
#[test]
fn a_colour_reaches_every_branch() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[0, sub[0], main[1]]);
    app.exec_sel("format.branchColor", json!({"color": "#112233"}));
    let color = |i: NodeId| app.s.map.nodes[i].color.as_deref();
    assert_eq!([color(main[0]), color(main[1]), color(main[2])], [Some("#112233"), Some("#112233"), None]);
    assert_eq!(hint(&app), "");
}

/// „Gleiche Ebene“ und Ähnliches: der bisherige Punkt bleibt der eigentlich ausgewählte.
#[test]
fn selecting_more_keeps_the_topic() {
    let (mut app, _, sub) = sample();
    choose(&mut app, &sub[2..3]);
    app.run("select.sameLevel");
    assert_eq!((app.s.sel, app.multi.len()), (sub[2], 3));
    assert_eq!(app.status, "4 Punkte ausgewählt");
    app.run("select.with.note");
    assert_eq!((app.s.sel, app.multi.len()), (sub[2], 3), "keine Treffer: die Auswahl bleibt");
    assert!(hint(&app).contains("Solche Punkte gibt es in der Map nicht"), "{}", hint(&app));
}

#[test]
fn sorting_says_when_there_is_nothing_to_do() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &main[..1]);
    app.run("node.sortChildren");
    assert_eq!(hint(&app), "„Unterpunkte A–Z sortieren“ ändert hier nichts | Die Unterpunkte stehen schon in alphabetischer Reihenfolge.");
    choose(&mut app, &sub[..1]);
    app.run("node.moveBottom");
    choose(&mut app, &main[..1]);
    app.run("node.sortChildren");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4");
    assert_eq!(hint(&app), "");
}

/// Ausgewählte Punkte nebeneinander sortieren sich an ihren Stellen, wie Absätze in Word.
#[test]
fn chosen_topics_sort_among_themselves() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[sub[0], sub[1], sub[3]]);
    app.run("node.sortChildren.desc");
    assert_eq!(texts(&app, main[0]), "a4 a2 a3 a1");
    assert_eq!((app.s.sel, app.multi.len()), (sub[0], 2), "die Auswahl bleibt");
    app.run("node.sortChildren.desc");
    assert!(hint(&app).contains("stehen schon von Z bis A"), "{}", hint(&app));
    app.run("edit.undo");
    assert_eq!(texts(&app, main[0]), "a1 a2 a3 a4");
    // unter verschiedenen Themen gibt es keine gemeinsame Reihenfolge
    choose(&mut app, &[sub[0], main[1]]);
    app.run("node.sortChildren");
    assert!(hint(&app).contains("keine Unterpunkte"), "{}", hint(&app));
}

/// Die Tasten verschieben alle ausgewählten Punkte, Unterpunkte nur einmal.
#[test]
fn keys_nudge_the_whole_selection() {
    let (mut app, main, sub) = sample();
    choose(&mut app, &[main[0], sub[0], main[1]]);
    app.nudge(10.0, 0.0);
    let off = |i: NodeId| app.s.map.nodes[i].offset;
    assert!(off(main[0]).is_some() && off(main[1]).is_some() && off(sub[0]).is_none());
}

/// Verschiedene Größen und Schriften: Die Felder bleiben leer, wie in Word, statt so zu tun, als
/// gälte der Wert des ersten Punkts für alle.
#[test]
fn fields_stay_empty_for_different_topics() {
    let (mut app, _, sub) = sample();
    choose(&mut app, &sub[..1]);
    app.exec_sel("node.font", json!({"size": 20, "family": "Lato"}));
    assert_eq!((app.shown_size(), app.shown_font()), (20.0, ("Lato".into(), false)));
    choose(&mut app, &sub[..2]);
    assert!(app.shown_size().is_nan());
    assert_eq!(app.shown_font(), (String::new(), false));
    app.exec_sel("node.font", json!({"size": 18, "family": null}));
    assert_eq!((app.shown_size(), app.shown_font()), (18.0, (crate::fonts::DEFAULT.into(), true)));
}

/// Die geltende Ausrichtung ist immer hervorgehoben, auch wenn niemand sie gewählt hat.
#[test]
fn the_usual_alignment_shows_as_on() {
    let (mut app, main, sub) = sample();
    let on = |app: &Mindfrei| ["align.left", "align.center", "align.right"].map(|a| app.is_on(a));
    choose(&mut app, &main[..1]);
    assert_eq!(on(&app), [false, true, false], "Hauptthema");
    choose(&mut app, &sub[..1]);
    assert_eq!(on(&app), [true, false, false], "Unterpunkt");
    choose(&mut app, &[main[0], sub[0]]);
    assert_eq!(on(&app), [false; 3], "beides zusammen");
    choose(&mut app, &sub[..1]);
    app.run("align.right");
    assert_eq!(on(&app), [false, false, true]);
    app.run("align.right");
    assert_eq!((on(&app), app.s.map.nodes[sub[0]].align.clone()), ([true, false, false], None));
}

/// Hochstellen gilt erst als an, wenn alle Ziffern der Auswahl hochstehen; reiner Text zählt nicht mit.
#[test]
fn script_answers_for_the_whole_selection() {
    let (mut app, _, sub) = sample();
    for (id, t) in sub.into_iter().zip(["m²", "x3", "abc"]) {
        app.s.map.nodes[id].text = t.into();
    }
    choose(&mut app, &sub[..3]);
    let now = |app: &Mindfrei| sub[..3].iter().map(|&i| app.s.map.nodes[i].text.clone()).collect::<Vec<_>>().join(" ");
    app.run("format.script.super");
    assert_eq!((now(&app).as_str(), app.shown_script()), ("m² x³ abc", "super"));
    app.run("format.script.super");
    assert_eq!((now(&app).as_str(), app.shown_script()), ("m2 x3 abc", "normal"));
}
