use super::tests::*;
use super::*;

/// Erstes Fenster mit eigener Mindmap und ein zweites für dieselbe.
fn two() -> (Sim, u64) {
    let mut sim = Sim::new();
    with(0, |a| a.request(Pending::Template(0)));
    sim.run();
    with(0, |a| a.run("window.twin"));
    sim.run();
    let all = open_ones();
    assert_eq!(all.len(), 2);
    (sim, all[1])
}

fn texts(w: u64) -> Vec<String> {
    with(w, |a| a.s.map.nodes.iter().filter(|n| n.alive).map(|n| n.text.clone()).collect())
}

#[test]
fn both_windows_show_the_same_map() {
    let (mut sim, b) = two();
    assert_eq!(texts(0), texts(b));
    dirty(0);
    sim.run();
    assert!(texts(b).contains(&"neu".to_string()) && with(b, |a| a.s.dirty));
    // Rückgängig aus dem anderen Fenster
    with(b, |a| a.run("edit.undo"));
    sim.run();
    assert_eq!(texts(0), texts(b));
    assert!(!texts(0).contains(&"neu".to_string()));
    dirty(0);
    dirty(0);
    // Auswahl und Ausschnitt gehören dem Fenster
    let root = with(0, |a| a.s.map.root);
    with(0, |a| (a.s.sel, a.zoom) = (root, 1.5));
    let child = with(b, |a| a.s.map.nodes[root].children[0]);
    with(b, |a| (a.s.sel, a.zoom) = (child, 0.7));
    dirty(b);
    sim.run();
    assert_eq!(with(0, |a| (a.zoom, texts_of(a))).1, with(b, |a| texts_of(a)));
    assert!(with(0, |a| a.zoom) != with(b, |a| a.zoom));
    let names = names();
    assert!(names[0].0.ends_with(":1") && names[1].0.ends_with(":2"), "{names:?}");
}

fn texts_of(a: &Mindfrei) -> usize {
    a.s.map.count()
}

#[test]
fn a_deleted_topic_is_no_longer_selected_in_the_other_window() {
    let (mut sim, b) = two();
    dirty(0);
    let id = with(0, |a| a.s.map.nodes[a.s.map.root].children[0]);
    with(b, |a| {
        a.s.sel = id;
        a.multi.insert(id);
    });
    with(0, |a| a.exec("node.delete", json!({"id": id})));
    sim.run();
    with(b, |a| assert!(a.s.map.nodes[a.s.sel].alive && !a.multi.contains(&id)));
}

#[test]
fn an_open_text_is_kept_when_the_other_window_goes_on() {
    let (mut sim, b) = two();
    with(0, |a| {
        a.s.sel = a.s.map.root;
        a.run("node.edit");
        a.edit.as_mut().expect("Eingabe offen").text = "Halb fertig".into();
    });
    set_front(id_of(b));
    sim.pass(id_of(b));
    assert!(texts(b).contains(&"Halb fertig".to_string()));
    assert!(with(0, |a| a.edit.is_none()));
}

#[test]
fn only_the_last_window_asks_about_changes() {
    let (mut sim, b) = two();
    dirty(0);
    sim.run();
    sim.close(id_of(b));
    assert_eq!(open_ones(), [0], "das andere Fenster behält die Änderungen");
    assert!(with(0, |a| a.s.dirty && !a.confirm));
    sim.close(ViewportId::ROOT);
    assert!(!sim.exited && with(0, |a| a.confirm));
}

#[test]
fn quitting_asks_once_and_cancel_keeps_the_changes() {
    let (mut sim, b) = two();
    dirty(b);
    sim.run();
    let ctx = sim.ctx.clone();
    with(b, |a| a.quit(&ctx));
    sim.run();
    assert!(with(0, |a| a.confirm) && !with(b, |a| a.confirm));
    with(0, |a| a.resolve_confirmation(Decision::Cancel));
    sim.run();
    assert!(!sim.exited && with(0, |a| a.s.dirty) && with(b, |a| a.s.dirty));
    with(0, |a| a.quit(&ctx));
    sim.run();
    with(0, |a| a.resolve_confirmation(Decision::Discard));
    sim.events.entry(ViewportId::ROOT).or_default().push(egui::ViewportEvent::Close);
    sim.run();
    assert!(sim.exited, "verworfen gilt für beide Fenster");
}

#[test]
fn another_document_leaves_the_pair_of_windows() {
    let (mut sim, b) = two();
    let before = texts(b);
    with(0, |a| {
        a.beh.own_window = false;
        a.do_pending(Pending::Template(1));
    });
    sim.run();
    assert_eq!(texts(b), before);
    dirty(0);
    sim.run();
    assert_eq!(texts(b), before);
    assert!(with(0, |a| a.window_title() == a.title_text()));
}

#[test]
fn windows_side_by_side_scroll_together() {
    let mut sim = three();
    let all = open_ones();
    set_front(id_of(all[1]));
    // Befehle zu den Fenstern gibt es nur aus einem Bild
    let act = |sim: &mut Sim, id: &'static str| {
        let app = desk(|d| d.at(id_of_window(all[1])).and_then(|s| s.app.take())).expect("App");
        let mut app = app;
        app.ctx = Some(sim.ctx.clone());
        app.run(id);
        let gate = app.gate("window.syncScroll").open();
        desk(|d| d.at(id_of_window(all[1])).map(|s| s.app = Some(app)));
        gate
    };
    assert!(act(&mut sim, "window.sideBySide"));
    sim.run();
    let ctx = sim.ctx.clone();
    let other = desk(|d| d.pair.as_ref().map(|p| p.other(id_of_window(all[1])))).expect("Paar");
    let view = |id: ViewportId| desk(|d| d.at(id).and_then(|s| s.app.as_ref()).map(|a| (a.pan, a.zoom))).expect("Fenster");
    let moved = |sim_ctx: &egui::Context, by: Vec2, zoom: f32| {
        let id = id_of_window(all[1]);
        let before = view(id);
        desk(|d| d.at(id).and_then(|s| s.app.as_mut()).map(|a| (a.pan, a.zoom) = (before.0 + by, before.1 * zoom)));
        desk(|d| d.scroll_along(sim_ctx, id, before));
    };
    let was = view(other);
    moved(&ctx, vec2(30.0, -12.0), 1.0);
    assert_eq!(view(other), (was.0 + vec2(30.0, -12.0), was.1));
    moved(&ctx, Vec2::ZERO, 0.8);
    assert!((view(other).1 - was.1 * 0.8).abs() < 1e-4);
    // ausgeschaltet bleibt das andere stehen
    act(&mut sim, "window.syncScroll");
    let was = view(other);
    moved(&ctx, vec2(30.0, 0.0), 1.0);
    assert_eq!(view(other), was);
    assert!(!act(&mut sim, "window.sideBySide"), "noch einmal gedrückt: wieder einzeln");
}

fn id_of_window(w: u64) -> ViewportId {
    if w == 0 { ViewportId::ROOT } else { viewport(w) }
}

/// Speichert jemand anders, bekommen beide Fenster die Änderung. Speichern und Rückgängig gehen danach aus
/// jedem von ihnen.
#[test]
fn what_others_save_reaches_both_windows() {
    let (mut sim, b) = two();
    let f = std::env::temp_dir().join(format!("mindfrei-zwei-fenster-{}.mm", std::process::id()));
    dirty(0);
    with(0, |a| a.s.save_over(f.clone()).unwrap());
    sim.run();
    let mut other = Session::open(&f).unwrap();
    other.execute("node.addMain", json!({"text": "von außen"})).unwrap();
    other.execute("file.save", json!({})).unwrap();
    with(0, |a| a.take_over(&egui::Context::default(), &std::fs::read(&f).unwrap()));
    sim.run();
    assert!(texts(b).contains(&"von außen".to_string()));
    // das andere Fenster kennt die Fassung: Es speichert ohne Rückfrage und nimmt nur Eigenes zurück
    with(b, |a| a.run("edit.undo"));
    sim.run();
    assert!(!texts(b).contains(&"neu".to_string()) && texts(b).contains(&"von außen".to_string()), "{:?}", texts(b));
    assert!(with(b, |a| a.save(false) && !a.disk_conflict));
    assert_eq!(texts(0), texts(b));
    // nur eines sieht nach der Datei, sonst stünde man selbst unter „Auch geöffnet“
    sim.run();
    assert_eq!([0, b].map(|w| with(w, |a| a.watch.is_on())), [true, false]);
    assert_eq!([0, b].map(|w| with(w, |a| a.news.unseen)), [1, 1]);
    std::fs::remove_file(f).unwrap();
}
