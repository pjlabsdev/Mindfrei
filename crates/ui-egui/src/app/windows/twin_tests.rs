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

/// Beide Fenster zeigen dieselbe Seite. Blättert das andere, gehört der angefangene Kommentar trotzdem zu
/// seinem Punkt und nicht zu dem, der auf der neuen Seite dieselbe Nummer hat.
#[test]
fn a_started_comment_stays_with_its_topic_when_the_other_window_turns_the_page() {
    let (sim, b) = two();
    dirty(0);
    with(0, |a| a.run_page("page.add", json!({"copy": true})));
    with(0, |a| a.run_page("page.switch", json!({"index": 0})));
    let id = with(0, |a| {
        let id = a.s.map.nodes[a.s.map.root].children[0];
        a.start_comment(id, "Halb fertig");
        id
    });
    with(b, |a| a.run_page("page.switch", json!({"index": 1})));
    with(0, |a| {
        assert_eq!((a.s.map.page_index, a.new_comment_text(id).as_str()), (1, ""));
        let there = a.s.map.page(0).unwrap().nodes[id].comments();
        assert_eq!(there.last().map(|c| c.text.as_str()), Some("Halb fertig"));
        assert!(a.s.map.nodes[id].comments().iter().all(|c| c.text != "Halb fertig"), "die Kopie bekommt ihn nicht");
    });
    drop(sim);
}

/// Blättern, Seiten anlegen, löschen und das Rückgängigmachen davon: Beide Fenster zeigen danach dieselbe
/// Mindmap, auch solange sie noch keine Datei hat.
#[test]
fn turning_pages_keeps_both_windows_together() {
    let (sim, b) = two();
    type Step = fn(&mut Mindfrei);
    let steps: [(&str, Step); 7] = [
        ("anlegen", |a| a.run("page.add")),
        ("schreiben", |a| {
            a.exec("node.addMain", json!({"text": "auf Seite 2"}));
        }),
        ("Reiter", |a| a.run_page("page.switch", json!({"index": 0}))),
        ("nächste Seite", |a| a.run("page.next")),
        ("löschen", |a| a.run("page.delete")),
        ("rückgängig", |a| a.run("edit.undo")),
        ("wiederholen", |a| a.run("edit.redo")),
    ];
    for (i, (what, step)) in steps.into_iter().enumerate() {
        // abwechselnd in jedem der beiden
        with([0, b][i % 2], step);
        let state = |w| with(w, |a| (a.s.map.page_index, a.s.map.page_count(), a.s.revision(), a.window_title()));
        let (x, y) = (state(0), state(b));
        assert_eq!((x.0, x.1, x.2), (y.0, y.1, y.2), "{what}");
        assert_eq!(texts(0), texts(b), "{what}");
        assert!(x.3.ends_with(":1") && y.3.ends_with(":2"), "{what}: {} und {}", x.3, y.3);
    }
    drop(sim);
}

/// Zufällige Befehle, mal in diesem, mal in jenem Fenster: Nach jedem Bild zeigen beide denselben Stand,
/// und keines merkt sich einen Punkt, den es nicht gibt. Weitere Läufe mit TWIN_SEED und TWIN_COUNT.
#[test]
fn both_windows_agree_after_any_command() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let other = |id: &str| crate::app::smoke::SKIP.contains(&id) || ["file.", "window.", "app.", "help."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).collect();
    let pages = ["page.next", "page.prev", "page.add", "page.delete", "edit.undo", "edit.redo", "node.edit", "node.addChild", "node.commentEdit"];
    let first = env("TWIN_SEED", 1);
    let run = |seed: u64| {
        let (mut sim, b) = two();
        with(0, |a| {
            a.s.map = crate::app::smoke::sample();
            a.exec("node.addMain", json!({"text": "Anfang"}));
        });
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as usize % n
        };
        let mut said = Vec::new();
        for step in 0..120 {
            let w = [0, b][next(2)];
            let id = if next(4) == 0 { pages[next(pages.len())] } else { ids[next(ids.len())] };
            said.push((w, id));
            set_front(id_of(w));
            sim.pass(id_of(w));
            let at = next(50);
            with(w, |a| {
                let all = a.s.map.preorder();
                a.s.sel = all[at % all.len()];
                a.run(id);
                // etwas Angefangenes bleibt im Feld stehen
                if let Some(e) = a.edit.as_mut() {
                    e.text.push_str(" weiter");
                }
            });
            sim.pass(id_of(w));
            sim.pass(id_of(if w == 0 { b } else { 0 }));
            let state = |w| with(w, |a| (a.s.map.clone(), a.s.revision(), a.s.dirty, a.window_title(), a.alive(a.s.sel), a.multi.iter().all(|&i| a.alive(i))));
            let (p, q) = (state(0), state(b));
            let last = &said[said.len().saturating_sub(6)..];
            assert!(p.0 == q.0 && (p.1, p.2) == (q.1, q.2), "{seed}, Schritt {step}: verschiedener Stand {:?} {:?} nach {last:?}", (p.1, p.2), (q.1, q.2));
            assert!(p.3.ends_with(":1") && q.3.ends_with(":2"), "{seed}, Schritt {step}: {} und {} nach {last:?}", p.3, q.3);
            assert!(p.4 && p.5 && q.4 && q.5, "{seed}, Schritt {step}: Auswahl ins Leere nach {last:?}");
        }
    };
    let mut bad = Vec::new();
    for seed in first..first + env("TWIN_COUNT", 2) {
        // jeder Lauf in seinem Thread: Die Liste der Fenster gehört dem Thread
        if std::thread::scope(|s| s.spawn(|| run(seed)).join()).is_err() {
            bad.push(seed);
        }
    }
    assert!(bad.is_empty(), "Startwerte mit Fehler: {bad:?}");
}

/// Wie in Word: Eine Datei, die ein anderes Fenster offen hat, wird nicht unter ihm ersetzt. Das zweite Fenster
/// derselben Mindmap darf weiter in sie speichern.
#[test]
fn a_file_open_in_another_window_is_not_replaced() {
    let (mut sim, b) = two();
    let f = std::env::temp_dir().join(format!("mindfrei-offen-{}.mm", std::process::id()));
    dirty(0);
    assert!(with(0, |a| a.save_file(f.clone(), true, 0)));
    dirty(b);
    assert!(with(b, |a| a.save_file(f.clone(), true, 0)), "dieselbe Mindmap");
    with(0, |a| a.run("window.new"));
    sim.run();
    let c = *open_ones().iter().find(|w| ![0, b].contains(w)).expect("drittes Fenster");
    dirty(c);
    let before = std::fs::read(&f).unwrap();
    with(c, |a| {
        assert!(!a.save_file(f.clone(), true, 0) && a.s.dirty && a.s.path.is_none());
        assert!(a.status.contains("anderen Fenster offen"), "{}", a.status);
    });
    // auch nicht als Kopie über den Export
    with(c, |a| {
        assert!(!a.write_export("mm", &f, &[b"Kopie".to_vec()]));
        assert!(a.status.contains("anderen Fenster offen"), "{}", a.status);
    });
    assert_eq!(std::fs::read(&f).unwrap(), before);
    // dort geschlossen, geht es
    for w in [0, b] {
        with(w, |a| a.s.path = None);
    }
    assert!(with(c, |a| a.save_file(f.clone(), true, 0)));
    std::fs::remove_file(f).unwrap();
}
