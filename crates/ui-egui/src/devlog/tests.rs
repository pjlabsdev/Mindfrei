use super::*;
use serde_json::json;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mindfrei-protokoll-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn lines() -> Vec<String> {
    entries(0).iter().map(|e| e.line()).collect()
}

#[test]
fn off_writes_nothing() {
    assert!(!on());
    error("geht ins Leere");
    begin_action(Kind::Click, "auch");
    assert!(entries(0).is_empty() && path().is_none());
}

/// Der Name der Schaltfläche steht erst am Ende des Bilds fest, gehört aber vor ihre Wirkung.
#[test]
fn click_stands_before_what_it_started() {
    let d = dir("klick");
    start(Some(&d), Level::Debug);
    begin_action(Kind::Click, "vorläufig");
    add(Level::Info, Kind::Command, "node.addChild ausgeführt");
    assert_eq!(tally(), Tally { done: 1, told: 0 });
    assert_eq!(entries(0).len(), 1, "wartet auf den Namen");
    name_action(Kind::Click, "„Unterpunkt“");
    add(Level::Info, Kind::Effect, "Auswahl: 1 → 2");
    end_action();
    add(Level::Info, Kind::System, "später");
    let e = entries(0);
    let got: Vec<_> = e.iter().map(|e| (e.kind, e.action)).collect();
    assert_eq!(got, [(Kind::Program, None), (Kind::Click, Some(1)), (Kind::Command, Some(1)), (Kind::Effect, Some(1)), (Kind::System, None)]);
    // jede Zeile steht sofort in der Datei, genau wie im Fenster
    let file = std::fs::read_to_string(path().unwrap()).unwrap();
    assert_eq!(file.lines().collect::<Vec<_>>(), lines());
    stop();
    assert!(!on());
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn repeated_lines_are_counted() {
    start(None, Level::Debug);
    for i in 0..50 {
        add_repeating(Level::Debug, Kind::Command, "node.font", || format!("Schritt {i}"));
    }
    add(Level::Info, Kind::System, "fertig");
    let l = lines();
    assert_eq!(l.len(), 4, "{l:?}");
    assert!(l[1].ends_with("Schritt 0") && l[2].ends_with("noch 49 gleichartige"), "{l:?}");
    // die Zusammenfassung ist von derselben Art wie das, was sie zusammenfasst
    (0..3).for_each(|_| add_repeating(Level::Warn, Kind::System, "netz", || "Zeitüberschreitung".into()));
    add(Level::Info, Kind::Program, "fertig");
    let e = entries(0);
    assert!(e[e.len() - 2].kind == Kind::System && e[e.len() - 2].text == "noch 2 gleichartige", "{e:?}");
}

#[test]
fn levels_filter() {
    start(None, Level::Warn);
    add(Level::Info, Kind::Command, "unwichtig");
    add(Level::Warn, Kind::Blocked, "gesperrt");
    let kinds = |after| entries(after).iter().map(|e| e.kind).collect::<Vec<_>>();
    // ohne Problem bleibt der Klick weg, zählt aber, was er getan hat
    begin_action(Kind::Click, "Klick");
    name_action(Kind::Click, "Klick");
    add(Level::Info, Kind::Command, "erledigt");
    assert_eq!(tally(), Tally { done: 1, told: 0 });
    assert_eq!(kinds(0), [Kind::Program, Kind::Blocked]);
    // geht etwas schief, steht er mit dem Zustand davor da
    let from = last_seq();
    begin_action(Kind::Click, "");
    add_state("Ansicht: Mindmap");
    name_action(Kind::Click, "„Öffnen“");
    add(Level::Info, Kind::Command, "unwichtig");
    error("kaputt");
    error("noch etwas");
    assert_eq!(kinds(from), [Kind::Click, Kind::State, Kind::Error, Kind::Error]);
    assert!(entries(from)[0].text == "„Öffnen“" && entries(from).iter().all(|e| e.action == Some(2)));
    end_action();
}

/// Eingefügter Text darf keine eigene Zeile vortäuschen.
#[test]
fn text_cannot_forge_lines() {
    start(None, Level::Debug);
    error("a\n2026-01-01T00:00:00 ERROR gefälscht\r\u{1b}[31m\u{202e}");
    assert_eq!(entries(1)[0].text, "a⏎2026-01-01T00:00:00 ERROR gefälscht�[31m�");
}

#[test]
fn own_names_in_messages_stay_out() {
    assert_eq!(super::message("Vorlage „Geheim“ gespeichert", false), "Vorlage „‹6 Zeichen›“ gespeichert");
    assert_eq!(super::message("“Geheim” copied", false), "“‹6 Zeichen›” copied");
    assert_eq!(super::message("«Geheim» copié", false), "«‹6 Zeichen›» copié");
    assert_eq!(super::message("Vorlage „Geheim“ gespeichert", true), "Vorlage „Geheim“ gespeichert");
    assert_eq!(super::message("Neue Mindmap", false), "Neue Mindmap");
}

#[test]
fn secrets_and_map_texts_stay_out() {
    let p = json!({"id": 3, "text": "Kündigung", "password": "sesam", "color": "#ff0000", "path": "/tmp/Plan A.mm", "fields": [{"wert": "Chef"}], "image": "data:image/png;base64,AAAA", "steps": [{"cmd": "file.protect", "password": "sesam"}]});
    let hidden = params(&p, false).to_string();
    assert!(!hidden.contains("Kündigung") && !hidden.contains("Chef") && !hidden.contains("AAAA"), "{hidden}");
    assert!(hidden.contains("‹9 Zeichen›") && hidden.contains("#ff0000") && hidden.contains("/tmp/Plan A.mm") && hidden.contains("\"id\":3"), "{hidden}");
    let open = params(&p, true).to_string();
    assert!(open.contains("Kündigung") && open.contains("Chef"), "{open}");
    // Kennwörter nie, auch nicht auf Wunsch
    for s in [hidden, open] {
        assert!(!s.contains("sesam"), "{s}");
    }
}

#[test]
fn files_roll_over_and_old_ones_go() {
    let d = dir("rollen");
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("Notizen.log"), "fremd").unwrap();
    let mut out = file::Out::default();
    out.open_with(&d, 100);
    let first = out.path.clone().unwrap();
    out.line("Kopf");
    for _ in 0..30 {
        out.line(&"x".repeat(90));
    }
    assert!(out.trouble.is_none());
    let (n, bytes) = folder_size(&d);
    assert_eq!((n, bytes), (20, 20 * (5 + 91)));
    assert!(std::fs::read_to_string(out.path.as_ref().unwrap()).unwrap().starts_with("Kopf\n"), "jede Datei nennt Version und System");
    assert!(!first.exists(), "die älteste fällt zuerst weg");
    let last = out.path.clone().unwrap();
    clear_old(&d, Some(&last));
    assert_eq!(folder_size(&d).0, 1);
    assert!(last.exists() && d.join("Notizen.log").exists(), "fremde Dateien bleiben");
    let _ = std::fs::remove_dir_all(d);
}

/// Zwei Fenster zur selben Sekunde schreiben in zwei Dateien.
#[test]
fn second_window_gets_its_own_file() {
    let d = dir("zwei");
    let (mut a, mut b) = (file::Out::default(), file::Out::default());
    a.open_with(&d, 1000);
    b.open_with(&d, 1000);
    assert!(a.path.is_some() && a.path != b.path);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn unwritable_folder_is_reported() {
    let d = dir("gesperrt");
    std::fs::write(&d, "").unwrap();
    start(Some(&d), Level::Debug);
    assert!(trouble().is_some() && path().is_none());
    // im Fenster läuft es weiter
    error("trotzdem");
    assert_eq!(entries(0).len(), 2);
    let _ = std::fs::remove_file(d);
}

#[test]
fn crash_is_logged_with_what_came_before() {
    start(None, Level::Debug);
    begin_action(Kind::Click, "„Sortieren“");
    add(Level::Info, Kind::Command, "letzter Befehl");
    let trail = panicked("Index 5 · a.rs:3\nstapel").unwrap();
    assert!(trail.contains("„Sortieren“") && trail.contains("letzter Befehl") && trail.trim_end().ends_with("Absturz: Index 5 · a.rs:3⏎stapel"), "{trail}");
    assert_eq!(entries(0).last().unwrap().level, Level::Error);
}

/// Stürzt Mindfrei hart ab oder wird abgeschossen, läuft nichts mehr, was den Klick nachtragen
/// könnte: Er steht schon vorher in der Datei.
#[test]
fn the_file_has_the_click_before_anything_happens() {
    for level in [Level::Debug, Level::Warn] {
        let d = dir(&format!("hart-{}", level.name()));
        start(Some(&d), level);
        let file = || std::fs::read_to_string(path().unwrap()).unwrap();
        begin_action(Kind::Click, "vorläufig");
        add_state("Ansicht: Mindmap");
        assert!(file().contains("vorläufig") && file().trim_end().ends_with("Ansicht: Mindmap"), "{}", file());
        name_action(Kind::Click, "„Sortieren“");
        assert!(!file().contains("vorläufig") && file().contains("„Sortieren“"), "{}", file());
        add(Level::Warn, Kind::Blocked, "gesperrt");
        end_action();
        assert_eq!(file().lines().collect::<Vec<_>>(), lines(), "am Ende steht jede Zeile einmal da");
        // „Nur Probleme“: Ist alles gut gegangen, verschwindet der Klick wieder
        begin_action(Kind::Click, "„Fett“");
        name_action(Kind::Click, "„Fett“");
        assert!(file().contains("„Fett“"));
        end_action();
        assert_eq!((file().contains("„Fett“"), file().lines().count()), (level == Level::Debug, lines().len()));
        stop();
        let _ = std::fs::remove_dir_all(d);
    }
}

#[test]
fn a_frozen_app_is_noticed_once() {
    let mut told = 0;
    let mut at = |since, now| pulse::frozen(since, now, &mut told);
    assert_eq!((at(0, 99_000), at(1000, 5000)), (None, None), "wartet oder ist nur langsam");
    assert_eq!((at(1000, 6500), at(1000, 60_000), at(70_000, 76_000)), (Some(5), None, Some(6)));
}

#[test]
fn commands_report_what_became_of_them() {
    install();
    start(None, Level::Debug);
    let mut s = crate::engine::Session::default();
    s.execute("node.addChild", json!({"text": "geheim"})).unwrap();
    assert!(s.execute("gibt.esNicht", json!({})).is_err());
    let _ = s.execute("node.delete", json!({"id": 0}));
    assert!(s.execute("node.edit", json!({"id": 999, "newText": "x"})).is_err());
    let e = entries(1);
    assert_eq!((e[0].kind, e[0].level), (Kind::Command, Level::Info), "{:?}", lines());
    assert!(e[0].text.starts_with("node.addChild (") && !e[0].text.contains("geheim"), "{}", e[0].text);
    assert!(e[1..].iter().all(|e| e.kind == Kind::Blocked && e.level == Level::Warn), "{:?}", lines());
    assert_eq!(e.len(), 4);
    // Ohne Wirkung: mit Grund. Rückgängig ändert die Map, auch wenn es selbst kein Schritt im Verlauf ist.
    let from = last_seq();
    for id in ["node.moveUp", "edit.undo"] {
        s.execute(id, json!({"id": 1})).unwrap();
    }
    assert_eq!(s.execute_many(&[s.map.root], "node.clearIcons", json!({})), Ok(1));
    let last: Vec<_> = entries(from).iter().map(|e| e.text.clone()).collect();
    assert!(last[0].contains("Map unverändert: der Punkt steht schon an erster Stelle") && last[2].contains("unverändert: der Punkt hat keine Symbole"), "{last:?}");
    assert!(last[1].contains(" ausgeführt · "), "{last:?}");
    let seen = last_seq();
    // Probeläufe sind keine Handlung
    mindfrei_core::watch::unwatched(|| s.execute("node.addChild", json!({}))).unwrap();
    assert_eq!(last_seq(), seen);
}

/// Der Grund steht im Befehl, im Hinweis und in der Statusleiste: Im Protokoll genügt er einmal.
#[test]
fn the_same_reason_is_written_once_per_action() {
    start(None, Level::Debug);
    begin_action(Kind::Key, "F2");
    name_action(Kind::Key, "F2");
    add(Level::Warn, Kind::Blocked, "node.x: Nichts markiert");
    add(Level::Info, Kind::Message, "Nichts markiert");
    add(Level::Error, Kind::Error, "Nichts markiert");
    begin_action(Kind::Key, "F2");
    name_action(Kind::Key, "F2");
    add(Level::Info, Kind::Message, "Nichts markiert");
    let n = entries(0).iter().filter(|e| e.text.contains("Nichts markiert")).count();
    assert_eq!(n, 3);
    stop();
}

/// Der Kern misst, das Protokoll nennt die Dauer; ein Schritt im anderen zählt nicht doppelt.
#[test]
fn steps_add_up_to_the_frame() {
    use mindfrei_core::watch::{step, Step, NAMES};
    use std::time::Duration;
    install();
    start(None, Level::Debug);
    timed(true);
    let nap = |ms| std::thread::sleep(Duration::from_millis(ms));
    let from = last_seq();
    // feste Zeiten: Auf einem ausgelasteten Prüfrechner dauert Warten beliebig lang
    let done = |name, own, took, bytes: Option<usize>| times::step(&Step { name, own: Duration::from_millis(own), took: Duration::from_millis(took), single: bytes.is_some(), bytes });
    begin_frame();
    done("Linienführung", 12, 12, None);
    done("Anordnung", 4, 16, None);
    done("Datei lesen", 2, 2, Some(1_500_000));
    let t = end_frame(Duration::from_millis(40), false);
    let parts = t.parts(false);
    let at = |name: &str| parts.find(name).unwrap_or_else(|| panic!("„{name}“ fehlt: {parts}"));
    assert!(at("Oberfläche 22 ms") < at("Linienführung 12 ms") && at("Linienführung") < at("Anordnung 4 ms"), "{parts}");
    let line = t.of_action().unwrap();
    assert!(line.starts_with("1 Bild, 40 ms: "), "{line}");
    // einzelne Arbeiten haben eine eigene Zeile, Teile eines Bilds nicht
    let e = entries(from);
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].kind == Kind::Time && e[0].text.starts_with("Datei lesen: ") && e[0].text.ends_with(", 1,5 MB"), "{e:?}");
    // ein Bild, das auf ein Dateifenster wartete, zählt nicht
    begin_frame();
    assert!(end_frame(Duration::from_secs(60), true).of_action().is_none());
    // außerhalb eines Bilds: was von selbst läuft, gehört zu keiner Handlung
    begin_action(Kind::Click, "„Fett“");
    step("Linienführung", || nap(8));
    name_action(Kind::Click, "„Fett“");
    let last = entries(from).last().cloned().unwrap();
    assert_eq!((last.kind, last.action), (Kind::Background, None));
    let mut m = Minute::default();
    assert!(m.add(&t).is_none() && m.finish().unwrap().starts_with("Überblick: 1 Bilder"));
    timed(false);
    stop();
    // jeder Name und „Dauer“, an der der Überblick die Zeilen erkennt, in jeder Sprache
    for l in crate::i18n::languages().iter().filter(|l| l.code != "de") {
        assert!(NAMES.iter().all(|n| l.has(n)), "{}: {:?}", l.code, NAMES.iter().filter(|n| !l.has(n)).collect::<Vec<_>>());
        assert!(mindfrei_core::logs::TIME.contains(&l.text("Dauer").unwrap()), "{}", l.code);
    }
}
