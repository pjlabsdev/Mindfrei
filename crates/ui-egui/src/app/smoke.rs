use super::headless::app;
use super::*;

/// Öffnen Fenster des Systems oder brauchen eine Datei.
pub(super) const SKIP: [&str; 16] = ["file.open", "file.save", "file.saveAs", "file.import", "file.print", "help.update", "node.imagePick", "image.saveAs", "node.attach", "file.embedImages", "file.merge", "file.mergePages", "file.mergeVersions", "file.importFolder", "style.bgImage", "review.compare"];

pub(super) fn full(app: &mut Mindfrei, w: f32) {
    let ctx = app.ctx.clone().expect("ctx");
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 800.0))), ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| app.frame_ui(ui));
    out.textures_delta.clear();
}

pub(super) fn sample() -> Map {
    let mut m = Map::new("Mitte");
    let a = m.add_child(m.root, "Ast A mit etwas längerem Text");
    let b = m.add_child(m.root, "Ast B");
    let a1 = m.add_child(a, "A1");
    let a2 = m.add_child(a, "A2");
    let b1 = m.add_child(b, "B1");
    m.add_child(b1, "B1a");
    m.nodes[a1].callout = Some("Sprechblase".into());
    m.nodes[a].summary = Some("Zusammenfassung".into());
    m.nodes[b].boundary = Some("#d8e7f8".into());
    m.nodes[a2].bend = Some([(30.0, -40.0), (-20.0, 10.0)]);
    m.nodes[b1].set_attr("Start", Some("2026-01-05"));
    m.nodes[b1].set_attr("Ende", Some("2026-02-05"));
    m.nodes[a2].icons.push("full-1".into());
    m.arrows.push(crate::model::Arrow { from: a1, to: b1, label: "hängt ab".into(), color: None, bend: None, look: None });
    m.arrows.push(crate::model::Arrow { from: b1, to: a1, label: String::new(), color: None, bend: Some([(10.0, 80.0), (-60.0, 5.0)]), look: None });
    m
}

/// Word-Befehle: Format kopieren/einfügen, Ausrichtung umschalten, Schrift um 1 pt.
#[test]
fn word_style_commands() {
    let mut app = app(sample());
    full(&mut app, 1360.0);
    let (a1, b1) = (3, 5);
    app.s.sel = a1;
    app.exec_sel("node.font", json!({"bold": true, "color": "#112233"}));
    app.run("format.copy");
    app.s.sel = b1;
    app.run("format.paste");
    assert!(app.s.map.nodes[b1].bold);
    assert_eq!(app.s.map.nodes[b1].text_color.as_deref(), Some("#112233"));
    app.run("align.center");
    assert_eq!(app.s.map.nodes[b1].align.as_deref(), Some("center"));
    app.run("align.center");
    assert_eq!(app.s.map.nodes[b1].align, None, "zweimal: wieder automatisch");
    let pt = |app: &Mindfrei| crate::model::base_font_size(app.s.map.depth(b1)) * app.s.map.nodes[b1].font_scale.unwrap_or(1.0);
    let before = pt(&app);
    app.run("font.biggerPt");
    assert!((pt(&app) - before - 1.0).abs() < 0.01);
    app.run("format.clearChar");
    assert!(!app.s.map.nodes[b1].bold);
    full(&mut app, 1360.0);
}

#[test]
fn every_command_every_view() {
    let skip = SKIP;
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !skip.contains(id) && !id.starts_with("file.export")).collect();
    // Symbole, Cliparts, Farbschemata und Designs laufen alle über denselben Weg: davon reicht eine Auswahl
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = ids.into_iter().enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let check = |k: usize, id: &str| {
        let mut app = app(sample());
        full(&mut app, 1360.0);
        // Auswahl wechselt: mal zentrales Thema, mal tiefer Punkt
        app.s.sel = [app.s.map.root, 1, 3, 5][k % 4];
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            app.run(id);
            for _ in 0..3 { full(&mut app, 1360.0); }
            full(&mut app, 760.0);
            app.run(id);
            full(&mut app, 1360.0);
            app.run("edit.undo");
            full(&mut app, 1360.0);
            let views: &[&str] = if k.is_multiple_of(5) { &["view.outline", "view.gantt", "view.brainstorm", "view.kanban", "view.map"] } else { &[] };
            for v in views {
                app.run(v);
                full(&mut app, 1360.0);
            }
        }));
        r.is_err()
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let failed: Vec<&str> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().enumerate().skip(w).step_by(workers).filter(|(k, id)| check(*k, id)).map(|x| *x.1).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(failed.is_empty(), "Absturz bei: {failed:?}");
}

/// Wie in Word: Ein Befehl ist höchstens ein Schritt im Verlauf, und wer nichts ändert, steht dort nicht.
/// „Änderungen nachverfolgen“ ist wie dort ein Schalter, kein Schritt.
#[test]
fn every_command_is_one_step_or_none() {
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design.", "shape."].iter().any(|p| id.starts_with(p));
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "track.set"].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let check = |k: usize, id: &str| {
        let mut bad = Vec::new();
        for (sel, multi) in [(3, vec![5]), (1, vec![2, 4])] {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            app.s.sel = sel;
            app.multi = multi.iter().copied().collect();
            // die übrigen Ansichten reihum
            if !k.is_multiple_of(5) && sel == 3 {
                app.run(["view.outline", "view.gantt", "view.kanban", "view.brainstorm"][k % 5 - 1]);
                full(&mut app, 1360.0);
            }
            // auch beim zweiten Mal: dann ist oft schon alles so, wie der Befehl es will
            for round in 1..=2 {
                let (was, steps) = (app.s.map.clone(), app.s.undo.len());
                app.run(id);
                full(&mut app, 1360.0);
                let more = app.s.undo.len() as i64 - steps as i64;
                let same = app.s.map == was;
                if !(0..=1).contains(&more) || same == (more != 0) {
                    bad.push(format!("{id} an {sel}+{multi:?}, {round}. Mal: {more} Schritte, {}", if same { "nichts geändert" } else { "geändert" }));
                }
            }
        }
        bad
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().enumerate().skip(w).step_by(workers).flat_map(|(k, id)| check(k, id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Änderungen nachverfolgen: Wer nach irgendeinem Befehl alles ablehnt, hat den Stand von vorher.
#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn rejecting_restores_the_map_after_every_command() {
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "track.", "node.icon.", "node.clipart.", "palette.", "design.", "shape.", "paper.", "theme.", "page."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).collect();
    // Inhalt und Aussehen; Lage, Klappen, Sperren, Beziehungen und Kommentare hält Word auch nicht so fest
    let plain = |m: &Map| -> Vec<String> {
        m.preorder().into_iter().map(|i| &m.nodes[i]).map(|n| {
            let up = n.parent.map(|p| m.nodes[p].text.clone());
            format!("{:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}", n.text, up, n.note, n.link, n.icons, n.bold, n.italic, n.underline, n.strike, n.font, n.font_scale, n.background, n.callout, n.summary, n.boundary)
        }).collect()
    };
    let check = |id: &str| {
        let mut bad = Vec::new();
        for (sel, multi) in [(0, vec![]), (5, vec![]), (3, vec![5]), (1, vec![2, 4])] {
            let mut app = app(sample());
            app.exec("track.set", json!({"on": true}));
            full(&mut app, 1360.0);
            app.s.sel = sel;
            app.multi = multi.iter().copied().collect();
            let was = plain(&app.s.map);
            app.run(id);
            full(&mut app, 1360.0);
            app.commit_edit();
            let done = app.s.map.clone();
            app.exec("track.rejectAll", json!({}));
            let now = plain(&app.s.map);
            if now != was {
                let diff: Vec<_> = now.iter().filter(|n| !was.contains(n)).chain(was.iter().filter(|w| !now.contains(w))).take(3).collect();
                bad.push(format!("{id} an {sel}+{multi:?}, verfolgt {}: {diff:?}", done.has_changes()));
            }
        }
        bad
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().skip(w).step_by(workers).flat_map(|id| check(id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Makros: Jeden Befehl aufzeichnen und an derselben Stelle einer frischen Map abspielen ergibt dasselbe.
#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn a_macro_repeats_every_command() {
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "track.", "node.icon.", "node.clipart.", "palette.", "design.", "shape.", "macro."].iter().any(|p| id.starts_with(p));
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id)).collect();
    let one_file = std::sync::Mutex::new(());
    let look = |m: &Map| -> Vec<String> {
        // Kennungen und Zeiten vergibt das Speichern neu
        let xml = crate::mm::write(m);
        xml.split('<').map(|t| t.split_inclusive(' ').filter(|a| !["ID=", "CREATED=", "MODIFIED=", "DESTINATION="].iter().any(|x| a.starts_with(x))).collect()).collect()
    };
    let check = |id: &str| {
        let mut bad = Vec::new();
        for (sel, multi) in [(3, vec![]), (1, vec![2, 4])] {
            let fresh = || {
                let mut app = app(sample());
                full(&mut app, 1360.0);
                app.s.sel = sel;
                app
            };
            let mut a = fresh();
            a.multi = multi.iter().copied().collect();
            a.run("macro.record");
            let was = a.s.map.clone();
            a.run(id);
            full(&mut a, 1360.0);
            a.commit_edit();
            let Some(rec) = a.s.recorder.take() else { continue };
            if a.s.map == was {
                continue;
            }
            if rec.is_empty() {
                bad.push(format!("{id} an {sel}+{multi:?}: nichts aufgezeichnet, übersprungen {}", rec.skipped()));
                continue;
            }
            let mut b = fresh();
            let ran = {
                let _own = one_file.lock().unwrap();
                b.s.execute("macro.save", json!({"name": "Alle Befehle", "steps": rec.steps(), "replace": true})).and_then(|_| b.s.execute("macro.run", json!({"name": "Alle Befehle", "id": sel})))
            };
            full(&mut b, 1360.0);
            let (x, y) = (look(&a.s.map), look(&b.s.map));
            if let Err(e) = ran {
                bad.push(format!("{id} an {sel}+{multi:?}: {e}"));
            } else if x != y {
                let diff: Vec<_> = x.iter().filter(|n| !y.contains(n)).chain(y.iter().filter(|w| !x.contains(w))).map(|t| t.chars().take(300).collect::<String>()).take(3).collect();
                bad.push(format!("{id} an {sel}+{multi:?}: anders {diff:?}"));
            }
        }
        bad
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().skip(w).step_by(workers).flat_map(|id| check(id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Was ein Befehl an zwei Themen einzeln ändert, ändert er auch, wenn beide ausgewählt sind.
#[test]
#[ignore = "langer Lauf über alle Befehle"]
fn commands_reach_every_selected_topic() {
    let alike = |id: &str| ["node.icon.", "node.clipart.", "palette.", "design.", "shape."].iter().any(|p| id.starts_with(p));
    let other = |id: &str| SKIP.contains(&id) || ["file.", "window.", "edit.undo", "edit.redo", "track."].iter().any(|p| id.starts_with(p));
    // ein neues Thema oder eine Tabelle gibt es nur einmal, „Zum Hauptast“ gilt für ein Thema, und bei
    // gemischter Auswahl gehen Callout, Rahmen und Zusammenfassung wie in Word erst für alle an
    let once = |id: &str| id.starts_with("table.quick.") || ["node.child", "node.parent", "node.copyInto", "node.makeMain", "node.callout", "node.boundary", "node.summary"].contains(&id);
    let ids: Vec<&str> = chrome::COMMANDS.iter().map(|(_, id)| *id).filter(|id| !other(id) && !once(id)).enumerate().filter(|(i, id)| !alike(id) || i.is_multiple_of(12)).map(|x| x.1).collect();
    let check = |id: &str| {
        let own = |m: &Map, i: NodeId| {
            // manche Befehle öffnen eine neue Map oder Seite
            let n = m.nodes.get(i).map(|n| crate::model::Node { uid: String::new(), changes: Vec::new(), ..n.clone() });
            format!("{n:?}")
        };
        // welche der beiden sich ändern
        let run = |sel: NodeId, multi: &[NodeId], pair: [NodeId; 2]| {
            let mut app = app(sample());
            full(&mut app, 1360.0);
            app.s.sel = sel;
            app.multi = multi.iter().copied().collect();
            let was = pair.map(|i| own(&app.s.map, i));
            app.run(id);
            full(&mut app, 1360.0);
            app.commit_edit();
            [0, 1].map(|k| own(&app.s.map, pair[k]) != was[k])
        };
        let mut bad = Vec::new();
        for pair in [[3, 5], [1, 2]] {
            let [a, b] = pair;
            if run(a, &[], pair)[0] && run(b, &[], pair)[1] {
                for (sel, more) in [(a, b), (b, a)] {
                    let got = run(sel, &[more], pair);
                    if got != [true, true] {
                        bad.push(format!("{id} an {sel}+{more}: ändert {got:?} von {pair:?}"));
                    }
                }
            }
        }
        bad
    };
    let workers = std::thread::available_parallelism().map_or(2, |n| n.get());
    let bad: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = (0..workers).map(|w| s.spawn({
            let (ids, check) = (&ids, &check);
            move || ids.iter().skip(w).step_by(workers).flat_map(|id| check(id)).collect::<Vec<_>>()
        })).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
